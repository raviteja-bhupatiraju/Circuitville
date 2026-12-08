//! Desktop-shell preferences (`ui.json` in the Circuitville data folder): recent files, mouse-wheel behaviour, fonts and the
//! native look. Kept apart from `settings.json`, which holds the learner-facing comfort and accessibility options.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

pub const MAX_RECENT: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    /// most recently opened or saved circuit files, newest first
    pub recent: Vec<PathBuf>,
    /// true: the mouse wheel zooms the canvas (like most schematic editors). false: it scrolls, Ctrl+wheel zooms.
    pub wheel_zooms: bool,
    /// use the operating system's interface and code fonts where available (Segoe UI and Cascadia Mono on Windows)
    pub system_font: bool,
    /// small corner radii and compact controls, closer to native Windows 11 controls than the playful pill look
    pub native_look: bool,
    /// ask before closing the window or replacing a circuit that has unsaved changes
    pub confirm_unsaved: bool,
    /// show the status bar along the bottom of the window
    pub status_bar: bool,
    /// show the menu bar (File, Edit, View, Simulation, Help)
    pub menu_bar: bool,
    /// the folder last used in an Open or Save dialog
    pub last_dir: Option<PathBuf>,
    /// keep the assistant's API key between runs (Windows only: encrypted with DPAPI, see `secrets`)
    pub remember_key: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            recent: vec![],
            wheel_zooms: true,
            system_font: cfg!(windows),
            native_look: cfg!(windows),
            confirm_unsaved: true,
            status_bar: true,
            menu_bar: true,
            last_dir: None,
            remember_key: false,
        }
    }
}

static CURRENT: RwLock<Option<Prefs>> = RwLock::new(None);

fn path() -> PathBuf {
    crate::profile::default_root().join("ui.json")
}

pub fn load() -> Prefs {
    let mut p: Prefs = crate::storage::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    p.recent.retain(|r| !r.as_os_str().is_empty());
    p.recent.truncate(MAX_RECENT);
    if std::env::var("CIRCUITVILLE_SHOT").is_ok() {
        // the screenshot harness renders the same on every machine
        p.system_font = false;
        p.native_look = std::env::var("CIRCUITVILLE_NATIVE").is_ok();
    }
    set(p.clone());
    p
}

pub fn set(p: Prefs) {
    if let Ok(mut g) = CURRENT.write() {
        *g = Some(p);
    }
}

pub fn get() -> Prefs {
    CURRENT.read().ok().and_then(|g| g.clone()).unwrap_or_default()
}

pub fn save(p: &Prefs) {
    set(p.clone());
    let _ = write_atomic(&path(), serde_json::to_string_pretty(p).unwrap_or_default().as_bytes());
}

/// Put `file` at the top of the recent list.
pub fn push_recent(p: &mut Prefs, file: &Path) {
    let file = crate::storage::canonicalize(file).map(strip_verbatim).unwrap_or_else(|_| file.to_path_buf());
    p.recent.retain(|r| r != &file);
    p.recent.insert(0, file.clone());
    p.recent.truncate(MAX_RECENT);
    if let Some(d) = file.parent() {
        p.last_dir = Some(d.to_path_buf());
    }
}

/// `canonicalize` on Windows returns `\\?\C:\...` paths, which look alarming in menus and title bars.
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

/// Write a file so that a crash or power cut half-way leaves the old version intact: write a sibling temporary
/// file, flush it, then rename it over the target (an atomic replace on NTFS and on POSIX file systems).
#[cfg(not(target_arch = "wasm32"))]
pub fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(d) = target.parent() {
        crate::storage::create_dir_all(d)?;
    }
    let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let tmp = target.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    {
        let mut f = crate::storage::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    match crate::storage::rename(&tmp, target) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = crate::storage::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::storage::write(target, bytes)
}
