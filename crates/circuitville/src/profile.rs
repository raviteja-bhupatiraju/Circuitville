//! Player profiles: progress is saved per user in `<data folder>/profiles/<id>.json` (see `default_root`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LevelResult {
    pub stars: u32,
    pub best_time_s: f64,
    pub best_parts: u32,
    pub hints_used: u32,
    pub attempts: u32,
    pub completed_at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub color: [u8; 3],
    pub created: u64,
    #[serde(default)]
    pub quest: BTreeMap<String, LevelResult>,
    #[serde(default)]
    pub projects_done: BTreeSet<String>,
    #[serde(default)]
    pub codex: BTreeSet<String>,
    #[serde(default)]
    pub tutorials_seen: BTreeSet<String>,
    #[serde(default)]
    pub quiz_done: BTreeSet<String>,
    /// consecutive days with real learning (see `progress`)
    #[serde(default)]
    pub streak: u32,
    #[serde(default)]
    pub best_streak: u32,
    #[serde(default)]
    pub last_active_day: i64,
    /// forgiving "freeze" days that cover a missed day
    #[serde(default)]
    pub freezes: u32,
    /// spaced-repetition state per level quiz
    #[serde(default)]
    pub reviews: BTreeMap<String, crate::progress::Review>,
    /// trophy id -> day it was earned
    #[serde(default)]
    pub trophies: BTreeMap<String, i64>,
    /// day number of the last completed daily review
    #[serde(default)]
    pub review_day: i64,
}

impl Profile {
    pub fn total_stars(&self) -> u32 {
        self.quest.values().map(|r| r.stars).sum()
    }
    pub fn completed(&self, level: &str) -> bool {
        self.quest.get(level).map(|r| r.stars > 0).unwrap_or(false)
    }
    /// Concepts practised: tag -> number of completed levels that teach it.
    pub fn skills(&self) -> Vec<(String, usize)> {
        let camp = crate::quest::campaign();
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for l in camp.levels.iter().flatten() {
            if self.completed(&l.id) {
                for t in &l.teaches {
                    *m.entry(t.clone()).or_default() += 1;
                }
            }
        }
        let mut v: Vec<(String, usize)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }
    pub fn initial(&self) -> String {
        self.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())
    }
    /// Record a finished attempt; keeps the best result.
    pub fn record(&mut self, level: &str, stars: u32, time_s: f64, parts: u32, hints: u32) {
        let r = self.quest.entry(level.to_string()).or_default();
        if stars >= r.stars {
            if stars > r.stars || r.best_time_s == 0.0 || time_s < r.best_time_s {
                r.best_time_s = time_s;
            }
            if r.best_parts == 0 || parts < r.best_parts {
                r.best_parts = parts;
            }
        }
        r.stars = r.stars.max(stars);
        r.hints_used = if r.completed_at == 0 { hints } else { r.hints_used.min(hints) };
        r.completed_at = now_secs();
    }
}

pub fn now_secs() -> u64 {
    crate::platform::time::SystemTime::now().duration_since(crate::platform::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    active: String,
    order: Vec<String>,
}

pub struct Profiles {
    root: PathBuf,
    pub list: Vec<Profile>,
    pub active: usize,
}

pub const COLORS: [[u8; 3]; 8] = [[0x34, 0xd3, 0x99], [0x5e, 0xa1, 0xff], [0xff, 0xb8, 0x4d], [0xe8, 0x46, 0x6f], [0xb0, 0x7c, 0xff], [0x2d, 0xd4, 0xf0], [0xff, 0x8a, 0x5c], [0xa3, 0xe6, 0x35]];

/// The user's home folder (`HOME` on Linux/macOS; on Windows `USERPROFILE` first, because shells such as Git Bash / MSYS
/// set their own `HOME`, which would split the data between two folders depending on how the app was started).
pub fn home_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var("USERPROFILE")
            .or_else(|| match (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH")) {
                (Some(d), Some(p)) if !d.is_empty() && !p.is_empty() => {
                    let mut s = d;
                    s.push(p);
                    Some(PathBuf::from(s))
                }
                _ => None,
            })
            .or_else(|| var("HOME"))
    } else {
        var("HOME")
    }
}

/// `<base>/<name>`, unless only the folder from before the app was renamed (`<base>/<legacy>`) exists: then that one,
/// so players keep their progress, circuits and settings. Nothing is moved or copied.
#[cfg(not(target_arch = "wasm32"))]
fn data_folder(base: &std::path::Path, name: &str, legacy: &str) -> PathBuf {
    let (new, old) = (base.join(name), base.join(legacy));
    if !new.exists() && old.is_dir() { old } else { new }
}

/// The folder all Circuitville data lives in: `CIRCUITVILLE_HOME` (or the older `PISIM_HOME`) if set, else
/// `<home>/.circuitville`; on Windows without a usable home folder, `%APPDATA%\Circuitville`. An existing `.pisim` /
/// `PiSim` folder stays in use while there is no new one. Prefer this over joining onto `home_dir()`.
#[cfg(not(target_arch = "wasm32"))]
pub fn default_root() -> PathBuf {
    if let Some(p) = ["CIRCUITVILLE_HOME", "PISIM_HOME"].iter().find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty())) {
        return PathBuf::from(p);
    }
    if let Some(h) = home_dir() {
        return data_folder(&h, ".circuitville", ".pisim");
    }
    if let Some(a) = std::env::var_os("APPDATA").or_else(|| std::env::var_os("LOCALAPPDATA")).filter(|v| !v.is_empty()) {
        return data_folder(&PathBuf::from(a), "Circuitville", "PiSim");
    }
    std::env::temp_dir().join("circuitville")
}

/// Same as `default_root()`; the name says what it is for.
pub fn data_dir() -> PathBuf {
    default_root()
}

/// Write a file so that a crash, power cut or full disk mid-write never leaves a half-written (unreadable) file behind:
/// the bytes go to a temporary file in the same folder, are flushed, and then replace the target in one rename
/// (`rename` replaces an existing file on Windows too). Creates the parent folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_atomic(path: &std::path::Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        crate::storage::create_dir_all(d)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let res = (|| {
        let mut f = crate::storage::File::create(&tmp)?;
        f.write_all(contents.as_ref())?;
        f.sync_all()?;
        drop(f);
        crate::storage::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = crate::storage::remove_file(&tmp);
    }
    res
}

/// Windows refuses these file names (with any extension), so a player called "Con" or "Aux" could never be saved.
fn reserved_on_windows(id: &str) -> bool {
    let base = id.split('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(base.as_str(), "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || ((base.starts_with("com") || base.starts_with("lpt")) && base.len() == 4 && base.as_bytes()[3].is_ascii_digit())
}

/// A profile id that can be used as a file name inside the profiles folder (also checked for ids read back from disk, so a
/// damaged index can never point outside that folder).
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 200 && !id.starts_with('.') && !id.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
}

impl Profiles {
    pub fn load(root: PathBuf) -> Profiles {
        let idx: Index = crate::storage::read_to_string(root.join("profiles.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let read = |path: &std::path::Path| -> Option<Profile> { crate::storage::read_to_string(path).ok().and_then(|s| serde_json::from_str::<Profile>(&s).ok()).filter(|p| safe_id(&p.id)) };
        let mut list: Vec<Profile> = idx.order.iter().filter(|id| safe_id(id)).filter_map(|id| read(&root.join("profiles").join(format!("{id}.json")))).collect();
        // Profiles on disk that the index does not list (the index was lost or damaged): bring them back, never drop progress.
        let mut extra: Vec<Profile> = crate::storage::read_dir(root.join("profiles"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
            .filter_map(|p| read(&p))
            .filter(|p| !list.iter().any(|q| q.id == p.id))
            .collect();
        extra.sort_by(|a, b| a.created.cmp(&b.created).then(a.id.cmp(&b.id)));
        list.extend(extra);
        // migrate the old single-user project progress
        if list.is_empty() {
            if let Some(old) = crate::storage::read_to_string(root.join("progress.json")).ok().and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok()) {
                let mut p = Profile { id: "player-1".into(), name: "Player 1".into(), color: COLORS[0], created: now_secs(), ..Default::default() };
                p.projects_done = old.into_iter().collect();
                list.push(p);
            }
        }
        let active = list.iter().position(|p| p.id == idx.active).unwrap_or(0);
        let me = Profiles { root, list, active };
        if !me.list.is_empty() {
            me.save_all();
        }
        me
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn active(&self) -> Option<&Profile> {
        self.list.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Profile> {
        self.list.get_mut(self.active)
    }

    pub fn save_all(&self) {
        let _ = crate::storage::create_dir_all(self.root.join("profiles"));
        let idx = Index { active: self.active().map(|p| p.id.clone()).unwrap_or_default(), order: self.list.iter().map(|p| p.id.clone()).collect() };
        if let Ok(j) = serde_json::to_string_pretty(&idx) {
            let _ = write_atomic(&self.root.join("profiles.json"), j);
        }
        for p in &self.list {
            self.save_profile(p);
        }
    }

    pub fn save_profile(&self, p: &Profile) {
        if !safe_id(&p.id) {
            return;
        }
        if let Ok(j) = serde_json::to_string_pretty(p) {
            let _ = write_atomic(&self.root.join("profiles").join(format!("{}.json", p.id)), j);
        }
    }

    pub fn save_active(&self) {
        if let Some(p) = self.active() {
            self.save_profile(p);
        }
    }

    pub fn create(&mut self, name: &str, color: [u8; 3]) -> usize {
        let base: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(40).collect();
        let base = if base.trim_matches('-').is_empty() { "player".to_string() } else { base };
        // "Con", "Aux", "Nul"... are not valid file names on Windows
        let base = if reserved_on_windows(&base) { format!("player-{base}") } else { base };
        let mut id = base.clone();
        let mut n = 2;
        while self.list.iter().any(|p| p.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.list.push(Profile { id, name: name.trim().to_string(), color, created: now_secs(), ..Default::default() });
        self.active = self.list.len() - 1;
        self.save_all();
        self.active
    }

    pub fn select(&mut self, i: usize) {
        if i < self.list.len() {
            self.active = i;
            self.save_all();
        }
    }

    pub fn delete(&mut self, i: usize) {
        if i < self.list.len() {
            let p = self.list.remove(i);
            let _ = crate::storage::remove_file(self.root.join("profiles").join(format!("{}.json", p.id)));
            self.active = self.active.min(self.list.len().saturating_sub(1));
            self.save_all();
        }
    }

    pub fn rename(&mut self, i: usize, name: &str) {
        if let Some(p) = self.list.get_mut(i) {
            p.name = name.trim().to_string();
            self.save_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("circuitville-prof-{name}-{}", std::process::id()));
        let _ = crate::storage::remove_dir_all(&d);
        d
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp() {
        let d = tmp("atomic");
        let f = d.join("a").join("x.json");
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(crate::storage::read_to_string(&f).unwrap(), "two");
        assert_eq!(crate::storage::read_dir(f.parent().unwrap()).unwrap().count(), 1);
        let _ = crate::storage::remove_dir_all(&d);
    }

    #[test]
    fn reserved_windows_names_get_a_safe_id() {
        let d = tmp("names");
        let mut p = Profiles::load(d.clone());
        for n in ["Con", "aux", "COM1", "nul"] {
            let i = p.create(n, COLORS[0]);
            assert!(!reserved_on_windows(&p.list[i].id), "{}", p.list[i].id);
        }
        assert!(!reserved_on_windows("console") && !reserved_on_windows("com10"));
        let _ = crate::storage::remove_dir_all(&d);
    }

    /// A lost or damaged index must not lose the players' progress.
    #[test]
    fn damaged_index_recovers_profiles() {
        let d = tmp("index");
        {
            let mut p = Profiles::load(d.clone());
            p.create("Ada", COLORS[0]);
            p.create("Bo", COLORS[1]);
            p.active_mut().unwrap().record("01-01", 3, 10.0, 2, 0);
            p.save_active();
        }
        crate::storage::write(d.join("profiles.json"), "{ not json").unwrap();
        let p = Profiles::load(d.clone());
        assert_eq!(p.list.len(), 2);
        assert!(p.list.iter().any(|x| x.completed("01-01")));
        // an index pointing outside the folder is ignored
        crate::storage::write(d.join("profiles.json"), r#"{"active":"../evil","order":["../evil","ada"]}"#).unwrap();
        let p = Profiles::load(d.clone());
        assert_eq!(p.list.len(), 2);
        let _ = crate::storage::remove_dir_all(&d);
    }

    #[test]
    fn data_folder_keeps_the_pre_rename_folder_until_a_new_one_exists() {
        let base = std::env::temp_dir().join(format!("circuitville-rename-{}", std::process::id()));
        let pick = || data_folder(&base, ".circuitville", ".pisim");
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(pick(), base.join(".circuitville"));
        std::fs::create_dir_all(base.join(".pisim")).unwrap();
        assert_eq!(pick(), base.join(".pisim"));
        std::fs::create_dir_all(base.join(".circuitville")).unwrap();
        assert_eq!(pick(), base.join(".circuitville"));
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn write_atomic(path: &std::path::Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    crate::storage::write(path, contents)
}

#[cfg(target_arch = "wasm32")]
pub fn default_root() -> PathBuf { PathBuf::from("/pisim") }
