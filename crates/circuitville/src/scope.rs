//! Scope: a short history of voltages and currents over simulated time, for the Scope tab.

use std::collections::{BTreeMap, VecDeque};

pub const WINDOW_S: f64 = 20.0;
const MAX_POINTS: usize = 6000;

#[derive(Default, Clone)]
pub struct Chan {
    pub unit: &'static str,
    pub digital: bool,
    pub pts: VecDeque<(f32, f32)>,
}

#[derive(Default, Clone)]
pub struct Scope {
    pub chans: BTreeMap<String, Chan>,
    last: f64,
}

impl Scope {
    pub fn clear(&mut self) {
        self.chans.clear();
        self.last = 0.0;
    }

    pub fn push(&mut self, name: &str, unit: &'static str, digital: bool, t: f64, v: f64) {
        let ch = self.chans.entry(name.to_string()).or_default();
        ch.unit = unit;
        ch.digital = digital;
        ch.pts.push_back((t as f32, v as f32));
        while ch.pts.len() > MAX_POINTS || ch.pts.front().map_or(false, |p| (t as f32 - p.0) as f64 > WINDOW_S) {
            ch.pts.pop_front();
        }
    }

    /// True when enough simulated time passed since the last sample (about 100 samples per second).
    pub fn due(&mut self, now: f64) -> bool {
        if now < self.last {
            self.clear(); // the clock restarted
        }
        if now - self.last >= 0.01 || self.last == 0.0 {
            self.last = now;
            true
        } else {
            false
        }
    }
}
