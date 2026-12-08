//! Sound: pure-Rust synthesis (buzzer tone, chimes, clicks) played through the system sound library.
//!
//! On Linux the player loads `libasound.so.2` at run time, so no development packages are needed and a
//! missing sound card just means silence. Everything is tolerant: if no device opens, every call is a no-op.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Chime,    // level complete
    Fanfare,  // boss / 3 stars
    Star,     // each star pops
    Click,    // relay, buttons
    Good,     // correct quiz answer
    Nudge,    // wrong answer / gentle "not yet"
}

/// Samples (mono, -1..1) for a one-shot effect.
pub fn render(s: Sfx) -> Vec<f32> {
    let notes: &[(f32, f32, f32)] = match s {
        // (frequency, start s, length s)
        Sfx::Chime => &[(523.25, 0.0, 0.35), (659.25, 0.09, 0.35), (783.99, 0.18, 0.5)],
        Sfx::Fanfare => &[(523.25, 0.0, 0.25), (659.25, 0.12, 0.25), (783.99, 0.24, 0.25), (1046.5, 0.36, 0.7), (1318.5, 0.5, 0.7)],
        Sfx::Star => &[(880.0, 0.0, 0.18), (1318.5, 0.05, 0.25)],
        Sfx::Click => &[(1800.0, 0.0, 0.015)],
        Sfx::Good => &[(659.25, 0.0, 0.12), (880.0, 0.08, 0.2)],
        Sfx::Nudge => &[(330.0, 0.0, 0.18), (294.0, 0.12, 0.25)],
    };
    let total = notes.iter().map(|n| n.1 + n.2).fold(0.0, f32::max);
    let mut out = vec![0.0f32; (total * RATE as f32) as usize + 1];
    for &(f, start, len) in notes {
        let a = (start * RATE as f32) as usize;
        let n = (len * RATE as f32) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let env = (1.0 - i as f32 / n as f32).powf(1.6) * (i as f32 / 120.0).min(1.0);
            let ph = std::f32::consts::TAU * f * t;
            let v = ph.sin() * 0.7 + (ph * 2.0).sin() * 0.2 + (ph * 3.0).sin() * 0.08;
            if let Some(o) = out.get_mut(a + i) {
                *o += v * env * 0.35;
            }
        }
    }
    out
}

enum Msg {
    Play(Sfx, f32),
    Buzzer(f32, f32), // freq (0 = off), volume
}

struct Engine {
    tx: Sender<Msg>,
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::Builder::new().name("circuitville-audio".into()).spawn(move || run(rx)).ok();
        Mutex::new(Engine { tx })
    })
}

fn send(m: Msg) {
    if let Ok(e) = engine().lock() {
        let _ = e.tx.send(m);
    }
}

fn enabled() -> Option<f32> {
    let s = crate::settings::get();
    (s.sound && s.volume > 0.0).then_some(s.volume)
}

/// Play a one-shot effect (respects the Sound setting).
pub fn play(s: Sfx) {
    if let Some(v) = enabled() {
        send(Msg::Play(s, v));
    }
}

/// Keep a buzzer tone going at `freq` Hz (call every frame; `None` silences it). A fixed beep uses ~2.7 kHz.
pub fn buzzer(freq: Option<f32>) {
    // avoid spinning up the audio thread just to say "silence"
    if freq.is_none() && ENGINE.get().is_none() {
        return;
    }
    let v = enabled().unwrap_or(0.0);
    send(Msg::Buzzer(if v > 0.0 { freq.unwrap_or(0.0) } else { 0.0 }, v));
}

#[cfg(target_os = "linux")]
mod backend {
    use super::RATE;
    use libloading::{Library, Symbol};
    use std::ffi::{c_char, c_int, c_long, c_uint, c_void, CString};

    pub struct Pcm {
        _lib: Library,
        handle: *mut c_void,
        writei: unsafe extern "C" fn(*mut c_void, *const c_void, c_long) -> c_long,
        recover: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
        close: unsafe extern "C" fn(*mut c_void) -> c_int,
    }

    impl Pcm {
        pub fn open() -> Option<Pcm> {
            unsafe {
                let lib = Library::new("libasound.so.2").ok()?;
                let open: Symbol<unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int> = lib.get(b"snd_pcm_open\0").ok()?;
                let set_params: Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int> = lib.get(b"snd_pcm_set_params\0").ok()?;
                let writei = *lib.get::<unsafe extern "C" fn(*mut c_void, *const c_void, c_long) -> c_long>(b"snd_pcm_writei\0").ok()?;
                let recover = *lib.get::<unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int>(b"snd_pcm_recover\0").ok()?;
                let close = *lib.get::<unsafe extern "C" fn(*mut c_void) -> c_int>(b"snd_pcm_close\0").ok()?;
                let mut h: *mut c_void = std::ptr::null_mut();
                let name = CString::new("default").ok()?;
                if open(&mut h, name.as_ptr(), 0 /*PLAYBACK*/, 0) < 0 || h.is_null() {
                    return None;
                }
                // S16_LE = 2, RW_INTERLEAVED = 3, 1 channel, soft resample, 80 ms latency
                if set_params(h, 2, 3, 1, RATE, 1, 80_000) < 0 {
                    close(h);
                    return None;
                }
                Some(Pcm { _lib: lib, handle: h, writei, recover, close })
            }
        }
        /// Blocks until the samples are queued. False when the device is gone (unplugged, suspended for good...).
        pub fn write(&mut self, samples: &[i16]) -> bool {
            unsafe {
                let mut off = 0usize;
                let mut stuck = 0;
                while off < samples.len() {
                    let r = (self.writei)(self.handle, samples[off..].as_ptr() as *const c_void, (samples.len() - off) as c_long);
                    if r < 0 {
                        if (self.recover)(self.handle, r as c_int, 1) < 0 {
                            return false;
                        }
                        stuck += 1;
                    } else if r == 0 {
                        stuck += 1;
                    } else {
                        off += r as usize;
                        stuck = 0;
                    }
                    if stuck > 50 {
                        return false; // the device accepts nothing: do not spin
                    }
                }
                true
            }
        }
    }
    impl Drop for Pcm {
        fn drop(&mut self) {
            unsafe {
                (self.close)(self.handle);
            }
        }
    }
}

/// Windows / macOS: cpal (WASAPI / CoreAudio). `write` pushes into a ring buffer the device callback drains, and blocks while
/// more than ~100 ms is queued, so the mixer loop is paced exactly like with ALSA.
#[cfg(not(target_os = "linux"))]
mod backend {
    use super::RATE;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    pub struct Pcm {
        buf: Arc<Mutex<VecDeque<f32>>>,
        _stream: cpal::Stream,
    }

    impl Pcm {
        pub fn open() -> Option<Pcm> {
            let host = cpal::default_host();
            let dev = host.default_output_device()?;
            let cfg = dev.default_output_config().ok()?;
            let rate = cfg.sample_rate() as f64;
            let channels = cfg.channels() as usize;
            let buf: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::new()));
            let step = RATE as f64 / rate;
            let err = |_e| {};
            let stream = match cfg.sample_format() {
                cpal::SampleFormat::F32 => {
                    let b = buf.clone();
                    let mut pos = 0.0f64;
                    let mut cur = 0.0f32;
                    dev.build_output_stream(
                        cfg.config(),
                        move |out: &mut [f32], _| fill(out, channels, step, &b, &mut pos, &mut cur, |x| x),
                        err,
                        None,
                    )
                    .ok()?
                }
                cpal::SampleFormat::I16 => {
                    let b = buf.clone();
                    let mut pos = 0.0f64;
                    let mut cur = 0.0f32;
                    dev.build_output_stream(
                        cfg.config(),
                        move |out: &mut [i16], _| fill(out, channels, step, &b, &mut pos, &mut cur, |x| (x.clamp(-1.0, 1.0) * 32767.0) as i16),
                        err,
                        None,
                    )
                    .ok()?
                }
                _ => return None,
            };
            stream.play().ok()?;
            Some(Pcm { buf, _stream: stream })
        }

        /// False when the device stopped taking samples (its callback no longer runs).
        pub fn write(&mut self, samples: &[i16]) -> bool {
            // pace: wait until the device has drained most of what we queued
            let mut drained = false;
            for _ in 0..200 {
                let queued = self.buf.lock().map(|b| b.len()).unwrap_or(0);
                if queued < (RATE as usize) / 10 {
                    drained = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if !drained {
                // a second without the device draining anything: it is gone; do not grow the queue forever
                return false;
            }
            if let Ok(mut b) = self.buf.lock() {
                b.extend(samples.iter().map(|s| *s as f32 / 30000.0));
            }
            true
        }
    }

    /// Resample (nearest) the queued 44.1 kHz mono samples into the device's rate and channel count.
    fn fill<T: Copy>(out: &mut [T], channels: usize, step: f64, buf: &Arc<Mutex<VecDeque<f32>>>, pos: &mut f64, cur: &mut f32, conv: impl Fn(f32) -> T) {
        let Ok(mut b) = buf.lock() else { return };
        for frame in out.chunks_mut(channels.max(1)) {
            *pos += step;
            while *pos >= 1.0 {
                *pos -= 1.0;
                *cur = b.pop_front().unwrap_or(0.0);
            }
            let v = conv(*cur);
            for s in frame.iter_mut() {
                *s = v;
            }
        }
    }
}

fn cached(s: Sfx) -> &'static [f32] {
    static CACHE: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    let all = CACHE.get_or_init(|| [Sfx::Chime, Sfx::Fanfare, Sfx::Star, Sfx::Click, Sfx::Good, Sfx::Nudge].iter().map(|s| render(*s)).collect());
    let i = match s {
        Sfx::Chime => 0,
        Sfx::Fanfare => 1,
        Sfx::Star => 2,
        Sfx::Click => 3,
        Sfx::Good => 4,
        Sfx::Nudge => 5,
    };
    &all[i]
}

fn run(rx: Receiver<Msg>) {
    // Wait for the first message; only then try to open a device.
    let first = match rx.recv() {
        Ok(m) => m,
        Err(_) => return,
    };
    let Some(mut pcm) = backend::Pcm::open() else {
        // no sound card: swallow messages forever so senders never block
        while rx.recv().is_ok() {}
        return;
    };
    let mut voices: Vec<(&'static [f32], usize, f32)> = vec![];
    let (mut bf, mut bv, mut phase) = (0.0f32, 0.0f32, 0.0f32);
    let mut last_buzz = std::time::Instant::now();
    let apply = |m: Msg, voices: &mut Vec<(&'static [f32], usize, f32)>, bf: &mut f32, bv: &mut f32, last: &mut std::time::Instant| match m {
        Msg::Play(s, v) => {
            if voices.len() >= 16 {
                voices.remove(0); // a chattering relay must not pile up voices
            }
            voices.push((cached(s), 0, v));
        }
        Msg::Buzzer(f, v) => {
            *bf = f;
            *bv = v;
            if f > 0.0 {
                *last = std::time::Instant::now();
            }
        }
    };
    apply(first, &mut voices, &mut bf, &mut bv, &mut last_buzz);
    let chunk = (RATE / 50) as usize; // 20 ms
    loop {
        let idle = voices.is_empty() && bf <= 0.0;
        if idle {
            match rx.recv() {
                Ok(m) => apply(m, &mut voices, &mut bf, &mut bv, &mut last_buzz),
                Err(_) => return,
            }
        }
        while let Ok(m) = rx.try_recv() {
            apply(m, &mut voices, &mut bf, &mut bv, &mut last_buzz);
        }
        // the UI sends the buzzer state every frame; if the window stops drawing (minimised), silence it
        if bf > 0.0 && last_buzz.elapsed() > std::time::Duration::from_millis(400) {
            bf = 0.0;
        }
        if voices.is_empty() && bf <= 0.0 {
            continue; // nothing to play: do not feed the device silence
        }
        let mut buf = vec![0i16; chunk];
        for s in buf.iter_mut() {
            let mut x = 0.0f32;
            if bf > 0.0 {
                phase = (phase + bf / RATE as f32).fract();
                x += (if phase < 0.5 { 1.0 } else { -1.0 }) * 0.12 * bv; // square wave, like a real buzzer
            }
            for v in voices.iter_mut() {
                if let Some(smp) = v.0.get(v.1) {
                    x += smp * v.2;
                    v.1 += 1;
                }
            }
            *s = (x.clamp(-1.0, 1.0) * 30000.0) as i16;
        }
        voices.retain(|v| v.1 < v.0.len());
        // blocks for ~20 ms: this paces the loop
        if !pcm.write(&buf) {
            // the device went away: go quiet for good rather than spin; keep draining messages so senders never pile up
            drop(pcm);
            while rx.recv().is_ok() {}
            return;
        }
    }
}
