use crate::audio::Audio;
use crate::input::{Input, QUIT};
use crate::session::Session;
use crate::video::{self, Video};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
use std::time::Instant;

const ENV_SET_ROTATION: u32 = 1;
const ENV_GET_OVERSCAN: u32 = 2;
const ENV_GET_CAN_DUPE: u32 = 3;
const ENV_SET_MESSAGE: u32 = 6;
const ENV_SHUTDOWN: u32 = 7;
const ENV_SET_PERFORMANCE_LEVEL: u32 = 8;
const ENV_GET_SYSTEM_DIRECTORY: u32 = 9;
const ENV_SET_PIXEL_FORMAT: u32 = 10;
const ENV_SET_INPUT_DESCRIPTORS: u32 = 11;
const ENV_SET_DISK_CONTROL_INTERFACE: u32 = 13;
const ENV_SET_HW_RENDER: u32 = 14;
const ENV_GET_VARIABLE: u32 = 15;
const ENV_SET_VARIABLES: u32 = 16;
const ENV_GET_VARIABLE_UPDATE: u32 = 17;
const ENV_SET_SUPPORT_NO_GAME: u32 = 18;
const ENV_GET_LOG_INTERFACE: u32 = 27;
const ENV_GET_SAVE_DIRECTORY: u32 = 31;
const ENV_SET_SYSTEM_AV_INFO: u32 = 32;
const ENV_SET_SUBSYSTEM_INFO: u32 = 34;
const ENV_SET_CONTROLLER_INFO: u32 = 35;
const ENV_SET_MEMORY_MAPS: u32 = 36;
const ENV_SET_GEOMETRY: u32 = 37;
const ENV_GET_LANGUAGE: u32 = 39;
const ENV_SET_SERIALIZATION_QUIRKS: u32 = 44;
const ENV_GET_INPUT_BITMASKS: u32 = 51;
const ENV_GET_CORE_OPTIONS_VERSION: u32 = 52;
const ENV_SET_CORE_OPTIONS_DISPLAY: u32 = 55;
const ENV_GET_PREFERRED_HW_RENDER: u32 = 56;
const ENV_SET_AUDIO_BUFFER_STATUS_CALLBACK: u32 = 62;
const ENV_SET_MINIMUM_AUDIO_LATENCY: u32 = 63;
const HW_CONTEXT_OPENGLES2: u32 = 2;
const HW_CONTEXT_OPENGLES3: u32 = 4;
const HW_CONTEXT_OPENGLES_VERSION: u32 = 5;
const HW_FRAME_BUFFER_VALID: usize = usize::MAX;
const MEMORY_SAVE_RAM: u32 = 0;
const API_VERSION: u32 = 1;
const SCREENSAVER_RESET_FRAMES: u64 = 1800;

type Ptr = *mut c_void;

#[repr(C)]
struct SystemInfo {
    library_name: *const c_char,
    library_version: *const c_char,
    valid_extensions: *const c_char,
    need_fullpath: bool,
    block_extract: bool,
}

#[repr(C)]
struct GameInfo {
    path: *const c_char,
    data: *const c_void,
    size: usize,
    meta: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Geometry {
    base_width: u32,
    base_height: u32,
    max_width: u32,
    max_height: u32,
    aspect_ratio: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AvInfo {
    geometry: Geometry,
    fps: f64,
    sample_rate: f64,
}

#[repr(C)]
struct Variable {
    key: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct HwRender {
    context_type: u32,
    context_reset: Option<unsafe extern "C" fn()>,
    get_current_framebuffer: unsafe extern "C" fn() -> usize,
    get_proc_address: unsafe extern "C" fn(*const c_char) -> Ptr,
    depth: bool,
    stencil: bool,
    bottom_left_origin: bool,
    version_major: u32,
    version_minor: u32,
    cache_context: bool,
    context_destroy: Option<unsafe extern "C" fn()>,
    debug_context: bool,
}

#[derive(Clone, Copy)]
struct HwRequest {
    context_reset: Option<unsafe extern "C" fn()>,
    context_destroy: Option<unsafe extern "C" fn()>,
    depth: bool,
    stencil: bool,
}

#[repr(C)]
struct Message {
    msg: *const c_char,
    frames: u32,
}

type EnvironmentFn = unsafe extern "C" fn(u32, Ptr) -> bool;
type VideoFn = unsafe extern "C" fn(*const c_void, u32, u32, usize);
type AudioSampleFn = unsafe extern "C" fn(i16, i16);
type AudioBatchFn = unsafe extern "C" fn(*const i16, usize) -> usize;
type InputPollFn = unsafe extern "C" fn();
type InputStateFn = unsafe extern "C" fn(u32, u32, u32, u32) -> i16;
type AudioStatusFn = unsafe extern "C" fn(bool, u32, bool);

struct Api {
    library: Ptr,
    set_environment: unsafe extern "C" fn(EnvironmentFn),
    set_video_refresh: unsafe extern "C" fn(VideoFn),
    set_audio_sample: unsafe extern "C" fn(AudioSampleFn),
    set_audio_sample_batch: unsafe extern "C" fn(AudioBatchFn),
    set_input_poll: unsafe extern "C" fn(InputPollFn),
    set_input_state: unsafe extern "C" fn(InputStateFn),
    init: unsafe extern "C" fn(),
    deinit: unsafe extern "C" fn(),
    api_version: unsafe extern "C" fn() -> u32,
    get_system_info: unsafe extern "C" fn(*mut SystemInfo),
    get_system_av_info: unsafe extern "C" fn(*mut AvInfo),
    run: unsafe extern "C" fn(),
    reset: unsafe extern "C" fn(),
    serialize_size: unsafe extern "C" fn() -> usize,
    serialize: unsafe extern "C" fn(Ptr, usize) -> bool,
    unserialize: unsafe extern "C" fn(*const c_void, usize) -> bool,
    load_game: unsafe extern "C" fn(*const GameInfo) -> bool,
    unload_game: unsafe extern "C" fn(),
    get_memory_data: unsafe extern "C" fn(u32) -> Ptr,
    get_memory_size: unsafe extern "C" fn(u32) -> usize,
}

macro_rules! api {
    ($handle:expr, $($field:ident = $symbol:literal),*) => {
        Api {
            library: $handle,
            $($field: {
                let address = unsafe { libc::dlsym($handle, concat!($symbol, "\0").as_ptr().cast()) };
                if address.is_null() {
                    return Err(String::from(concat!("core: no ", $symbol)));
                }
                unsafe { std::mem::transmute::<Ptr, _>(address) }
            },)*
        }
    };
}

impl Api {
    // The ELF loader of loader shims dlopen and dlsym of the app and maps the core itself.
    // The field types of Api give the target of each transmute.
    #[allow(clippy::missing_transmute_annotations)]
    fn load(path: &Path) -> Result<Api, String> {
        let name = cstring(&path.to_string_lossy());
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW) };
        if handle.is_null() {
            let reason = unsafe { libc::dlerror() };
            let reason = if reason.is_null() { String::new() } else { unsafe { CStr::from_ptr(reason) }.to_string_lossy().into_owned() };
            return Err(format!("core: dlopen {}: {reason}", path.display()));
        }
        Ok(api!(
            handle,
            set_environment = "retro_set_environment",
            set_video_refresh = "retro_set_video_refresh",
            set_audio_sample = "retro_set_audio_sample",
            set_audio_sample_batch = "retro_set_audio_sample_batch",
            set_input_poll = "retro_set_input_poll",
            set_input_state = "retro_set_input_state",
            init = "retro_init",
            deinit = "retro_deinit",
            api_version = "retro_api_version",
            get_system_info = "retro_get_system_info",
            get_system_av_info = "retro_get_system_av_info",
            run = "retro_run",
            reset = "retro_reset",
            serialize_size = "retro_serialize_size",
            serialize = "retro_serialize",
            unserialize = "retro_unserialize",
            load_game = "retro_load_game",
            unload_game = "retro_unload_game",
            get_memory_data = "retro_get_memory_data",
            get_memory_size = "retro_get_memory_size"
        ))
    }

    // Many cores do not reset their global variables in retro_deinit. Without dlclose, the next session gets the old values.
    fn close(self) {
        unsafe {
            (self.deinit)();
            libc::dlclose(self.library);
        }
    }
}

/// What the window wants the player to do next.
pub enum Activity {
    Run,
    Reset,
    Pause,
    Redraw,
}

pub trait Shell {
    fn update(&mut self, input: &mut Input) -> Result<Activity, String>;
    fn swap(&mut self) -> Result<(), String>;
    fn idle(&mut self) -> Result<(), String>;
}

struct Frontend {
    video: Video,
    input: Input,
    audio: Option<Audio>,
    pixel_format: u32,
    av: AvInfo,
    options: Vec<(CString, CString)>,
    overrides: Vec<(String, String)>,
    system_dir: CString,
    save_dir: CString,
    unknown: Vec<u32>,
    hw: Option<HwRequest>,
    audio_status: Option<AudioStatusFn>,
}

static FRONTEND: AtomicPtr<Frontend> = AtomicPtr::new(ptr::null_mut());
static EGL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static EGL_GET_PROC_ADDRESS: AtomicUsize = AtomicUsize::new(0);

fn frontend<'a>() -> &'a mut Frontend {
    unsafe { &mut *FRONTEND.load(Ordering::Relaxed) }
}

fn cstring(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

fn default_option(value: &str) -> &str {
    let choices = value.split_once("; ").map_or(value, |(_, c)| c);
    choices.split('|').next().unwrap_or("")
}

unsafe extern "C" fn environment(cmd: u32, data: Ptr) -> bool {
    let f = frontend();
    unsafe {
        match cmd & 0xffff {
            ENV_SET_ROTATION | ENV_SET_PERFORMANCE_LEVEL | ENV_SET_INPUT_DESCRIPTORS | ENV_SET_DISK_CONTROL_INTERFACE => true,
            ENV_SET_SUBSYSTEM_INFO | ENV_SET_CONTROLLER_INFO | ENV_SET_MEMORY_MAPS | ENV_SET_SERIALIZATION_QUIRKS => true,
            ENV_SET_SUPPORT_NO_GAME | ENV_SET_CORE_OPTIONS_DISPLAY | ENV_GET_INPUT_BITMASKS | ENV_SET_MINIMUM_AUDIO_LATENCY => true,
            ENV_GET_OVERSCAN => {
                *(data as *mut bool) = false;
                true
            }
            ENV_GET_CAN_DUPE => {
                *(data as *mut bool) = true;
                true
            }
            ENV_SET_MESSAGE => {
                let message = &*(data as *const Message);
                log::info!("core: message {}", CStr::from_ptr(message.msg).to_string_lossy());
                true
            }
            ENV_SHUTDOWN => {
                log::info!("core: shutdown");
                QUIT.store(true, Ordering::Relaxed);
                true
            }
            ENV_GET_SYSTEM_DIRECTORY => {
                *(data as *mut *const c_char) = f.system_dir.as_ptr();
                true
            }
            ENV_GET_SAVE_DIRECTORY => {
                *(data as *mut *const c_char) = f.save_dir.as_ptr();
                true
            }
            ENV_SET_PIXEL_FORMAT => {
                let format = *(data as *const u32);
                let ok = format <= video::FORMAT_RGB565;
                if ok {
                    f.pixel_format = format;
                    log::info!("core: pixel format {format}");
                }
                ok
            }
            ENV_SET_VARIABLES => {
                let mut v = data as *const Variable;
                while !(*v).key.is_null() {
                    let key = CStr::from_ptr((*v).key).to_string_lossy();
                    let value = CStr::from_ptr((*v).value).to_string_lossy();
                    let chosen = f.overrides.iter().find(|(k, _)| *k == key).map_or(default_option(&value), |(_, o)| o.as_str());
                    f.options.push((cstring(&key), cstring(chosen)));
                    v = v.add(1);
                }
                log::info!("core: {} options", f.options.len());
                true
            }
            ENV_GET_VARIABLE => {
                let v = &mut *(data as *mut Variable);
                let key = CStr::from_ptr(v.key);
                match f.options.iter().find(|(k, _)| k.as_c_str() == key) {
                    Some((_, value)) => {
                        v.value = value.as_ptr();
                        true
                    }
                    None => {
                        v.value = ptr::null();
                        false
                    }
                }
            }
            ENV_GET_VARIABLE_UPDATE => {
                *(data as *mut bool) = false;
                true
            }
            ENV_SET_SYSTEM_AV_INFO => {
                f.av = *(data as *const AvInfo);
                log::info!("core: av info {} fps, aspect {}", f.av.fps, f.av.geometry.aspect_ratio);
                f.video.set_aspect(f.av.geometry.aspect_ratio);
                true
            }
            ENV_SET_GEOMETRY => {
                f.av.geometry = *(data as *const Geometry);
                f.video.set_aspect(f.av.geometry.aspect_ratio);
                true
            }
            ENV_GET_LOG_INTERFACE => {
                *(data as *mut usize) = retro_core_log as *const () as usize;
                true
            }
            ENV_SET_HW_RENDER => {
                let request = &mut *(data as *mut HwRender);
                let gles = matches!(request.context_type, HW_CONTEXT_OPENGLES2 | HW_CONTEXT_OPENGLES3 | HW_CONTEXT_OPENGLES_VERSION);
                log::info!(
                    "core: hardware context {} version {}.{}, {}",
                    request.context_type,
                    request.version_major,
                    request.version_minor,
                    if gles { "accepted" } else { "refused" }
                );
                if gles {
                    request.get_current_framebuffer = current_framebuffer;
                    request.get_proc_address = proc_address;
                    f.hw = Some(HwRequest {
                        context_reset: request.context_reset,
                        context_destroy: request.context_destroy,
                        depth: request.depth,
                        stencil: request.stencil,
                    });
                }
                gles
            }
            ENV_GET_PREFERRED_HW_RENDER => {
                *(data as *mut u32) = HW_CONTEXT_OPENGLES3;
                true
            }
            ENV_GET_LANGUAGE => {
                *(data as *mut u32) = 0;
                true
            }
            ENV_SET_AUDIO_BUFFER_STATUS_CALLBACK => {
                f.audio_status = if data.is_null() { None } else { *(data as *const Option<AudioStatusFn>) };
                true
            }
            ENV_GET_CORE_OPTIONS_VERSION => {
                *(data as *mut u32) = 0;
                true
            }
            _ => {
                if !f.unknown.contains(&cmd) {
                    f.unknown.push(cmd);
                    log::debug!("core: environment {cmd:#x} not supported");
                }
                false
            }
        }
    }
}

// retro_log_printf_t is variadic, and stable Rust cannot define a variadic function. On ARM EABI a
// va_list is a pointer to the arguments in memory, so the trampoline stores r2 and r3 directly
// below the stack arguments and passes that address on.
std::arch::global_asm!(
    ".arm",
    ".balign 4",
    ".globl retro_core_log",
    ".hidden retro_core_log",
    ".type retro_core_log, %function",
    "retro_core_log:",
    "push {{r2, r3}}",
    "push {{r4, lr}}",
    "add r2, sp, #8",
    "bl {log}",
    "pop {{r4, lr}}",
    "add sp, sp, #8",
    "bx lr",
    log = sym core_log,
);

unsafe extern "C" {
    fn retro_core_log();
    fn tizenforge_set_glibc_lookup(lookup: Option<unsafe extern "C" fn(*const c_char) -> usize>);
    fn vsnprintf(buf: *mut c_char, size: usize, format: *const c_char, args: Ptr) -> c_int;
}

unsafe extern "C" fn core_log(level: u32, format: *const c_char, args: Ptr) {
    let level = match level {
        0 => log::Level::Debug,
        1 => log::Level::Info,
        2 => log::Level::Warn,
        _ => log::Level::Error,
    };
    if level > log::max_level() {
        return;
    }
    let mut buf = [0u8; 400];
    let n = unsafe { vsnprintf(buf.as_mut_ptr().cast(), buf.len(), format, args) };
    if n < 0 {
        return;
    }
    let text = &buf[..(n as usize).min(buf.len() - 1)];
    log::log!(level, "core: {}", String::from_utf8_lossy(text).trim_end());
}

unsafe extern "C" fn current_framebuffer() -> usize {
    frontend().video.hw_framebuffer() as usize
}

unsafe extern "C" fn proc_address(name: *const c_char) -> Ptr {
    match EGL_GET_PROC_ADDRESS.load(Ordering::Relaxed) {
        0 => ptr::null_mut(),
        f => unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const c_char) -> Ptr>(f)(name) },
    }
}

// Some cores call GL and EGL functions directly and list no library for them.
unsafe extern "C" fn gl_function(name: *const c_char) -> usize {
    match unsafe { CStr::from_ptr(name) }.to_bytes() {
        [b'g', b'l', b'A'..=b'Z', ..] => unsafe { proc_address(name) as usize },
        [b'e', b'g', b'l', b'A'..=b'Z', ..] => unsafe { libc::dlsym(EGL.load(Ordering::Relaxed), name) as usize },
        _ => 0,
    }
}

fn init_proc_address() {
    unsafe {
        let egl = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW);
        let f = if egl.is_null() { ptr::null_mut() } else { libc::dlsym(egl, c"eglGetProcAddress".as_ptr()) };
        EGL.store(egl, Ordering::Relaxed);
        EGL_GET_PROC_ADDRESS.store(f as usize, Ordering::Relaxed);
    }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: u32, height: u32, pitch: usize) {
    if data.is_null() || width == 0 || height == 0 {
        return;
    }
    let f = frontend();
    if data as usize == HW_FRAME_BUFFER_VALID {
        f.video.hw_present(width, height);
        return;
    }
    f.video.upload(data.cast(), width, height, pitch, f.pixel_format);
}

unsafe extern "C" fn audio_sample(left: i16, right: i16) {
    if let Some(audio) = &mut frontend().audio {
        audio.push(&[left, right]);
    }
}

unsafe extern "C" fn audio_sample_batch(data: *const i16, frames: usize) -> usize {
    if let Some(audio) = &mut frontend().audio
        && !data.is_null()
    {
        audio.push(unsafe { std::slice::from_raw_parts(data, frames * 2) });
    }
    frames
}

unsafe extern "C" fn input_poll() {}

unsafe extern "C" fn input_state(port: u32, device: u32, index: u32, id: u32) -> i16 {
    frontend().input.state(port, device, index, id)
}

fn memory(api: &Api) -> Option<&'static mut [u8]> {
    let (data, size) = unsafe { ((api.get_memory_data)(MEMORY_SAVE_RAM), (api.get_memory_size)(MEMORY_SAVE_RAM)) };
    (!data.is_null() && size > 0).then(|| unsafe { std::slice::from_raw_parts_mut(data.cast(), size) })
}

fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // The TV can lose power during the write.
    let part = path.with_extension("part");
    std::fs::write(&part, data)?;
    std::fs::rename(part, path)
}

fn save_memory(api: &Api, path: &Path) {
    let Some(data) = memory(api) else { return };
    match write(path, data) {
        Ok(()) => log::info!("save: {} bytes of SRAM written to {}", data.len(), path.display()),
        Err(e) => log::warn!("save: {}: {e}", path.display()),
    }
}

fn load_memory(api: &Api, path: &Path) {
    let Ok(saved) = std::fs::read(path) else {
        log::info!("save: no SRAM file {}", path.display());
        return;
    };
    let Some(data) = memory(api) else {
        log::info!("save: the core has no SRAM");
        return;
    };
    let n = data.len().min(saved.len());
    data[..n].copy_from_slice(&saved[..n]);
    log::info!("save: {n} bytes of SRAM loaded from {}", path.display());
}

fn save_state(api: &Api, path: &Path) {
    let size = unsafe { (api.serialize_size)() };
    if size == 0 {
        log::info!("state: the core cannot serialize");
        return;
    }
    let mut data = vec![0u8; size];
    if !unsafe { (api.serialize)(data.as_mut_ptr().cast(), size) } {
        log::warn!("state: retro_serialize failed");
        return;
    }
    match write(path, &data) {
        Ok(()) => log::info!("state: {size} bytes written to {}", path.display()),
        Err(e) => log::warn!("state: {}: {e}", path.display()),
    }
}

// A state that crashes the core must not stop each later start, so the file goes before the core gets its data.
fn take_state(path: &Path) -> Option<Vec<u8>> {
    let data = std::fs::read(path).ok()?;
    match std::fs::remove_file(path) {
        Ok(()) => Some(data),
        Err(e) => {
            log::warn!("state: {}: {e}", path.display());
            None
        }
    }
}

fn save(api: &Api, session: &Session, pending_state: &Option<Vec<u8>>) {
    save_memory(api, &session.sram);
    let Some(path) = &session.state else { return };
    match pending_state {
        // The core did not take the state yet, so the file gets it back.
        Some(data) => {
            if let Err(e) = write(path, data) {
                log::warn!("state: {}: {e}", path.display());
            }
        }
        None => save_state(api, path),
    }
}

pub fn run(session: &Session, video: Video, input: Input, shell: &mut dyn Shell) -> Result<(), String> {
    let started = Instant::now();
    init_proc_address();
    unsafe { tizenforge_set_glibc_lookup(Some(gl_function)) };
    let api = Api::load(&session.core)?;
    log::info!("core: loaded {} in {} ms", session.core.display(), started.elapsed().as_millis());
    if unsafe { (api.api_version)() } != API_VERSION {
        return Err(String::from("core: wrong libretro API version"));
    }

    let mut f = Box::new(Frontend {
        video,
        input,
        audio: None,
        pixel_format: video::FORMAT_0RGB1555,
        av: AvInfo::default(),
        options: Vec::new(),
        overrides: session.options.clone(),
        system_dir: cstring(&session.system_dir.to_string_lossy()),
        save_dir: cstring(&session.save_dir.to_string_lossy()),
        unknown: Vec::new(),
        hw: None,
        audio_status: None,
    });
    FRONTEND.store(&mut *f, Ordering::Relaxed);

    let mut info = SystemInfo {
        library_name: ptr::null(),
        library_version: ptr::null(),
        valid_extensions: ptr::null(),
        need_fullpath: false,
        block_extract: false,
    };
    unsafe {
        (api.set_environment)(environment);
        (api.get_system_info)(&mut info);
        let text = |p: *const c_char| {
            if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
        };
        log::info!("core: {} {}, need_fullpath {}", text(info.library_name), text(info.library_version), info.need_fullpath);
        (api.set_video_refresh)(video_refresh);
        (api.set_audio_sample)(audio_sample);
        (api.set_audio_sample_batch)(audio_sample_batch);
        (api.set_input_poll)(input_poll);
        (api.set_input_state)(input_state);
        (api.init)();
    }

    let game_path = cstring(&session.game.to_string_lossy());
    let content = if info.need_fullpath {
        Vec::new()
    } else {
        std::fs::read(&session.game).map_err(|e| format!("{}: {e}", session.game.display()))?
    };
    let game = GameInfo {
        path: game_path.as_ptr(),
        data: if content.is_empty() { ptr::null() } else { content.as_ptr().cast() },
        size: content.len(),
        meta: ptr::null(),
    };
    if !unsafe { (api.load_game)(&game) } {
        api.close();
        FRONTEND.store(ptr::null_mut(), Ordering::Relaxed);
        return Err(format!("core: retro_load_game failed for {}", session.game.display()));
    }
    unsafe { (api.get_system_av_info)(&mut f.av) };
    let g = f.av.geometry;
    log::info!(
        "core: game loaded, {}x{} max {}x{}, aspect {}, {} fps",
        g.base_width,
        g.base_height,
        g.max_width,
        g.max_height,
        g.aspect_ratio,
        f.av.fps
    );
    f.video.set_aspect(g.aspect_ratio);
    if let Some(hw) = f.hw {
        f.video.hw_init(g.max_width, g.max_height, hw.depth, hw.stencil)?;
        if let Some(reset) = hw.context_reset {
            unsafe { reset() };
        }
    }
    f.audio = Audio::open(session.audio, f.av.sample_rate).map_err(|e| log::warn!("{e}")).ok().flatten();
    load_memory(&api, &session.sram);
    let mut pending_state = session.state.as_deref().and_then(take_state);

    let fps = if f.av.fps > 1.0 { f.av.fps } else { 60.0 };
    let mut frame = 0u64;
    let mut credit = 0.0f64;
    let mut last = Instant::now();
    let mut paused = false;
    let (mut window_start, mut window_frames, mut window_run_us, mut window_max_us, mut window_lag) = (last, 0u64, 0u64, 0u64, 0u64);
    let reason = loop {
        if QUIT.load(Ordering::Relaxed) {
            break "quit";
        }
        if session.frames > 0 && frame >= session.frames {
            break "frame limit";
        }
        let activity = shell.update(&mut f.input)?;
        if matches!(activity, Activity::Reset) {
            log::info!("core: reset at frame {frame}");
            pending_state = None;
            unsafe { (api.reset)() };
        } else if !matches!(activity, Activity::Run) {
            if !paused {
                paused = true;
                f.input.release_all();
                log::info!("core: pause at frame {frame}");
                // The TV can end an app in the background without a request.
                save(&api, session, &pending_state);
            }
            if matches!(activity, Activity::Redraw) {
                f.video.draw();
                shell.swap()?;
            } else {
                shell.idle()?;
            }
            continue;
        }
        if paused {
            paused = false;
            log::info!("core: resume at frame {frame}");
            (credit, last) = (0.0, Instant::now());
        }
        let now = Instant::now();
        credit += (now - last).as_secs_f64() * fps;
        last = now;
        if credit > 3.0 {
            window_lag += credit as u64 - 3;
            credit = 3.0;
        }
        while credit >= 1.0 {
            credit -= 1.0;
            if let Some(state) = &pending_state {
                if unsafe { (api.unserialize)(state.as_ptr().cast(), state.len()) } {
                    log::info!("state: {} bytes loaded at frame {frame}", state.len());
                    pending_state = None;
                } else if frame >= 10 {
                    log::warn!("state: retro_unserialize failed");
                    pending_state = None;
                }
            }
            if let Some((_, path)) = session.dumps.iter().find(|(at, _)| *at == frame) {
                f.video.dump_to = Some(path.clone());
            }
            f.input.poll(frame);
            if let (Some(report), Some(audio)) = (f.audio_status, &f.audio) {
                let (occupancy, underrun_likely) = audio.occupancy();
                unsafe { report(true, occupancy, underrun_likely) };
            }
            let t = Instant::now();
            unsafe { (api.run)() };
            let spent = t.elapsed().as_micros() as u64;
            window_run_us += spent;
            window_max_us = window_max_us.max(spent);
            window_frames += 1;
            frame += 1;
            if frame.is_multiple_of(SCREENSAVER_RESET_FRAMES) {
                tizenforge_window::screensaver::reset();
            }
        }
        f.video.draw();
        shell.swap()?;
        if session.stats_every > 0 && window_frames >= session.stats_every {
            let elapsed = window_start.elapsed().as_micros().max(1) as u64;
            log::info!(
                "speed: {} frames in {} ms = {:.2} fps of {:.2}, run avg {} us max {} us, upload avg {} us, lag {}, shown {}",
                window_frames,
                elapsed / 1000,
                window_frames as f64 * 1e6 / elapsed as f64,
                fps,
                window_run_us / window_frames,
                window_max_us,
                f.video.upload_us / window_frames,
                window_lag,
                f.video.frames_shown
            );
            if let Some(audio) = &mut f.audio {
                log::info!("audio: buffer {} frames, dropped {}", audio.fill(), audio.take_dropped());
            }
            f.video.upload_us = 0;
            (window_start, window_frames, window_run_us, window_max_us, window_lag) = (Instant::now(), 0, 0, 0, 0);
        }
    };
    log::info!("core: stop after {frame} frames, reason {reason}");

    f.audio = None;
    save(&api, session, &pending_state);
    unsafe {
        (api.unload_game)();
        if let Some(destroy) = f.hw.and_then(|hw| hw.context_destroy) {
            destroy();
        }
    }
    api.close();
    FRONTEND.store(ptr::null_mut(), Ordering::Relaxed);
    Ok(())
}
