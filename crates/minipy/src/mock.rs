//! A scriptable in-memory `Hardware` for tests (also usable by the app's own tests).
//!
//! Simulated time jumps instantly: `advance(max_dt)` moves the clock forward by `min(max_dt, 0.01)`
//! (and never past the next scripted input change or the `stop_at` limit).
use crate::hardware::{Hardware, Pull};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct PwmCall {
    pub t: f64,
    pub pin: u8,
    pub duty: f64,
    pub freq: f64,
    pub hw: bool,
}

/// Behaviour of a scripted I2C device.
pub type I2cHandler = Box<dyn FnMut(&[u8], usize) -> Option<Vec<u8>> + Send>;

#[derive(Default)]
pub struct MockHardware {
    pub now: f64,
    /// `(time, pin, level)` for every `write`
    pub writes: Vec<(f64, u8, bool)>,
    pub pwms: Vec<PwmCall>,
    /// `(pin, output, pull, initial)` for every `setup`
    pub setups: Vec<(u8, bool, Pull, Option<bool>)>,
    pub closed: Vec<u8>,
    pub stdout: String,
    pub stderr: String,
    pub lines: Vec<u32>,
    /// scripted input changes `(at_time, pin, level)`
    pub script: Vec<(f64, u8, bool)>,
    pub stop_at: Option<f64>,
    pub stop_flag: bool,
    pub distances: HashMap<(u8, u8), f64>,
    levels: HashMap<u8, bool>,
    outputs: HashMap<u8, bool>,
    pulls: HashMap<u8, Pull>,
    pwm_duty: HashMap<u8, f64>,
    pub advance_calls: u64,
    /// I2C devices by address: called with `(write, read_len)`, returns `None` for a NACK.
    pub i2c_devices: HashMap<u8, I2cHandler>,
    /// every I2C transaction `(addr, written bytes, read length)`
    pub i2c_log: Vec<(u8, Vec<u8>, usize)>,
    /// 1-Wire sensors `(id, celsius)`
    pub w1_sensors: Vec<(String, f64)>,
}

impl MockHardware {
    pub fn new() -> MockHardware {
        MockHardware::default()
    }

    pub fn with_stop_at(t: f64) -> MockHardware {
        MockHardware {
            stop_at: Some(t),
            ..Default::default()
        }
    }

    /// Schedule an external level change on an input pin (e.g. a button press) at simulated time `at`.
    pub fn set_input(&mut self, pin: u8, level: bool, at: f64) {
        self.script.push((at, pin, level));
        self.script.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    }

    /// Add a register-style I2C device: a write of `[reg, v...]` stores bytes, a read returns bytes from the
    /// last register written (auto-incrementing).
    pub fn add_i2c_regs(&mut self, addr: u8, regs: &[(u8, u8)]) {
        let mut mem = [0u8; 256];
        for (r, v) in regs {
            mem[*r as usize] = *v;
        }
        let mut ptr = 0u8;
        self.i2c_devices.insert(
            addr,
            Box::new(move |w, n| {
                if let Some((first, rest)) = w.split_first() {
                    ptr = *first;
                    for b in rest {
                        mem[ptr as usize] = *b;
                        ptr = ptr.wrapping_add(1);
                    }
                }
                let mut out = Vec::new();
                for _ in 0..n {
                    out.push(mem[ptr as usize]);
                    ptr = ptr.wrapping_add(1);
                }
                Some(out)
            }),
        );
    }

    pub fn stop_at(&mut self, t: f64) {
        self.stop_at = Some(t);
    }

    /// Writes to one pin as `(time, level)`.
    pub fn writes_for(&self, pin: u8) -> Vec<(f64, bool)> {
        self.writes
            .iter()
            .filter(|w| w.1 == pin)
            .map(|w| (w.0, w.2))
            .collect()
    }

    pub fn pwms_for(&self, pin: u8) -> Vec<PwmCall> {
        self.pwms.iter().filter(|w| w.pin == pin).cloned().collect()
    }

    fn apply_script(&mut self) {
        let now = self.now;
        while let Some(first) = self.script.first() {
            if first.0 <= now + 1e-9 {
                let (_, pin, level) = self.script.remove(0);
                self.levels.insert(pin, level);
            } else {
                break;
            }
        }
    }
}

impl Hardware for MockHardware {
    fn setup(
        &mut self,
        bcm: u8,
        output: bool,
        pull: Pull,
        initial: Option<bool>,
    ) -> Result<(), String> {
        if bcm > 27 {
            return Err(format!("invalid pin {}", bcm));
        }
        self.setups.push((bcm, output, pull, initial));
        self.pulls.insert(bcm, pull);
        if output {
            self.outputs.insert(bcm, initial.unwrap_or(false));
            self.pwm_duty.remove(&bcm);
        } else {
            self.outputs.remove(&bcm);
        }
        Ok(())
    }

    fn write(&mut self, bcm: u8, high: bool) {
        self.writes.push((self.now, bcm, high));
        self.outputs.insert(bcm, high);
        self.pwm_duty.remove(&bcm);
    }

    fn pwm(&mut self, bcm: u8, duty: f64, freq: f64, hw: bool) {
        self.pwms.push(PwmCall {
            t: self.now,
            pin: bcm,
            duty,
            freq,
            hw,
        });
        self.pwm_duty.insert(bcm, duty);
    }

    fn read(&mut self, bcm: u8) -> bool {
        self.apply_script();
        if let Some(d) = self.pwm_duty.get(&bcm) {
            return *d >= 0.5;
        }
        if let Some(o) = self.outputs.get(&bcm) {
            return *o;
        }
        if let Some(l) = self.levels.get(&bcm) {
            return *l;
        }
        matches!(self.pulls.get(&bcm), Some(Pull::Up))
    }

    fn close(&mut self, bcm: u8) {
        self.closed.push(bcm);
        self.outputs.remove(&bcm);
        self.pwm_duty.remove(&bcm);
    }

    fn now(&self) -> f64 {
        self.now
    }

    fn advance(&mut self, max_dt: f64) -> bool {
        self.advance_calls += 1;
        if self.stopped() {
            return false;
        }
        let mut dt = max_dt.clamp(0.0, 0.01);
        if let Some(next) = self.script.first() {
            let d = next.0 - self.now;
            if d > 1e-12 {
                dt = dt.min(d);
            }
        }
        if let Some(stop) = self.stop_at {
            dt = dt.min((stop - self.now).max(0.0));
        }
        self.now += dt;
        self.apply_script();
        !self.stopped()
    }

    fn stopped(&self) -> bool {
        self.stop_flag || self.stop_at.map(|t| self.now >= t - 1e-12).unwrap_or(false)
    }

    fn console(&mut self, text: &str, is_error: bool) {
        if is_error {
            self.stderr.push_str(text);
        } else {
            self.stdout.push_str(text);
        }
    }

    fn distance(&mut self, trig: u8, echo: u8) -> Option<f64> {
        self.distances.get(&(trig, echo)).copied()
    }

    fn i2c(&mut self, addr: u8, write: &[u8], read: usize) -> Result<Vec<u8>, ()> {
        self.i2c_log.push((addr, write.to_vec(), read));
        match self.i2c_devices.get_mut(&addr) {
            Some(h) => h(write, read).ok_or(()),
            None => Err(()),
        }
    }

    fn w1_list(&mut self) -> Vec<String> {
        self.w1_sensors.iter().map(|s| s.0.clone()).collect()
    }

    fn w1_temp(&mut self, id: &str) -> Option<f64> {
        self.w1_sensors.iter().find(|s| s.0 == id).map(|s| s.1)
    }

    fn trace_line(&mut self, line: u32) {
        if self.lines.len() < 100_000 {
            self.lines.push(line);
        }
    }
}
