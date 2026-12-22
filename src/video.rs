use std::path::{Path, PathBuf};
use std::time::Instant;
use tizenforge_window::glow::{self, HasContext, PixelPackData, PixelUnpackData};

const GL_STATE_CAPS: [u32; 5] = [glow::DEPTH_TEST, glow::STENCIL_TEST, glow::BLEND, glow::CULL_FACE, glow::SCISSOR_TEST];

const VERTEX: &str = "attribute vec2 pos; attribute vec2 uv; varying vec2 v; void main() { gl_Position = vec4(pos, 0.0, 1.0); v = uv; }";
const FRAGMENT: &str = "precision mediump float; uniform sampler2D tex; uniform int bgr; varying vec2 v; void main() { vec4 c = texture2D(tex, v); gl_FragColor = vec4(bgr == 1 ? c.bgr : c.rgb, 1.0); }";

pub const FORMAT_0RGB1555: u32 = 0;
pub const FORMAT_XRGB8888: u32 = 1;
pub const FORMAT_RGB565: u32 = 2;

struct Hw {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    width: i32,
    height: i32,
}

pub struct Video {
    gl: glow::Context,
    program: glow::Program,
    quad_buffer: glow::Buffer,
    hw: Option<Hw>,
    hw_frame: bool,
    screen_w: i32,
    screen_h: i32,
    texture: glow::Texture,
    tex_w: i32,
    tex_h: i32,
    tex_format: u32,
    bgr: i32,
    bgr_location: Option<glow::UniformLocation>,
    frame_w: u32,
    frame_h: u32,
    aspect: f32,
    pub dump_to: Option<PathBuf>,
    pub upload_us: u64,
    pub frames_shown: u64,
    convert: Vec<u16>,
}

fn set_texture_parameters(gl: &glow::Context) {
    unsafe {
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    }
}

impl Video {
    pub fn new(gl: glow::Context, screen_w: i32, screen_h: i32) -> Result<Video, String> {
        unsafe {
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(format!("video: shader compile failed: {}", gl.get_shader_info_log(shader)));
                }
                gl.attach_shader(program, shader);
            }
            gl.bind_attrib_location(program, 0, "pos");
            gl.bind_attrib_location(program, 1, "uv");
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(format!("video: shader link failed: {}", gl.get_program_info_log(program)));
            }
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "tex").as_ref(), 0);
            let bgr_location = gl.get_uniform_location(program, "bgr");

            let texture = gl.create_texture()?;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            set_texture_parameters(&gl);
            let quad_buffer = gl.create_buffer()?;
            gl.clear_color(0.0, 0.0, 0.0, 1.0);

            let video = Video {
                gl,
                program,
                quad_buffer,
                hw: None,
                hw_frame: false,
                screen_w,
                screen_h,
                texture,
                tex_w: 0,
                tex_h: 0,
                tex_format: u32::MAX,
                bgr: 0,
                bgr_location,
                frame_w: 0,
                frame_h: 0,
                aspect: 0.0,
                dump_to: None,
                upload_us: 0,
                frames_shown: 0,
                convert: Vec::new(),
            };
            video.bind_quad();
            Ok(video)
        }
    }

    fn bind_quad(&self) {
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad_buffer));
            self.gl.enable_vertex_attrib_array(0);
            self.gl.enable_vertex_attrib_array(1);
            self.gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            self.gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        }
    }

    pub fn hw_init(&mut self, width: u32, height: u32, depth: bool, stencil: bool) -> Result<(), String> {
        let gl = &self.gl;
        let (width, height) = (width as i32, height as i32);
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            set_texture_parameters(gl);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                PixelUnpackData::Slice(None),
            );
            let framebuffer = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            if depth || stencil {
                let renderbuffer = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(renderbuffer));
                let (format, attachment) = if stencil {
                    (glow::DEPTH24_STENCIL8, glow::DEPTH_STENCIL_ATTACHMENT)
                } else {
                    (glow::DEPTH_COMPONENT16, glow::DEPTH_ATTACHMENT)
                };
                gl.renderbuffer_storage(glow::RENDERBUFFER, format, width, height);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, attachment, glow::RENDERBUFFER, Some(renderbuffer));
                gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            }
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("video: framebuffer status {status:#x}"));
            }
            log::info!("video: hardware framebuffer {width}x{height}, depth {depth}, stencil {stencil}");
            self.hw = Some(Hw { framebuffer, texture, width, height });
            Ok(())
        }
    }

    pub fn hw_framebuffer(&self) -> u32 {
        self.hw.as_ref().map_or(0, |hw| hw.framebuffer.0.get())
    }

    // A hardware frame has its origin at the bottom left, so the quad is flipped compared to a software frame.
    pub fn hw_present(&mut self, width: u32, height: u32) {
        let Some(hw) = &self.hw else { return };
        let (hw_w, hw_h, framebuffer) = (hw.width, hw.height, hw.framebuffer);
        if let Some(path) = self.dump_to.take() {
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            unsafe {
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
                self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
                self.gl.read_pixels(
                    0,
                    0,
                    width as i32,
                    height as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    PixelPackData::Slice(Some(&mut pixels)),
                );
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            }
            let rows: Vec<u8> = pixels.chunks(width as usize * 4).rev().flatten().copied().collect();
            report_dump(&path, dump_ppm(&path, &rows, width, height, width as usize, PixelOrder::Rgba));
        }
        if !self.hw_frame || width != self.frame_w || height != self.frame_h {
            self.hw_frame = true;
            self.frame_w = width;
            self.frame_h = height;
            self.tex_w = hw_w;
            self.tex_h = hw_h;
            self.tex_format = u32::MAX;
            self.layout();
        }
    }

    pub fn upload(&mut self, data: *const u8, width: u32, height: u32, pitch: usize, format: u32) {
        if self.hw_frame {
            self.hw_frame = false;
            self.tex_w = 0;
            self.tex_h = 0;
            self.frame_w = 0;
        }
        let bpp = if format == FORMAT_XRGB8888 { 4 } else { 2 };
        let row_pixels = pitch / bpp;
        let bytes = pitch * height as usize;
        let (gl_format, gl_type) =
            if format == FORMAT_XRGB8888 { (glow::RGBA, glow::UNSIGNED_BYTE) } else { (glow::RGB, glow::UNSIGNED_SHORT_5_6_5) };
        let mut pixels = unsafe { std::slice::from_raw_parts(data, bytes) };
        if format == FORMAT_0RGB1555 {
            let count = row_pixels * height as usize;
            self.convert.resize(count, 0);
            let src = unsafe { std::slice::from_raw_parts(data as *const u16, count) };
            for (dst, &p) in self.convert.iter_mut().zip(src) {
                *dst = ((p & 0x7fe0) << 1) | (p & 0x1f) | ((p & 0x200) >> 4);
            }
            pixels = unsafe { std::slice::from_raw_parts(self.convert.as_ptr().cast(), count * 2) };
        }
        if let Some(path) = self.dump_to.take() {
            let order = if format == FORMAT_XRGB8888 { PixelOrder::Xrgb } else { PixelOrder::Rgb565 };
            report_dump(&path, dump_ppm(&path, pixels, width, height, row_pixels, order));
        }
        let started = Instant::now();
        let row_pixels = row_pixels as i32;
        unsafe {
            let gl = &self.gl;
            if row_pixels > self.tex_w || height as i32 > self.tex_h || format != self.tex_format {
                self.tex_w = row_pixels.max(self.tex_w);
                self.tex_h = (height as i32).max(self.tex_h);
                self.tex_format = format;
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    gl_format as i32,
                    self.tex_w,
                    self.tex_h,
                    0,
                    gl_format,
                    gl_type,
                    PixelUnpackData::Slice(None),
                );
                self.bgr = (format == FORMAT_XRGB8888) as i32;
                gl.uniform_1_i32(self.bgr_location.as_ref(), self.bgr);
            }
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, if pitch.is_multiple_of(4) { 4 } else { 1 });
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                row_pixels,
                height as i32,
                gl_format,
                gl_type,
                PixelUnpackData::Slice(Some(pixels)),
            );
        }
        self.upload_us += started.elapsed().as_micros() as u64;
        if width != self.frame_w || height != self.frame_h {
            self.frame_w = width;
            self.frame_h = height;
            self.layout();
        }
    }

    pub fn set_aspect(&mut self, aspect: f32) {
        self.aspect = aspect;
        self.layout();
    }

    fn layout(&mut self) {
        if self.frame_w == 0 || self.tex_w == 0 {
            return;
        }
        let aspect = if self.aspect > 0.0 { self.aspect } else { self.frame_w as f32 / self.frame_h as f32 };
        let screen = self.screen_w as f32 / self.screen_h as f32;
        let (sx, sy) = if aspect > screen { (1.0, screen / aspect) } else { (aspect / screen, 1.0) };
        let u = self.frame_w as f32 / self.tex_w as f32;
        let v = self.frame_h as f32 / self.tex_h as f32;
        let (bottom, top) = if self.hw_frame { (0.0, v) } else { (v, 0.0) };
        let quad: [f32; 16] = [-sx, -sy, 0.0, bottom, sx, -sy, u, bottom, -sx, sy, 0.0, top, sx, sy, u, top];
        let bytes: Vec<u8> = quad.iter().flat_map(|f| f.to_ne_bytes()).collect();
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad_buffer));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
        }
    }

    pub fn draw(&mut self) {
        let gl = &self.gl;
        unsafe {
            if self.hw.is_some() {
                self.reset_state();
            }
            gl.viewport(0, 0, self.screen_w, self.screen_h);
            gl.clear(glow::COLOR_BUFFER_BIT);
            if self.frame_w == 0 {
                return;
            }
            let texture = match &self.hw {
                Some(hw) if self.hw_frame => hw.texture,
                _ => self.texture,
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
        self.frames_shown += 1;
    }

    // A hardware core shares the GL context, so it can leave any state behind.
    unsafe fn reset_state(&self) {
        let gl = &self.gl;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_vertex_array(None);
            for cap in GL_STATE_CAPS {
                gl.disable(cap);
            }
            gl.color_mask(true, true, true, true);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            self.bind_quad();
            gl.uniform_1_i32(self.bgr_location.as_ref(), if self.hw_frame { 0 } else { self.bgr });
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
        }
    }
}

fn report_dump(path: &Path, result: Result<(), String>) {
    match result {
        Ok(()) => log::info!("video: frame written to {}", path.display()),
        Err(e) => log::warn!("video: {e}"),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum PixelOrder {
    Xrgb,
    Rgb565,
    Rgba,
}

fn dump_ppm(path: &Path, pixels: &[u8], width: u32, height: u32, row_pixels: usize, order: PixelOrder) -> Result<(), String> {
    let mut out = Vec::with_capacity(32 + (width * height * 3) as usize);
    out.extend_from_slice(format!("P6\n{width} {height}\n255\n").as_bytes());
    for y in 0..height as usize {
        for x in 0..width as usize {
            let i = y * row_pixels + x;
            let (r, g, b) = match order {
                PixelOrder::Rgba => (pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2]),
                PixelOrder::Xrgb => {
                    let p = u32::from_ne_bytes([pixels[i * 4], pixels[i * 4 + 1], pixels[i * 4 + 2], pixels[i * 4 + 3]]);
                    ((p >> 16) as u8, (p >> 8) as u8, p as u8)
                }
                PixelOrder::Rgb565 => {
                    let p = u16::from_ne_bytes([pixels[i * 2], pixels[i * 2 + 1]]);
                    (((p >> 11) << 3) as u8, (((p >> 5) & 0x3f) << 2) as u8, ((p & 0x1f) << 3) as u8)
                }
            };
            out.extend_from_slice(&[r, g, b]);
        }
    }
    std::fs::write(path, &out).map_err(|e| format!("{}: {e}", path.display()))
}
