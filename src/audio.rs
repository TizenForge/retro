use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use tizenforge_media::{AudioChannel, AudioPlayback, AudioSampleType};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Off,
    Silent,
    On,
}

const OUTPUT_RATE: f64 = 48000.0;
const RING: usize = 16384;
const CHUNK: usize = 512;
const TARGET_FILL: usize = 2048;
// The core clock and the display clock differ a little, so the resample ratio follows the buffer fill.
const MAX_ADJUST: f64 = 0.005;

struct Shared {
    ring: UnsafeCell<Vec<u32>>,
    head: AtomicUsize,
    tail: AtomicUsize,
    running: AtomicBool,
    silent: bool,
}

// One producer (the core thread) and one consumer (the writer thread) share the ring through head and tail.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

pub struct Audio {
    shared: Arc<Shared>,
    writer: Option<JoinHandle<()>>,
    step: f64,
    phase: f64,
    previous: (f64, f64),
    dropped: usize,
}

impl Audio {
    pub fn open(mode: Mode, core_rate: f64) -> Result<Option<Audio>, String> {
        if mode == Mode::Off {
            log::info!("audio: off");
            return Ok(None);
        }
        let shared = Arc::new(Shared {
            ring: UnsafeCell::new(vec![0; RING]),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            running: AtomicBool::new(true),
            silent: mode == Mode::Silent,
        });
        let output =
            AudioPlayback::new(OUTPUT_RATE as u32, AudioChannel::Stereo, AudioSampleType::S16Le).map_err(|e| format!("audio: {e}"))?;
        output.prepare().map_err(|e| format!("audio: {e}"))?;
        let writer = std::thread::Builder::new()
            .name(String::from("audio"))
            .spawn({
                let shared = shared.clone();
                move || write_loop(&shared, &output)
            })
            .map_err(|e| format!("audio: thread: {e}"))?;
        let rate = if core_rate > 1000.0 { core_rate } else { OUTPUT_RATE };
        log::info!("audio: {mode:?}, core {rate} Hz resampled to {OUTPUT_RATE} Hz");
        Ok(Some(Audio { shared, writer: Some(writer), step: rate / OUTPUT_RATE, phase: 0.0, previous: (0.0, 0.0), dropped: 0 }))
    }

    pub fn push(&mut self, samples: &[i16]) {
        let s = &*self.shared;
        let tail = s.tail.load(Ordering::Relaxed);
        let fill = tail.wrapping_sub(s.head.load(Ordering::Acquire));
        let error = (fill as f64 - TARGET_FILL as f64) / TARGET_FILL as f64;
        let step = self.step * (1.0 + MAX_ADJUST * error.clamp(-1.0, 1.0));
        let ring = unsafe { &mut *s.ring.get() };
        let mut written = tail;
        for frame in samples.as_chunks::<2>().0 {
            let current = (frame[0] as f64, frame[1] as f64);
            while self.phase < 1.0 {
                if written.wrapping_sub(s.head.load(Ordering::Acquire)) >= RING {
                    self.dropped += 1;
                } else {
                    let left = self.previous.0 + (current.0 - self.previous.0) * self.phase;
                    let right = self.previous.1 + (current.1 - self.previous.1) * self.phase;
                    ring[written % RING] = (left as i16 as u16 as u32) | ((right as i16 as u16 as u32) << 16);
                    written = written.wrapping_add(1);
                }
                self.phase += step;
            }
            self.phase -= 1.0;
            self.previous = current;
        }
        s.tail.store(written, Ordering::Release);
    }

    pub fn fill(&self) -> usize {
        self.shared.tail.load(Ordering::Relaxed).wrapping_sub(self.shared.head.load(Ordering::Relaxed))
    }

    // Percent of twice the target fill, so the target is 50 %, as the frameskip thresholds of the cores expect.
    pub fn occupancy(&self) -> (u32, bool) {
        let fill = self.fill();
        (((fill * 100) / (2 * TARGET_FILL)).min(100) as u32, fill < TARGET_FILL / 2)
    }

    pub fn take_dropped(&mut self) -> usize {
        std::mem::take(&mut self.dropped)
    }
}

fn write_loop(s: &Shared, output: &AudioPlayback) {
    let ring = unsafe { &*s.ring.get() };
    let mut chunk = [0u32; CHUNK];
    while s.running.load(Ordering::Relaxed) {
        let head = s.head.load(Ordering::Relaxed);
        let available = s.tail.load(Ordering::Acquire).wrapping_sub(head).min(CHUNK);
        for (i, sample) in chunk.iter_mut().enumerate() {
            *sample = if i < available && !s.silent { ring[head.wrapping_add(i) % RING] } else { 0 };
        }
        s.head.store(head.wrapping_add(available), Ordering::Release);
        let bytes = unsafe { std::slice::from_raw_parts(chunk.as_ptr().cast::<u8>(), CHUNK * 4) };
        if output.write(bytes).is_err() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.running.store(false, Ordering::Relaxed);
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}
