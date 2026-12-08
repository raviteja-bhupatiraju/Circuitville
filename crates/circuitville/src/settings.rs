//! User settings (`~/.circuitville/settings.json`): accessibility and comfort options shared by the whole app.

use serde::{Deserialize, Serialize};
use std::sync::RwLock;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// 0.8 .. 1.6, multiplies every size in the UI
    pub text_scale: f32,
    /// no confetti, no flowing dots, no pulsing: everything still shows, it just stays calm
    pub reduce_motion: bool,
    /// brighter text and stronger outlines
    pub high_contrast: bool,
    /// swap red/green cues for blue/orange ones
    pub colour_blind_safe: bool,
    pub sound: bool,
    /// name of the colour theme (see `ui::theme::THEMES`)
    pub theme: String,
    /// show parts (and projects) whose behaviour is not simulated yet; hidden by default so nothing looks broken
    pub show_unsimulated: bool,
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { text_scale: 1.0, reduce_motion: false, high_contrast: false, colour_blind_safe: false, sound: true, volume: 0.6, show_unsimulated: false, theme: "Midnight".into() }
    }
}

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);
// hot-path copies: colours are looked up dozens of times per frame, without a lock or a clone
static COLOUR_BLIND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static REDUCE_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn path() -> std::path::PathBuf {
    crate::profile::default_root().join("settings.json")
}

impl Settings {
    /// Pull hand-edited or damaged values back into range (a text scale of 0 or NaN would make the UI unusable).
    pub fn sanitized(mut self) -> Settings {
        let d = Settings::default();
        self.text_scale = if self.text_scale.is_finite() { self.text_scale.clamp(0.8, 1.6) } else { d.text_scale };
        self.volume = if self.volume.is_finite() { self.volume.clamp(0.0, 1.0) } else { d.volume };
        if self.theme.trim().is_empty() {
            self.theme = d.theme;
        }
        self
    }
}

pub fn load() -> Settings {
    let mut s: Settings = crate::storage::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).unwrap_or_default().sanitized();
    if let Ok(th) = std::env::var("CIRCUITVILLE_THEME") {
        s.theme = th; // developer harness
    }
    set(s.clone());
    s
}

pub fn set(s: Settings) {
    COLOUR_BLIND.store(s.colour_blind_safe, std::sync::atomic::Ordering::Relaxed);
    REDUCE_MOTION.store(s.reduce_motion, std::sync::atomic::Ordering::Relaxed);
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

pub fn save(s: &Settings) {
    set(s.clone());
    if let Ok(j) = serde_json::to_string_pretty(s) {
        let _ = crate::profile::write_atomic(&path(), j);
    }
}

pub fn get() -> Settings {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn reduce_motion() -> bool {
    REDUCE_MOTION.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn colour_blind_safe() -> bool {
    COLOUR_BLIND.load(std::sync::atomic::Ordering::Relaxed)
}
