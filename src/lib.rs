mod audio;
mod input;
mod retro;
mod session;
mod video;

use input::{BACK, Input, QUIT};
use retro::{Activity, Shell};
use session::Session;
use std::error::Error;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tizenforge_app::{Application, Event};
use tizenforge_gamepad::GamepadsEvent;
use tizenforge_window::{self as window, HEIGHT, WIDTH, Window, egl, gl, key, screensaver};

tizenforge_app::app_main!(main);

fn main(app: &Application) -> Result<(), Box<dyn Error>> {
    let folders = app.directory_info();
    let mut session = Session::load(&folders.resource, &folders.data)?;
    let window = Window::new(app)?;
    let context = egl::Context::new(&window)?;
    let video = video::Video::new(gl::load(&context)?, WIDTH, HEIGHT)?;
    let input = Input::new(app, session.devices, std::mem::take(&mut session.replay));
    let _screensaver = screensaver::Hold::new();
    let mut screen = Screen { app, window, context, events: Vec::new(), paused: false, frame_due: false };
    screen.raise();
    retro::run(&session, video, input, &mut screen)?;
    Ok(())
}

struct Screen<'a> {
    app: &'a Application,
    window: Window,
    context: egl::Context,
    events: Vec<Event>,
    paused: bool,
    frame_due: bool,
}

impl Screen<'_> {
    fn raise(&self) {
        if let Err(e) = self.window.activate() {
            log::info!("retro: activate: {e}");
        }
    }

    fn wait(&mut self, timeout: Duration) -> Result<(), String> {
        self.events.extend(self.app.wait(timeout).map_err(|e| e.to_string())?);
        Ok(())
    }
}

impl Shell for Screen<'_> {
    fn update(&mut self, input: &mut Input) -> Result<Activity, String> {
        self.wait(Duration::ZERO)?;
        if self.app.stopped() {
            QUIT.store(true, Ordering::Relaxed);
        }
        let mut reset = false;
        for event in std::mem::take(&mut self.events) {
            match event {
                Event::AppControl(_) | Event::RaiseRequested => {
                    self.raise();
                    // The compositor shows a raised window only after its next frame.
                    self.frame_due = true;
                }
                Event::Pause => self.paused = true,
                Event::Resume => self.paused = false,
                event => {
                    if let Some(GamepadsEvent::GamepadServiceChanged) = GamepadsEvent::from_event(&event) {
                        input.gamepads_changed();
                    }
                }
            }
        }
        for event in self.window.events() {
            match event {
                window::Event::Key(k) => {
                    if k.pressed && key::is_back(k.code) {
                        BACK.store(true, Ordering::Relaxed);
                    }
                    reset |= k.pressed && k.code == key::RED;
                    input.key(k.code, k.pressed);
                }
                window::Event::Redraw => self.frame_due = true,
                _ => {}
            }
        }
        Ok(match (self.paused, std::mem::take(&mut self.frame_due)) {
            (false, _) if reset => Activity::Reset,
            (false, _) => Activity::Run,
            (true, true) => Activity::Redraw,
            (true, false) => Activity::Pause,
        })
    }

    fn swap(&mut self) -> Result<(), String> {
        self.context.swap().map_err(|e| e.to_string())
    }

    fn idle(&mut self) -> Result<(), String> {
        self.wait(Duration::from_millis(100))
    }
}
