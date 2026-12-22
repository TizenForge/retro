use crate::session::Replay;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tizenforge_app::Application;
use tizenforge_gamepad::{GamepadService, GamepadServiceWatch, ServiceInput, ServicePad};

pub const PORTS: usize = 4;
const DEVICE_JOYPAD: u32 = 1;
const DEVICE_ANALOG: u32 = 5;
const ID_JOYPAD_MASK: u32 = 256;
const B: u16 = 1 << 0;
const Y: u16 = 1 << 1;
const SELECT: u16 = 1 << 2;
const START: u16 = 1 << 3;
const UP: u16 = 1 << 4;
const DOWN: u16 = 1 << 5;
const LEFT: u16 = 1 << 6;
const RIGHT: u16 = 1 << 7;
const A: u16 = 1 << 8;
const X: u16 = 1 << 9;
const L: u16 = 1 << 10;
const R: u16 = 1 << 11;
const L2: u16 = 1 << 12;
const R2: u16 = 1 << 13;
const L3: u16 = 1 << 14;
const R3: u16 = 1 << 15;

const QUIT_HOLD_POLLS: u32 = 60;

// The service names the buttons by their label, and the labels of Nintendo have other positions: (code, others, Nintendo).
const FACE_BUTTONS: [(i32, u16, u16); 4] = [(0, B, A), (1, A, B), (2, Y, X), (3, X, Y)];
const BUTTONS: [(i32, u16); 8] = [(4, L), (5, R), (6, L2), (7, R2), (10, L3), (11, R3), (12, SELECT), (13, START)];
const GUIDE: i32 = 14;
const STICK_AXES: [i32; 4] = [0, 1, 3, 4];
const TRIGGER_AXES: [(i32, u16); 2] = [(2, L2), (5, R2)];
const HAT_X: i32 = 16;
const HAT_Y: i32 = 17;
const KIND_BUTTON: i32 = 1;
const KIND_AXIS: i32 = 3;

// The service waits up to 10 ms for an input, but it gives an error at once when the app does not have the focus.
const IDLE: Duration = Duration::from_millis(10);
const RESCAN: Duration = Duration::from_secs(1);
const STALE_US: u32 = 1_000_000;

// Remote keys of the Wayland seat: the compositor also sends part of an ungrabbed pad as these keys.
const REMOTE: [(u32, u16); 9] =
    [(103, UP), (108, DOWN), (105, LEFT), (106, RIGHT), (28, A), (352, A), (14, B), (207, START), (563, SELECT)];

pub static QUIT: AtomicBool = AtomicBool::new(false);
pub static BACK: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Range {
    min: i32,
    max: i32,
}

impl Range {
    fn of(pad: &ServicePad, axis: i32) -> Range {
        match pad.range(axis) {
            Ok((min, max)) if max > min => Range { min, max },
            _ => Range { min: -32768, max: 32767 },
        }
    }

    fn scale(&self, value: i32) -> i16 {
        let mid = (self.min as i64 + self.max as i64) / 2;
        let half = ((self.max as i64 - self.min as i64) / 2).max(1);
        ((value as i64 - mid) * 32767 / half).clamp(-32767, 32767) as i16
    }
}

#[derive(Clone, Copy, Default)]
struct State {
    buttons: u16,
    hat: u16,
    triggers: u16,
    sticks: [i16; 4],
}

impl State {
    fn mask(&self) -> u16 {
        self.buttons | self.hat | self.triggers
    }
}

struct Pad {
    uid: String,
    service: ServicePad,
    face: [(i32, u16); 4],
    stick_ranges: [Range; 4],
    trigger_ranges: [Range; 2],
}

impl Pad {
    fn new(uid: &str, service: ServicePad) -> Pad {
        Pad {
            uid: uid.into(),
            face: face_buttons(uid),
            stick_ranges: STICK_AXES.map(|axis| Range::of(&service, axis)),
            trigger_ranges: TRIGGER_AXES.map(|(axis, _)| Range::of(&service, axis)),
            service,
        }
    }

    fn apply(&self, state: &mut State, input: ServiceInput) {
        let ServiceInput { kind, code, value, .. } = input;
        match kind {
            KIND_BUTTON if code == GUIDE => {
                // The service keeps the inputs of a paused app, and an old press must not close the game.
                if value == 1 && age_us(input.time) < STALE_US {
                    log::info!("input: quit by the home button");
                    QUIT.store(true, Ordering::Relaxed);
                }
            }
            KIND_BUTTON => {
                if let Some(&(_, bit)) = self.face.iter().chain(&BUTTONS).find(|(button, _)| *button == code) {
                    set(&mut state.buttons, bit, value != 0);
                }
            }
            KIND_AXIS => {
                if let Some(i) = STICK_AXES.iter().position(|&a| a == code) {
                    state.sticks[i] = self.stick_ranges[i].scale(value);
                } else if let Some(i) = TRIGGER_AXES.iter().position(|&(a, _)| a == code) {
                    set(&mut state.triggers, TRIGGER_AXES[i].1, self.trigger_ranges[i].scale(value) > 0);
                } else if code == HAT_X {
                    state.hat = (state.hat & !(LEFT | RIGHT)) | direction(value, LEFT, RIGHT);
                } else if code == HAT_Y {
                    state.hat = (state.hat & !(UP | DOWN)) | direction(value, UP, DOWN);
                }
            }
            _ => {}
        }
    }
}

fn set(mask: &mut u16, bit: u16, on: bool) {
    if on {
        *mask |= bit;
    } else {
        *mask &= !bit;
    }
}

fn face_buttons(uid: &str) -> [(i32, u16); 4] {
    let nintendo = uid.to_ascii_lowercase().contains("vid_057e");
    FACE_BUTTONS.map(|(code, other, label)| (code, if nintendo { label } else { other }))
}

// The time of an input is the wall clock in microseconds, cut to 32 bits.
fn age_us(time: i64) -> u32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros();
    (now as u32).wrapping_sub(time as u32)
}

fn direction(value: i32, negative: u16, positive: u16) -> u16 {
    match value.signum() {
        -1 => negative,
        1 => positive,
        _ => 0,
    }
}

#[derive(Default)]
struct Shared {
    states: Mutex<Vec<State>>,
    active: AtomicBool,
    changed: AtomicBool,
    stop: AtomicBool,
}

impl Shared {
    fn states(&self) -> std::sync::MutexGuard<'_, Vec<State>> {
        self.states.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// Each call waits for the service, so a thread reads the pads and the game takes their last state.
struct Reader {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    _watch: GamepadServiceWatch,
}

impl Reader {
    fn new(app: &Application) -> Result<Reader, Box<dyn std::error::Error>> {
        let service = GamepadService::open()?;
        let watch = service.watch(app)?;
        let shared = Arc::new(Shared::default());
        let thread = std::thread::Builder::new().name("gamepad".into()).spawn({
            let shared = shared.clone();
            move || read(&service, &shared)
        })?;
        Ok(Reader { shared, thread: Some(thread), _watch: watch })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read(service: &GamepadService, shared: &Shared) {
    let mut pads: Vec<Pad> = Vec::new();
    let mut scanned: Option<Instant> = None;
    let mut paused = false;
    while !shared.stop.load(Ordering::Relaxed) {
        if !shared.active.load(Ordering::Relaxed) {
            paused = true;
            std::thread::sleep(IDLE);
            continue;
        }
        if std::mem::take(&mut paused) {
            // A gamepad that left and came back during the pause has the same UID, but its old connection is dead.
            pads.clear();
            shared.states().clear();
            scanned = None;
        }
        let due = pads.is_empty() && scanned.is_none_or(|at| at.elapsed() >= RESCAN);
        if shared.changed.swap(false, Ordering::Relaxed) || due {
            scanned = Some(Instant::now());
            if let Err(e) = scan(service, shared, &mut pads) {
                log::debug!("input: {e}");
            }
        }
        let start = Instant::now();
        let mut idle = true;
        for (port, pad) in pads.iter().enumerate() {
            let inputs = pad.service.inputs().unwrap_or_else(|e| {
                log::debug!("input: {e}");
                Vec::new()
            });
            idle &= inputs.is_empty();
            // A pause clears the states, and an input that this thread already has must not set them again.
            let mut states = shared.states();
            if !inputs.is_empty() && shared.active.load(Ordering::Relaxed) {
                let before = states[port].mask();
                inputs.into_iter().for_each(|input| pad.apply(&mut states[port], input));
                if states[port].mask() != before {
                    log::debug!("input: port {port} buttons {:#06x}", states[port].mask());
                }
            }
        }
        if idle {
            std::thread::sleep(IDLE.saturating_sub(start.elapsed()));
        }
    }
}

fn scan(service: &GamepadService, shared: &Shared, pads: &mut Vec<Pad>) -> tizenforge_app::Result<()> {
    let list = service.list()?;
    for port in (0..pads.len()).rev().filter(|&port| !list.iter().any(|g| g.uid == pads[port].uid)).collect::<Vec<_>>() {
        log::info!("input: gamepad of port {port} removed");
        shared.states().remove(port);
        pads.remove(port);
    }
    for gamepad in list {
        if pads.iter().any(|pad| pad.uid == gamepad.uid) {
            continue;
        }
        let pad = Pad::new(&gamepad.uid, service.connect(&gamepad.uid)?);
        log::info!("input: gamepad {:?} on port {}", gamepad.name, pads.len());
        pads.push(pad);
        shared.states().push(State::default());
    }
    Ok(())
}

pub struct Input {
    pads: Vec<State>,
    reader: Option<Reader>,
    remote: u16,
    replay: Vec<Replay>,
    replay_pos: usize,
    replay_mask: [u16; PORTS],
    quit_hold: u32,
}

impl Input {
    pub fn new(app: &Application, devices: bool, mut replay: Vec<Replay>) -> Input {
        replay.sort_by_key(|r| r.frame);
        log::info!("input: devices {}, {} replay events", if devices { "on" } else { "off" }, replay.len());
        Input {
            pads: Vec::new(),
            reader: if devices { Reader::new(app).map_err(|e| log::warn!("input: {e}")).ok() } else { None },
            remote: 0,
            replay,
            replay_pos: 0,
            replay_mask: [0; PORTS],
            quit_hold: 0,
        }
    }

    pub fn key(&mut self, code: u32, pressed: bool) {
        if let Some(&(_, bit)) = REMOTE.iter().find(|(c, _)| *c == code) {
            if pressed {
                self.remote |= bit;
            } else {
                self.remote &= !bit;
            }
        }
    }

    pub fn gamepads_changed(&self) {
        if let Some(reader) = &self.reader {
            reader.shared.changed.store(true, Ordering::Relaxed);
        }
    }

    pub fn release_all(&mut self) {
        self.remote = 0;
        self.pads.fill(State::default());
        if let Some(reader) = &self.reader {
            let mut states = reader.shared.states();
            reader.shared.active.store(false, Ordering::Relaxed);
            states.fill(State::default());
        }
    }

    pub fn poll(&mut self, frame: u64) {
        while let Some(r) = self.replay.get(self.replay_pos).filter(|r| r.frame <= frame) {
            if r.port < PORTS {
                self.replay_mask[r.port] = r.mask;
            }
            self.replay_pos += 1;
        }
        if let Some(reader) = &self.reader {
            reader.shared.active.store(true, Ordering::Relaxed);
            self.pads.clone_from(&reader.shared.states());
        }
        // The TV also sends the circle button as a Back key, so Back quits only without a gamepad.
        if BACK.swap(false, Ordering::Relaxed) && self.pads.is_empty() {
            log::info!("input: quit by the back key");
            QUIT.store(true, Ordering::Relaxed);
        }
        let combo = SELECT | START;
        if self.pads.iter().any(|p| p.mask() & combo == combo) {
            self.quit_hold += 1;
            if self.quit_hold == QUIT_HOLD_POLLS {
                log::info!("input: quit by select and start");
                QUIT.store(true, Ordering::Relaxed);
            }
        } else {
            self.quit_hold = 0;
        }
    }

    fn mask(&self, port: usize) -> u16 {
        if port >= PORTS {
            return 0;
        }
        let remote = if port == 0 { self.remote } else { 0 };
        self.replay_mask[port] | remote | self.pads.get(port).map_or(0, State::mask)
    }

    pub fn state(&self, port: u32, device: u32, index: u32, id: u32) -> i16 {
        let port = port as usize;
        match device & 0xff {
            DEVICE_JOYPAD if id == ID_JOYPAD_MASK => self.mask(port) as i16,
            DEVICE_JOYPAD if id < 16 => ((self.mask(port) >> id) & 1) as i16,
            DEVICE_ANALOG if index < 2 && id < 2 => self.pads.get(port).map_or(0, |p| p.sticks[(index * 2 + id) as usize]),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_buttons_follow_the_maker() {
        let buttons = |uid| face_buttons(uid).map(|(_, bit)| bit);
        assert_eq!(buttons(r"UNKNOWN\VID_045e\PID_02ea\-/81"), [B, A, Y, X]);
        assert_eq!(buttons(r"UNKNOWN\VID_054C\PID_05c4\-/81"), [B, A, Y, X]);
        assert_eq!(buttons(r"UNKNOWN\VID_057e\PID_2009\-/81"), [A, B, X, Y]);
    }

    #[test]
    fn a_range_scales_to_the_full_stick() {
        let range = Range { min: 0, max: 255 };
        assert_eq!([0, 127, 255].map(|v| range.scale(v)), [-32767, 0, 32767]);
    }
}
