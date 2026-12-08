//! The desktop shell around the workbench: the document model (which file is open, unsaved changes, the window
//! title), the menu bar, native Open / Save dialogs, recent files, dropped files, the status bar, global keyboard
//! shortcuts, the unsaved-changes prompt, and the About and Keyboard-shortcuts windows.
//!
//! Native where the platform offers it: Windows gets IFileDialog file pickers and MessageBox prompts parented to the
//! main window; Linux uses the XDG desktop portal when a session bus is available and falls back to in-app dialogs.

use super::app::{LessonTab, CircuitvilleApp};
use super::dock::{Pane, Panel};
use super::theme::*;
use crate::sim::{RunState, Sim};
use egui::{vec2, Align, Color32, Key, KeyboardShortcut, Layout, Margin, RichText, Stroke};
use std::path::{Path, PathBuf};

/// File extension of a saved circuit (JSON inside).
pub const EXT: &str = "circuitville";
/// Extensions of older saves, which still open: `.pisim` (before the app was renamed) and `.json`.
pub const OLD_EXTS: [&str; 2] = ["pisim", "json"];

/// The saved-circuit file: the circuit, its program and a name.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SavedFile {
    pub name: String,
    pub circuit: crate::model::Circuit,
    pub code: String,
    /// file-format version (absent in files written before it existed)
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub app: String,
}

pub const FORMAT_VERSION: u32 = 1;

impl SavedFile {
    pub fn of(name: &str, sim: &Sim) -> SavedFile {
        SavedFile { name: name.to_string(), circuit: sim.circuit.clone(), code: sim.code.clone(), version: FORMAT_VERSION, app: format!("Circuitville {}", env!("CARGO_PKG_VERSION")) }
    }

    pub fn read(path: &Path) -> Result<SavedFile, String> {
        let bytes = crate::storage::read(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        Self::from_bytes(&path.display().to_string(), &bytes)
    }

    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<SavedFile, String> {
        // tolerate a UTF-8 byte-order mark (Notepad adds one)
        let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).to_string();
        let f: SavedFile = serde_json::from_str(&text).map_err(|e| format!("{name} is not a Circuitville circuit file ({e})."))?;
        if f.version > FORMAT_VERSION {
            return Err(format!("{name} was saved by a newer Circuitville (format {}). Please update Circuitville to open it.", f.version));
        }
        Ok(f)
    }
}

pub fn content_hash(circuit: &crate::model::Circuit, code: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(circuit).unwrap_or_default().hash(&mut h);
    code.hash(&mut h);
    h.finish()
}

fn str_hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Which file the workbench shows and whether it has unsaved changes.
#[derive(Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    saved_hash: u64,
    cur_hash: u64,
    /// (circuit revision, code hash) the current hash was computed for: the full hash is only redone on a change
    key: (u64, u64),
    title_sent: String,
}

impl Document {
    pub fn refresh(&mut self, sim: &Sim) {
        let key = (sim.revision, str_hash(&sim.code));
        if key != self.key {
            self.key = key;
            self.cur_hash = content_hash(&sim.circuit, &sim.code);
        }
    }

    pub fn mark_saved(&mut self, sim: &Sim) {
        self.key = (u64::MAX, 0);
        self.refresh(sim);
        self.saved_hash = self.cur_hash;
    }

    pub fn current_hash(&self) -> u64 {
        self.cur_hash
    }

    pub fn dirty(&self) -> bool {
        self.cur_hash != self.saved_hash
    }

    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into())
    }
}

/// Commands from the menus, the toolbar and the keyboard. File commands run at the end of the frame, where the
/// native dialogs can be parented to the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    New,
    Open,
    OpenPath(PathBuf),
    Save,
    SaveAs,
    ImportSpice,
    ImportPython,
    ExportPython,
    ExportSpice,
    ExportKicad,
    ExportGuide,
    ExportPng,
    ExportCircuitPng,
    ExportSvg,
    Print,
    ExportScopeCsv,
    ExportConsole,
    Exit,
}

impl Cmd {
    /// Commands that replace the circuit on screen (and so could lose unsaved work).
    fn replaces_work(&self) -> bool {
        match self {
            // without a native dialog, Open and Import only show a picker; the choice made there is guarded instead
            Cmd::Open | Cmd::ImportSpice => native_dialogs(),
            Cmd::New | Cmd::OpenPath(_) | Cmd::Exit => true,
            _ => false,
        }
    }
}

/// Work waiting for the answer to "save your changes?".
#[derive(Clone)]
pub enum Deferred {
    Cmd(Cmd),
    Project(&'static crate::project::Project, bool),
    Quest(&'static crate::quest::Level),
}

#[derive(Default)]
pub struct Shell {
    pub doc: Document,
    pub queue: Vec<Cmd>,
    pub prefs: super::prefs::Prefs,
    /// in-app unsaved-changes prompt (platforms without a native message box)
    pub confirm: Option<Deferred>,
    /// the user already answered the prompt for the next deferred action
    pub bypass_guard: bool,
    pub exiting: bool,
    pub show_about: bool,
    pub show_shortcuts: bool,
    /// Ln / Col of the code editor's cursor, for the status bar
    pub code_cursor: Option<(usize, usize)>,
    pub system_dark: Option<bool>,
    /// an export waiting for the next frame's screenshot, and the part of the window to keep (None: all of it)
    pub png_target: Option<PathBuf>,
    pub png_crop: Option<egui::Rect>,
    /// work to resume once the in-app save window has saved
    pub after_save: Option<Deferred>,
    /// frames to wait before taking a picture
    pub png_wait: u8,
    /// a save requested by the in-app save window (done once the frame's sim lock is released)
    pub pending_save_to: Option<PathBuf>,
    #[cfg(target_arch = "wasm32")]
    pub overwrite_save: Option<PathBuf>,
    /// a native file dialog open on its own thread, and what to do with the path it returns
    pub dialog: Option<(std::sync::mpsc::Receiver<Option<PathBuf>>, PickKind)>,
}

/// What happens with the file the user picks in a background file dialog.
pub enum PickKind {
    Open,
    #[cfg(target_arch = "wasm32")]
    Dropped,
    ImportSpice,
    ImportPython,
    Export(Box<dyn FnOnce(&Sim, &str) -> Result<String, String>>),
    Png(bool),
}

pub mod keys {
    use egui::{Key, KeyboardShortcut, Modifiers};
    pub const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
    pub const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
    pub const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
    pub const SAVE_AS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
    pub const PROJECTS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::P);
    pub const SETTINGS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
    pub const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
    pub const STOP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::F5);
    pub const STEP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F10);
    pub const HELP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F1);
    pub const FULLSCREEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F11);
    pub const FOCUS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::B);
    pub const ZOOM_IN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals);
    pub const ZOOM_IN2: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus);
    pub const ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
    pub const ZOOM_FIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);
    pub const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
    pub const REDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
    pub const DUPLICATE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::D);
}

/// Native dialogs are available: always on Windows and macOS; on Linux when a desktop session bus (for the portal) is.
pub fn native_dialogs() -> bool {
    if cfg!(target_arch = "wasm32") { return true; }
    if cfg!(any(windows, target_os = "macos")) {
        return true;
    }
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        // rfd uses the XDG portal (needs a session bus and a portal service) and falls back to zenity
        let on_path = |name: &str| std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file())).unwrap_or(false);
        let portal = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
            && ["/usr/libexec/xdg-desktop-portal", "/usr/lib/xdg-desktop-portal", "/usr/lib/xdg-desktop-portal/xdg-desktop-portal"].iter().any(|p| Path::new(p).exists());
        portal || on_path("zenity")
    })
}

/// Open a folder or file with the operating system (Explorer on Windows).
#[cfg(not(target_arch = "wasm32"))]
pub fn reveal(path: &Path) {
    let _ = crate::storage::create_dir_all(if path.extension().is_some() { path.parent().unwrap_or(path) } else { path });
    #[cfg(windows)]
    let r = {
        // a file is shown selected in its folder; a folder is opened
        let p = super::prefs::strip_verbatim(path.to_path_buf());
        if p.is_file() {
            // explorer parses its own command line: the path must be quoted inside the /select, switch
            use std::os::windows::process::CommandExt;
            std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn()
        } else {
            std::process::Command::new("explorer").arg(&p).spawn()
        }
    };
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(path).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    let _ = r;
}

/// Open a file with the program the operating system associates with it (the browser for .html).
#[cfg(not(target_arch = "wasm32"))]
pub fn open_with_default_app(path: &Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(super::prefs::strip_verbatim(path.to_path_buf())).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(path).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    let _ = r;
}

/// The illustrated Field Guide (tutorial/web), built into the program so it works from a bare circuitville.exe.
#[cfg(not(target_arch = "wasm32"))]
static GUIDE: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/../../tutorial/web");

/// Where the Field Guide's index.html is: the copy an installer put next to the program (`guide\`), or else the
/// built-in copy, unpacked once per version into the Circuitville data folder.
#[cfg(not(target_arch = "wasm32"))]
pub fn field_guide() -> std::io::Result<PathBuf> {
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("guide"))) {
        let index = dir.join("index.html");
        if index.is_file() {
            return Ok(index);
        }
    }
    let dir = crate::profile::default_root().join("guide").join(env!("CARGO_PKG_VERSION"));
    let index = dir.join("index.html");
    if !index.is_file() {
        // unpack into a temporary folder first, so an interrupted unpack never looks finished
        let tmp = dir.with_extension("partial");
        let _ = crate::storage::remove_dir_all(&tmp);
        crate::storage::create_dir_all(&tmp)?;
        GUIDE.extract(&tmp)?;
        let _ = crate::storage::remove_dir_all(&dir);
        crate::storage::rename(&tmp, &dir)?;
    }
    Ok(index)
}

pub fn saved_dir() -> PathBuf {
    crate::profile::default_root().join("saved")
}

fn safe_file_name(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "circuit".into() } else { s }
}

impl CircuitvilleApp {
    pub fn queue(&mut self, c: Cmd) {
        self.shell.queue.push(c);
    }

    /// True when there is work the user might want to keep: a free-build circuit edited since it was opened or saved.
    pub fn has_unsaved(&self, sim: &Sim) -> bool {
        self.shell.prefs.confirm_unsaved && self.shell.doc.dirty() && sim.project.is_none() && self.quest.is_none() && (!sim.circuit.components.is_empty() || sim.code.trim() != crate::sim::STARTER_CODE.trim())
    }

    /// Ask before `what` throws away unsaved work. Returns true when it may go ahead now.
    pub fn guard(&mut self, frame: &eframe::Frame, what: Deferred) -> bool {
        let _ = frame;
        if std::mem::take(&mut self.shell.bypass_guard) {
            return true;
        }
        let unsaved = {
            let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
            self.has_unsaved(&g)
        };
        if !unsaved {
            return true;
        }
        #[cfg(windows)]
        if cfg!(windows) {
            let name = self.shell.doc.name();
            let ans = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Warning)
                .set_title("Circuitville")
                .set_description(format!("Do you want to save changes to {name}?"))
                .set_buttons(rfd::MessageButtons::YesNoCancel)
                .set_parent(frame)
                .show();
            return match ans {
                rfd::MessageDialogResult::Yes => self.save(frame, false),
                rfd::MessageDialogResult::No => true,
                _ => false,
            };
        }
        self.shell.confirm = Some(what);
        false
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn file_dialog(&self, frame: &eframe::Frame, title: &str) -> rfd::FileDialog {
        let dir = self.shell.prefs.last_dir.clone().filter(|d| d.is_dir()).unwrap_or_else(saved_dir);
        let _ = crate::storage::create_dir_all(&dir);
        rfd::FileDialog::new().set_title(title).set_directory(dir).set_parent(frame)
    }

    fn remember_dir(&mut self, p: &Path) {
        if let Some(d) = p.parent() {
            self.shell.prefs.last_dir = Some(d.to_path_buf());
            super::prefs::save(&self.shell.prefs);
        }
    }

    fn alert(&mut self, frame: &eframe::Frame, msg: &str) {
        #[cfg(windows)]
        {
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Circuitville").set_description(msg).set_buttons(rfd::MessageButtons::Ok).set_parent(frame).show();
            return;
        }
        #[cfg(not(windows))]
        { let _ = frame; self.toast(self.now, msg.to_string()); }
    }

    /// Save to the current file, or ask for one (`as_new` or no file yet). Returns true when the circuit was saved.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&mut self, frame: &eframe::Frame, as_new: bool) -> bool {
        let path = match (&self.shell.doc.path, as_new) {
            (Some(p), false) => p.clone(),
            _ => {
                if !native_dialogs() {
                    // no file dialog on this desktop: the in-app "Save to My circuits" window
                    self.open_save_window();
                    return false;
                }
                let name = {
                    let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                    self.shell.doc.path.as_ref().map(|_| self.shell.doc.name()).or_else(|| g.project.as_ref().map(|p| p.title.clone())).unwrap_or_else(|| "My circuit".into())
                };
                let Some(p) = self.file_dialog(frame, "Save circuit").set_file_name(format!("{}.{EXT}", safe_file_name(&name))).add_filter("Circuitville circuit", &[EXT]).add_filter("All files", &["*"]).save_file() else { return false };
                p
            }
        };
        self.save_to(frame, &path)
    }

    pub fn save_to(&mut self, frame: &eframe::Frame, path: &Path) -> bool {
        let path = if path.extension().is_none() { path.with_extension(EXT) } else { path.to_path_buf() };
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "circuit".into());
        let json = {
            let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
            serde_json::to_string_pretty(&SavedFile::of(&name, &g)).unwrap_or_default()
        };
        #[cfg(target_arch = "wasm32")]
        if let Err(e) = crate::web::download(&path.file_name().unwrap_or_default().to_string_lossy(), json.as_bytes()) {
            self.alert(frame, &format!("Could not download circuit: {e:?}")); return false;
        }
        match super::prefs::write_atomic(&path, json.as_bytes()) {
            Ok(()) => {
                let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                self.shell.doc.path = Some(path.clone());
                self.shell.doc.mark_saved(&g);
                drop(g);
                super::prefs::push_recent(&mut self.shell.prefs, &path);
                super::prefs::save(&self.shell.prefs);
                self.saved.clear();
                let t = self.now;
                self.toast(t, format!("Saved {}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
                true
            }
            Err(e) => {
                self.alert(frame, &format!("Could not save {}:\n{e}", path.display()));
                false
            }
        }
    }

    /// Open a saved circuit file into the workbench.
    pub fn open_path(&mut self, frame: &eframe::Frame, path: &Path) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "cir" | "sp" | "spice" | "net" | "ckt" => return self.import_spice_path(frame, path),
            "py" => return self.import_python_path(frame, path),
            _ => {}
        }
        match SavedFile::read(path) {
            Ok(f) => {
                self.stop();
                if self.quest.take().is_some() {
                    let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                    crate::quest::QuestRun::leave(&mut g);
                }
                let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                g.project = None;
                g.step_done.clear();
                g.load_circuit(f.circuit);
                g.code = f.code;
                // a file from the recovery copy is not "the file": keep it untitled so Save asks where to put it
                let is_autosave = super::app::autosave_path().as_deref() == Some(path);
                self.shell.doc.path = if is_autosave || crate::storage::is_transient(path) { None } else { Some(path.to_path_buf()) };
                self.shell.doc.mark_saved(&g);
                if is_autosave {
                    self.shell.doc.saved_hash_reset();
                }
                drop(g);
                if !is_autosave && !crate::storage::is_transient(path) {
                    super::prefs::push_recent(&mut self.shell.prefs, path);
                    super::prefs::save(&self.shell.prefs);
                }
                self.canvas.fit_next = true;
                self.canvas.selected = None;
                self.canvas.multi.clear();
                self.show_projects = false;
                self.show_quest = false;
                self.dock.focus(Panel::Inspector);
            }
            Err(e) => {
                self.shell.prefs.recent.retain(|r| r != path || crate::storage::exists(r));
                super::prefs::save(&self.shell.prefs);
                self.alert(frame, &e);
            }
        }
    }

    fn import_spice_path(&mut self, frame: &eframe::Frame, path: &Path) {
        match crate::storage::read(path).map_err(|e| e.to_string()).map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n")).and_then(|t| crate::netlist_io::import_spice(&t)) {
            Ok(c) => {
                self.stop();
                let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                g.project = None;
                g.step_done.clear();
                g.load_circuit(c);
                self.shell.doc.path = None;
                self.shell.doc.saved_hash_reset();
                drop(g);
                self.canvas.fit_next = true;
                let t = self.now;
                self.toast(t, "Imported. Check the values: SPICE files do not say which part is which LED colour.");
            }
            Err(e) => self.alert(frame, &format!("Could not import {}:\n{e}", path.display())),
        }
    }

    fn import_python_path(&mut self, frame: &eframe::Frame, path: &Path) {
        match crate::storage::read(path) {
            Ok(b) => {
                let text = String::from_utf8_lossy(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).replace("\r\n", "\n").replace('\t', "    ");
                let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                g.code = text;
                drop(g);
                self.dock.focus(Panel::Code);
                let t = self.now;
                self.toast(t, format!("Loaded {} into main.py", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            }
            Err(e) => self.alert(frame, &format!("Could not open {}:\n{e}", path.display())),
        }
    }

    /// Open a native file dialog on its own thread so the window keeps repainting; the result is handled by `poll_dialog`.
    #[cfg(not(target_arch = "wasm32"))]
    fn spawn_dialog(&mut self, ctx: &egui::Context, kind: PickKind, title: &str, file_name: Option<String>, filters: Vec<(&str, Vec<&str>)>, save: bool) {
        if self.shell.dialog.is_some() {
            return; // one dialog at a time
        }
        let dir = self.shell.prefs.last_dir.clone().filter(|d| d.is_dir()).unwrap_or_else(saved_dir);
        let _ = crate::storage::create_dir_all(&dir);
        let title = title.to_string();
        let filters: Vec<(String, Vec<String>)> = filters.into_iter().map(|(n, e)| (n.to_string(), e.into_iter().map(String::from).collect())).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx2 = ctx.clone();
        let run = move || {
            let mut d = rfd::FileDialog::new().set_title(title).set_directory(dir);
            if let Some(n) = file_name {
                d = d.set_file_name(n);
            }
            for (n, e) in &filters {
                let e: Vec<&str> = e.iter().map(|s| s.as_str()).collect();
                d = d.add_filter(n.as_str(), &e);
            }
            let r = if save { d.save_file() } else { d.pick_file() };
            let _ = tx.send(r);
            ctx2.request_repaint();
        };
        if cfg!(target_os = "macos") {
            run(); // the system dialogs must run on the main thread there
        } else {
            std::thread::spawn(run);
        }
        self.shell.dialog = Some((rx, kind));
    }

    /// Pick up the answer of a background file dialog, once it has one.
    fn poll_dialog(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some((rx, _)) = &self.shell.dialog else { return };
        let picked = match rx.try_recv() {
            Ok(p) => p,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => None,
        };
        let Some((_, kind)) = self.shell.dialog.take() else { return };
        let Some(path) = picked else { return };
        match kind {
            #[cfg(target_arch = "wasm32")]
            PickKind::Dropped => self.queue(Cmd::OpenPath(path)),
            PickKind::Open => self.open_path(frame, &path),
            PickKind::ImportSpice => {
                self.remember_dir(&path);
                self.import_spice_path(frame, &path);
            }
            PickKind::ImportPython => {
                self.remember_dir(&path);
                self.import_python_path(frame, &path);
            }
            PickKind::Export(body) => self.finish_export(frame, path, body),
            PickKind::Png(circuit) => {
                self.remember_dir(&path);
                if circuit {
                    // fit the circuit first so the picture shows all of it
                    self.canvas.fit_next = true;
                    self.shell.png_crop = Some(self.canvas.last_rect);
                } else {
                    self.shell.png_crop = None;
                }
                self.shell.png_target = Some(path);
                self.shell.png_wait = 2;
                ctx.request_repaint();
            }
        }
    }

    fn export(&mut self, ctx: &egui::Context, title: &str, default: &str, filter: (&str, &[&str]), body: impl FnOnce(&Sim, &str) -> Result<String, String> + 'static) {
        let base = safe_file_name(&self.export_title());
        self.spawn_dialog(ctx, PickKind::Export(Box::new(body)), title, Some(default.replace("{name}", &base)), vec![(filter.0, filter.1.to_vec())], true);
    }

    fn finish_export(&mut self, frame: &eframe::Frame, path: PathBuf, body: Box<dyn FnOnce(&Sim, &str) -> Result<String, String>>) {
        self.remember_dir(&path);
        let res = {
            let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
            body(&g, &self.export_title())
        };
        match res.and_then(|text| {
            #[cfg(target_arch = "wasm32")]
            { crate::web::download(&path.file_name().unwrap_or_default().to_string_lossy(), text.as_bytes()).map_err(|e| format!("{e:?}")) }
            #[cfg(not(target_arch = "wasm32"))]
            { super::prefs::write_atomic(&path, text.as_bytes()).map_err(|e| e.to_string()) }
        }) {
            Ok(()) => {
                let t = self.now;
                self.toast(t, format!("Exported {}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            }
            Err(e) => self.alert(frame, &format!("Could not export {}:\n{e}", path.display())),
        }
    }

    fn export_title(&self) -> String {
        if self.shell.doc.path.is_some() {
            return self.shell.doc.name();
        }
        let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
        g.project.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| "circuit".into())
    }

    /// Run queued commands (end of frame, after the sim lock is released).
    pub fn run_commands(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.poll_dialog(ctx, frame);
        if let Some(p) = self.shell.pending_save_to.take() {
            if self.save_to(frame, &p) {
                if let Some(what) = self.shell.after_save.take() {
                    self.resume(ctx, what);
                }
            }
        }
        if !self.show_save && self.shell.pending_save_to.is_none() {
            // the save window was cancelled: forget what was waiting for it
            self.shell.after_save = None;
        }
        let cmds = std::mem::take(&mut self.shell.queue);
        for c in cmds {
            if c.replaces_work() && !self.guard(frame, Deferred::Cmd(c.clone())) {
                continue;
            }
            match c {
                Cmd::New => {
                    self.new_request = true;
                }
                Cmd::Open => {
                    if !native_dialogs() {
                        self.show_projects = true;
                        continue;
                    }
                    self.spawn_dialog(ctx, PickKind::Open, "Open circuit", None, vec![("Circuitville circuit", [&[EXT][..], &OLD_EXTS].concat()), ("SPICE netlist", vec!["cir", "sp", "spice", "net"]), ("All files", vec!["*"])], false);
                }
                Cmd::OpenPath(p) => self.open_path(frame, &p),
                Cmd::Save => {
                    self.save(frame, false);
                }
                Cmd::SaveAs => {
                    self.save(frame, true);
                }
                Cmd::ImportSpice => {
                    if !native_dialogs() {
                        self.open_save_window();
                        continue;
                    }
                    self.spawn_dialog(ctx, PickKind::ImportSpice, "Import a SPICE netlist", None, vec![("SPICE netlist", vec!["cir", "sp", "spice", "net", "ckt"]), ("All files", vec!["*"])], false);
                }
                Cmd::ImportPython => {
                    self.spawn_dialog(ctx, PickKind::ImportPython, "Load a Python program into main.py", None, vec![("Python", vec!["py"]), ("All files", vec!["*"])], false);
                }
                Cmd::ExportPython => self.export(ctx, "Export the program", "main.py", ("Python", &["py"]), |s, _| Ok(s.code.clone())),
                Cmd::ExportSpice => self.export(ctx, "Export a SPICE netlist", "{name}.cir", ("SPICE netlist", &["cir"]), |s, n| Ok(crate::netlist_io::export_spice(&s.circuit, n))),
                Cmd::ExportKicad => self.export(ctx, "Export a KiCad netlist", "{name}.net", ("KiCad netlist", &["net"]), |s, n| Ok(crate::netlist_io::export_kicad(&s.circuit, n))),
                Cmd::ExportGuide => self.export(ctx, "Export a breadboard guide", "{name}-guide.md", ("Markdown", &["md"]), |s, n| {
                    let l = crate::breadboard::layout(&s.circuit)?;
                    Ok(crate::breadboard::guide_markdown(n, &l, &crate::breadboard::verify(&l, &s.circuit)))
                }),
                Cmd::ExportSvg => self.export(ctx, "Export the schematic", "{name}.svg", ("SVG drawing", &["svg"]), |s, n| Ok(super::svg_export::export_svg(&s.circuit, n, true))),
                Cmd::Print => {
                    let title = self.export_title();
                    let svg = {
                        let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                        super::svg_export::export_svg(&g.circuit, &title, true)
                    };
                    let body = svg.split_once("?>").map(|(_, b)| b).unwrap_or(&svg);
                    let html = format!(
                        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>@page{{margin:12mm}}body{{margin:0}}svg{{width:100%;height:auto;max-height:95vh}}</style></head><body onload=\"setTimeout(function(){{window.print()}},300)\">{body}</body></html>",
                        title.replace('<', "&lt;")
                    );
                    let path = std::env::temp_dir().join(format!("circuitville-print-{}.html", safe_file_name(&title).replace(' ', "-")));
                    match super::prefs::write_atomic(&path, html.as_bytes()) {
                        Ok(()) => open_with_default_app(&path),
                        Err(e) => self.alert(frame, &format!("Could not prepare the page to print:\n{e}")),
                    }
                }
                Cmd::ExportScopeCsv => self.export(ctx, "Export scope data", "{name}-scope.csv", ("CSV", &["csv"]), |s, _| Ok(scope_csv(&s.scope))),
                Cmd::ExportConsole => self.export(ctx, "Save the console output", "{name}-console.txt", ("Text", &["txt"]), |s, _| Ok(s.console.iter().map(|l| l.text.trim_end_matches('\n').to_string()).collect::<Vec<_>>().join(if cfg!(windows) { "\r\n" } else { "\n" }))),
                Cmd::ExportPng | Cmd::ExportCircuitPng => {
                    let circuit = c == Cmd::ExportCircuitPng;
                    let base = safe_file_name(&self.export_title());
                    let title = if circuit { "Save a picture of the circuit" } else { "Save a picture of the window" };
                    self.spawn_dialog(ctx, PickKind::Png(circuit), title, Some(format!("{base}.png")), vec![("PNG image", vec!["png"])], true);
                }
                Cmd::Exit => {
                    // the guard above already asked; the close request this sends must not ask again
                    self.shell.exiting = true;
                    self.shell.bypass_guard = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // the screenshot is taken on the frame after the dialog closed, so the dialog is not in the picture
        if self.shell.png_wait > 0 {
            // a frame or two for the dialog to vanish and the circuit to be fitted
            self.shell.png_wait -= 1;
            ctx.request_repaint();
        } else if let Some(path) = self.shell.png_target.take() {
            let c2 = ctx.clone();
            let crop = self.shell.png_crop.take().map(|r| r.shrink(1.0));
            let ppp = ctx.pixels_per_point();
            ctx.request_screenshot(move |img| {
                let (w, h) = (img.size[0] as u32, img.size[1] as u32);
                let buf: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), p.a()]).collect();
                let ok = image::RgbaImage::from_raw(w, h, buf)
                    .map(|im| match crop {
                        Some(r) if r.is_positive() => {
                            let x = ((r.min.x * ppp).max(0.0) as u32).min(w.saturating_sub(1));
                            let y = ((r.min.y * ppp).max(0.0) as u32).min(h.saturating_sub(1));
                            let cw = ((r.width() * ppp) as u32).clamp(1, w - x);
                            let ch = ((r.height() * ppp) as u32).clamp(1, h - y);
                            save_picture(&path, &image::imageops::crop_imm(&im, x, y, cw, ch).to_image()).is_ok()
                        }
                        _ => save_picture(&path, &im).is_ok(),
                    })
                    .unwrap_or(false);
                if !ok {
                    eprintln!("circuitville: could not write {}", path.display());
                }
                c2.request_repaint();
            });
        }
    }

    /// Close button, Alt+F4 and File > Exit: offer to save unsaved work first.
    pub fn handle_close(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.shot.is_some() {
            return;
        }
        if std::mem::take(&mut self.shell.exiting) {
            // File > Exit or the prompt's answer: already confirmed
            self.shell.bypass_guard = false;
            return;
        }
        if !self.guard(frame, Deferred::Cmd(Cmd::Exit)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.shell.exiting = false;
        }
    }

    /// The in-app "save your changes?" prompt (used where no native message box is available).
    pub fn confirm_window(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(what) = self.shell.confirm.clone() else { return };
        let mut answer: Option<u8> = None;
        let name = self.shell.doc.name();
        let modal = egui::Modal::new(egui::Id::unique("unsaved-prompt")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new("Save your changes?").size(17.0).strong().color(pal().strong));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("“{name}” has changes that are not saved yet.")).color(pal().muted));
            ui.add_space(10.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new("Cancel")).clicked() {
                    answer = Some(0);
                }
                if ui.add(egui::Button::new("Don't save")).clicked() {
                    answer = Some(2);
                }
                if ui.add(egui::Button::new(RichText::new("Save").strong().color(pal().on_accent)).fill(accent())).clicked() {
                    answer = Some(1);
                }
            });
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(0);
        }
        let Some(a) = answer else { return };
        self.shell.confirm = None;
        let go = match a {
            1 => {
                let saved = self.save(frame, false);
                if !saved && self.show_save {
                    // the in-app save window opened: carry on once it has saved
                    self.shell.after_save = Some(what.clone());
                }
                saved
            }
            2 => true,
            _ => false,
        };
        if !go {
            return;
        }
        self.resume(ctx, what);
    }

    /// Carry on with work that waited for the unsaved-changes prompt.
    fn resume(&mut self, ctx: &egui::Context, what: Deferred) {
        self.shell.bypass_guard = true;
        match what {
            Deferred::Cmd(Cmd::Exit) => {
                self.shell.exiting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Deferred::Cmd(c) => self.shell.queue.insert(0, c),
            Deferred::Project(p, f) => self.pending_open = Some((p, f)),
            Deferred::Quest(l) => self.pending_quest = Some(l),
        }
    }

    /// Files dropped onto the window: circuits open, netlists import, Python files load into the editor.
    pub fn dropped_files(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        if self.shell.dialog.is_none() {
            if let Some(file) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
                let (tx, rx) = std::sync::mpsc::channel();
                self.shell.dialog = Some((rx, PickKind::Dropped));
                let ctx = ctx.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let picked = match file.bytes_async().await {
                        Ok(bytes) => {
                            let path = saved_dir().join(file.path().file_name().unwrap_or_default());
                            let path = crate::web::storage::upload(&path, bytes); Some(path)
                        }
                        Err(e) => { crate::web::status_error(&e); None }
                    };
                    let _ = tx.send(picked); ctx.request_repaint();
                });
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = dropped.into_iter().next() {
            self.queue(Cmd::OpenPath(p));
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let screen = ctx.content_rect();
            egui::Area::new(egui::Id::unique("file-drop-hint")).order(egui::Order::Tooltip).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
                let r = screen.shrink(18.0);
                ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(120));
                ui.painter().rect_stroke(r, rad(14), Stroke::new(2.5, accent()), egui::StrokeKind::Inside);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Drop to open  (.circuitville circuit · .cir netlist · .py program)", egui::FontId::proportional(20.0), Color32::WHITE);
            });
        }
    }

    /// Keep the window title in step with the document: "*name — Circuitville" while there are unsaved changes.
    pub fn update_title(&mut self, ctx: &egui::Context, sim: &Sim) {
        self.shell.doc.refresh(sim);
        let what = if let Some(q) = &self.quest {
            format!("Quest: {}", q.level.title)
        } else if let Some(p) = &sim.project {
            p.title.clone()
        } else {
            format!("{}{}", if self.has_unsaved(sim) { "*" } else { "" }, self.shell.doc.name())
        };
        let title = format!("{what} — Circuitville");
        if title != self.shell.doc.title_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shell.doc.title_sent = title;
        }
    }

    /// Global shortcuts (the canvas handles its own editing keys while it has the pointer or a selection).
    pub fn shortcuts(&mut self, ctx: &egui::Context, sim: &mut Sim, want_run: &mut bool, want_stop: &mut bool) {
        let typing = ctx.egui_wants_keyboard_input();
        let hit = |sc: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(sc));
        if hit(&keys::SAVE_AS) {
            self.queue(Cmd::SaveAs);
        }
        if hit(&keys::SAVE) {
            self.queue(Cmd::Save);
        }
        if hit(&keys::NEW) {
            self.queue(Cmd::New);
        }
        if hit(&keys::OPEN) {
            self.queue(Cmd::Open);
        }
        if hit(&keys::PROJECTS) {
            self.show_projects = true;
        }
        if hit(&keys::SETTINGS) {
            self.show_settings = !self.show_settings;
        }
        if hit(&keys::STOP) {
            *want_stop = true;
        }
        if hit(&keys::RUN) && sim.run_state != RunState::Running {
            *want_run = true;
        }
        if hit(&keys::STEP) {
            if !sim.clock.paused {
                sim.clock.set_paused(true);
            }
            sim.clock.step(0.01);
        }
        if hit(&keys::HELP) {
            self.shell.show_shortcuts = false;
            self.show_doc("concepts/getting-started");
        }
        if hit(&keys::FULLSCREEN) {
            let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
        }
        if !typing {
            if hit(&keys::FOCUS) {
                self.focus_mode = !self.focus_mode;
            }
            if hit(&keys::ZOOM_IN) || hit(&keys::ZOOM_IN2) {
                self.canvas.zoom_by(1.2);
            }
            if hit(&keys::ZOOM_OUT) {
                self.canvas.zoom_by(1.0 / 1.2);
            }
            if hit(&keys::ZOOM_FIT) {
                self.canvas.fit_next = true;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.shell.show_shortcuts {
            self.shell.show_shortcuts = false;
        }
    }

    // ============================================================================================ menu bar
    pub fn menu_bar(&mut self, ui: &mut egui::Ui, sim: &mut Sim, want_run: &mut bool, want_stop: &mut bool) {
        if !self.shell.prefs.menu_bar {
            return;
        }
        let frame = egui::Frame::new().fill(pal().bg1).inner_margin(Margin::symmetric(6, 2));
        egui::Panel::top("menubar").frame(frame).show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                let fmt = |sc: &KeyboardShortcut| ui.ctx().format_shortcut(sc);
                let (s_new, s_open, s_save, s_save_as, s_proj, s_set) = (fmt(&keys::NEW), fmt(&keys::OPEN), fmt(&keys::SAVE), fmt(&keys::SAVE_AS), fmt(&keys::PROJECTS), fmt(&keys::SETTINGS));
                let (s_undo, s_redo, s_dup, s_fit, s_zin, s_zout, s_focus) = (fmt(&keys::UNDO), fmt(&keys::REDO), fmt(&keys::DUPLICATE), fmt(&keys::ZOOM_FIT), fmt(&keys::ZOOM_IN), fmt(&keys::ZOOM_OUT), fmt(&keys::FOCUS));
                let item = |ui: &mut egui::Ui, label: &str, sc: &str, enabled: bool| -> bool {
                    let r = ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(sc));
                    if r.clicked() {
                        ui.close();
                        true
                    } else {
                        false
                    }
                };
                ui.menu_button("File", |ui| {
                    ui.set_min_width(250.0);
                    if item(ui, "New circuit", &s_new, true) {
                        self.queue(Cmd::New);
                    }
                    if item(ui, "Open…", &s_open, true) {
                        self.queue(Cmd::Open);
                    }
                    let recent = self.shell.prefs.recent.clone();
                    ui.add_enabled_ui(!recent.is_empty(), |ui| {
                        ui.menu_button("Open recent", |ui| {
                            ui.set_min_width(300.0);
                            for (k, r) in recent.iter().enumerate() {
                                let name = r.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                                let resp = ui.add_enabled(crate::storage::exists(r), egui::Button::new(format!("{}  {name}", k + 1))).on_hover_text(r.display().to_string());
                                if resp.clicked() {
                                    self.queue(Cmd::OpenPath(r.clone()));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Clear recent files").clicked() {
                                self.shell.prefs.recent.clear();
                                super::prefs::save(&self.shell.prefs);
                                ui.close();
                            }
                        });
                    });
                    ui.separator();
                    if item(ui, "Save", &s_save, true) {
                        self.queue(Cmd::Save);
                    }
                    if item(ui, "Save as…", &s_save_as, true) {
                        self.queue(Cmd::SaveAs);
                    }
                    ui.separator();
                    ui.menu_button("Import", |ui| {
                        ui.set_min_width(220.0);
                        if ui.button("SPICE netlist (.cir)…").clicked() {
                            self.queue(Cmd::ImportSpice);
                            ui.close();
                        }
                        if ui.button("Python program into main.py…").clicked() {
                            self.queue(Cmd::ImportPython);
                            ui.close();
                        }
                    });
                    ui.menu_button("Export", |ui| {
                        ui.set_min_width(240.0);
                        let any = !sim.circuit.components.is_empty();
                        for (label, cmd, en) in [
                            ("SPICE netlist (.cir)…", Cmd::ExportSpice, any),
                            ("KiCad netlist (.net)…", Cmd::ExportKicad, any),
                            ("Breadboard guide (.md)…", Cmd::ExportGuide, any),
                            ("Program (main.py)…", Cmd::ExportPython, true),
                            ("Schematic drawing (.svg, for printing)…", Cmd::ExportSvg, any),
                            ("Picture of the circuit (.png)…", Cmd::ExportCircuitPng, any),
                            ("Picture of the window (.png)…", Cmd::ExportPng, true),
                            ("Scope data (.csv)…", Cmd::ExportScopeCsv, !sim.scope.chans.is_empty()),
                            ("Console output (.txt)…", Cmd::ExportConsole, !sim.console.is_empty()),
                        ] {
                            if ui.add_enabled(en, egui::Button::new(label)).clicked() {
                                self.queue(cmd);
                                ui.close();
                            }
                        }
                    });
                    if item(ui, "Print schematic…", "", !cfg!(target_arch = "wasm32") && !sim.circuit.components.is_empty()) {
                        self.queue(Cmd::Print);
                    }
                    ui.separator();
                    if item(ui, "Guided projects…", &s_proj, true) {
                        self.show_projects = true;
                    }
                    if item(ui, "Quest…", "", true) {
                        self.show_quest = true;
                    }
                    ui.separator();
                    if item(ui, "Settings…", &s_set, true) {
                        self.show_settings = true;
                    }
                    if item(ui, "Open the Circuitville data folder (desktop)", "", !cfg!(target_arch = "wasm32")) {
                        reveal(&crate::profile::default_root());
                    }
                    ui.separator();
                    if item(ui, "Exit", if cfg!(windows) { "Alt+F4" } else { "" }, !cfg!(target_arch = "wasm32")) {
                        self.queue(Cmd::Exit);
                    }
                });
                ui.menu_button("Edit", |ui| {
                    ui.set_min_width(230.0);
                    if item(ui, "Undo", &s_undo, sim.can_undo()) {
                        self.undo_redo(sim, true);
                    }
                    if item(ui, "Redo", &s_redo, sim.can_redo()) {
                        self.undo_redo(sim, false);
                    }
                    ui.separator();
                    let has_sel = self.canvas.selected.is_some() || !self.canvas.multi.is_empty() || self.canvas.selected_wire.is_some();
                    if item(ui, "Cut", "Ctrl+X", has_sel) {
                        self.canvas.copy_selection(sim, ui.ctx());
                        self.canvas.delete_selection(sim);
                    }
                    if item(ui, "Copy", "Ctrl+C", has_sel) {
                        self.canvas.copy_selection(sim, ui.ctx());
                    }
                    if item(ui, "Paste", "Ctrl+V", self.canvas.can_paste()) {
                        self.canvas.paste(sim);
                    }
                    if item(ui, "Duplicate", &s_dup, has_sel) {
                        self.canvas.duplicate_selection(sim);
                    }
                    if item(ui, "Delete", "Del", has_sel) {
                        self.canvas.delete_selection(sim);
                    }
                    ui.separator();
                    if item(ui, "Select all parts", "Ctrl+A", !sim.circuit.components.is_empty()) {
                        self.canvas.select_all(sim);
                    }
                    if item(ui, "Mirror part", "M", self.canvas.selected.is_some()) {
                        if let Some(id) = self.canvas.selected.clone() {
                            sim.edit(|c| {
                                if let Some(p) = c.components.get_mut(&id) {
                                    p.flip = !p.flip;
                                }
                            });
                        }
                    }
                    if item(ui, "Tidy up the parts", "", sim.circuit.components.len() > 1) {
                        sim.edit(crate::layout::tidy);
                        self.canvas.fit_next = true;
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.set_min_width(240.0);
                    let main = self.dock.main_panel_for(sim.project.is_some());
                    if ui.radio(main.is_none() && !self.main_bb, "Circuit").clicked() {
                        self.dock.show_main_view();
                        self.main_bb = false;
                        ui.close();
                    }
                    if ui.radio(main.is_none() && self.main_bb, "Breadboard").clicked() {
                        self.dock.show_main_view();
                        self.main_bb = true;
                        ui.close();
                    }
                    ui.separator();
                    if item(ui, "Zoom in", &s_zin, true) {
                        self.canvas.zoom_by(1.2);
                    }
                    if item(ui, "Zoom out", &s_zout, true) {
                        self.canvas.zoom_by(1.0 / 1.2);
                    }
                    if item(ui, "Fit to window", &s_fit, true) {
                        self.canvas.fit_next = true;
                    }
                    ui.separator();
                    ui.menu_button("Panels", |ui| {
                        ui.set_min_width(200.0);
                        for p in Panel::ALL {
                            if p == Panel::Lesson && sim.project.is_none() {
                                continue;
                            }
                            if ui.button(p.title()).on_hover_text(p.tip()).clicked() {
                                self.focus_mode = false;
                                if self.dock.pane_of(p) == Some(Pane::Main) {
                                    self.dock.set_active(Pane::Main, p);
                                } else {
                                    self.dock.focus(p);
                                }
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("Reset the panel layout").clicked() {
                            self.dock.reset();
                            ui.close();
                        }
                    });
                    if item(ui, if self.focus_mode { "Show the side panels" } else { "Focus on the canvas" }, &s_focus, true) {
                        self.focus_mode = !self.focus_mode;
                    }
                    let fs = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                    if item(ui, if fs { "Leave full screen" } else { "Full screen" }, "F11", true) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
                    }
                    let mut sb = self.shell.prefs.status_bar;
                    if ui.checkbox(&mut sb, "Status bar").changed() {
                        self.shell.prefs.status_bar = sb;
                        super::prefs::save(&self.shell.prefs);
                    }
                    ui.separator();
                    ui.menu_button("Theme", |ui| {
                        let mut names: Vec<&str> = vec![SYSTEM_THEME];
                        names.extend(THEMES.iter().map(|t| t.name));
                        for n in names {
                            if ui.radio(self.settings.theme == n, n).clicked() {
                                self.settings.theme = n.to_string();
                                crate::settings::save(&self.settings);
                                apply_visuals(ui.ctx());
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Interface size", |ui| {
                        for (label, f) in [("Larger", 0.1f32), ("Smaller", -0.1), ("Reset (100%)", 0.0)] {
                            if ui.button(label).clicked() {
                                self.settings.text_scale = if f == 0.0 { 1.0 } else { (self.settings.text_scale + f).clamp(0.8, 1.6) };
                                ui.ctx().set_zoom_factor(self.settings.text_scale);
                                crate::settings::save(&self.settings);
                            }
                        }
                    });
                });
                ui.menu_button("Simulation", |ui| {
                    ui.set_min_width(240.0);
                    let running = sim.run_state == RunState::Running;
                    let pi = sim.project.as_ref().map(|p| p.pi).unwrap_or(true) && !sim.no_pi_mode;
                    if item(ui, "Run main.py", "F5", pi && !running) {
                        *want_run = true;
                    }
                    if item(ui, "Stop", "Shift+F5", running) {
                        *want_stop = true;
                    }
                    ui.separator();
                    let paused = sim.clock.paused;
                    if item(ui, if paused { "Resume the clock" } else { "Pause the clock" }, "Space", true) {
                        sim.clock.set_paused(!paused);
                    }
                    if item(ui, "Step 10 ms", "F10", true) {
                        if !sim.clock.paused {
                            sim.clock.set_paused(true);
                        }
                        sim.clock.step(0.01);
                    }
                    ui.menu_button("Speed", |ui| {
                        for sp in [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0] {
                            let label = if sp < 1.0 { format!("{sp}×") } else { format!("{sp:.0}×") };
                            if ui.radio((sim.clock.speed - sp).abs() < 1e-9, label).clicked() {
                                sim.clock.set_speed(sp);
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if item(ui, "Repair burnt parts", "", true) {
                        sim.reset_damage();
                    }
                    if item(ui, "Clear the console", "", !sim.console.is_empty()) {
                        sim.console.clear();
                    }
                    if item(ui, "Clear the scope", "", !sim.scope.chans.is_empty()) {
                        sim.scope.clear();
                    }
                });
                ui.menu_button("Help", |ui| {
                    ui.set_min_width(240.0);
                    if item(ui, "Getting started", "F1", true) {
                        self.show_doc("concepts/getting-started");
                    }
                    if item(ui, "Field Guide (illustrated tutorial)", "", true) {
                        match field_guide() {
                            Ok(index) => open_with_default_app(&index),
                            Err(e) => {
                                let now = self.now;
                                self.toast(now, format!("Could not open the Field Guide: {e}"));
                            }
                        }
                    }
                    if item(ui, "Electronics ideas (Docs)", "", true) {
                        self.focus_mode = false;
                        self.dock.focus(Panel::Docs);
                    }
                    if sim.project.is_some() && item(ui, "This project's lesson", "", true) {
                        self.focus_mode = false;
                        self.lesson_tab = LessonTab::Lesson;
                        self.dock.focus(Panel::Lesson);
                    }
                    if item(ui, "Keyboard shortcuts", "", true) {
                        self.shell.show_shortcuts = true;
                    }
                    ui.separator();
                    let crash = crate::profile::default_root().join("crash.log");
                    if item(ui, "Show the crash log", "", crash.exists()) {
                        reveal(&crash);
                    }
                    ui.separator();
                    if item(ui, "About Circuitville", "", true) {
                        self.shell.show_about = true;
                    }
                });
            });
        });
    }

    // ============================================================================================ status bar
    pub fn status_bar(&mut self, ui: &mut egui::Ui, sim: &Sim) {
        if !self.shell.prefs.status_bar {
            return;
        }
        let frame = egui::Frame::new().fill(pal().bg1).stroke(Stroke::new(1.0, pal().line)).inner_margin(Margin::symmetric(10, 2));
        egui::Panel::bottom("statusbar").exact_size(24.0).frame(frame).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let small = |t: String, c: Color32| RichText::new(t).size(12.0).color(c);
                let (st, col) = match sim.run_state {
                    RunState::Idle => ("Ready", pal().muted),
                    RunState::Running => ("Running", accent()),
                    RunState::Finished => ("Finished", pal().blue),
                    RunState::Failed => ("Stopped with an error", red()),
                };
                let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, col);
                ui.label(small(st.to_string(), col));
                let clock = format!("t = {:.2} s{}{}", sim.clock.now(), if sim.clock.paused { "  (paused)" } else { "" }, if (sim.clock.speed - 1.0).abs() > 1e-9 { format!("  {}×", sim.clock.speed) } else { String::new() });
                ui.label(small(clock, if sim.clock.paused { pal().amber } else { pal().muted }));
                // selection
                let sel = if self.canvas.multi.len() > 1 {
                    Some(format!("{} parts selected", self.canvas.multi.len()))
                } else if let Some(c) = self.canvas.selected.as_ref().and_then(|id| sim.circuit.components.get(id)) {
                    let title = crate::catalog::part(&c.ty).map(|d| d.title.clone()).unwrap_or_else(|| c.ty.clone());
                    Some(format!("{} · {title}", c.name))
                } else {
                    self.canvas.selected_wire.as_ref().map(|_| "1 wire selected".to_string())
                };
                if let Some(s) = sel {
                    ui.label(small(s, pal().text));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(small(format!("{:.0}%", self.canvas.zoom * 100.0), pal().muted)).on_hover_text("Canvas zoom (Ctrl+wheel, Ctrl+= / Ctrl+-, Ctrl+0 fits)");
                    ui.label(small(format!("{} parts · {} wires", sim.circuit.components.len(), sim.circuit.wires.len()), pal().muted));
                    if let Some((ln, col)) = self.shell.code_cursor.filter(|_| self.dock.active(self.dock.pane_of(Panel::Code).unwrap_or(Pane::Bottom)) == Some(Panel::Code)) {
                        ui.label(small(format!("Ln {ln}, Col {col}"), pal().muted));
                    }
                    let (errs, warns) = sim.problem_counts();
                    let txt = format!("{errs} error{} · {warns} warning{}", if errs == 1 { "" } else { "s" }, if warns == 1 { "" } else { "s" });
                    let c = if errs > 0 { red() } else if warns > 0 { pal().amber } else { pal().muted };
                    if ui.add(egui::Label::new(small(txt, c)).sense(egui::Sense::click())).on_hover_text("Open the Problems panel").clicked() {
                        self.focus_mode = false;
                        self.dock.focus(Panel::Problems);
                    }
                    if self.has_unsaved(sim) {
                        ui.label(small("Unsaved changes".into(), pal().amber));
                    } else if let Some(p) = &self.shell.doc.path {
                        ui.label(small(p.display().to_string(), pal().faint)).on_hover_text("The file this circuit is saved in");
                    }
                });
            });
        });
    }

    // ============================================================================================ windows
    pub fn about_window(&mut self, ctx: &egui::Context) {
        if !self.shell.show_about {
            return;
        }
        let mut open = true;
        egui::Window::new(RichText::new("About Circuitville").strong()).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, -30.0)).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new("Circuitville").size(22.0).strong().color(pal().strong));
            ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(pal().muted));
            ui.label(RichText::new("Ravi Teja Bhupatiraju").color(pal().muted));
            ui.add_space(6.0);
            ui.label("A Raspberry Pi and electronics simulator for beginners: build circuits, watch real voltages and currents, and write gpiozero / RPi.GPIO Python that controls them.");
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} parts · {} guided projects · Quest with {} levels", crate::catalog::catalog().parts.len(), crate::project::all().len(), crate::quest::campaign().levels.iter().flatten().count())).color(pal().muted).size(12.5));
            ui.label(RichText::new("Licence: Apache-2.0 (code), CC-BY (docs and artwork). DejaVu fonts: see LICENSE-DejaVu.").color(pal().faint).size(12.0));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Data folder:").color(pal().muted).size(12.5));
                let root = crate::profile::default_root();
                if ui.link(root.display().to_string()).clicked() {
                    reveal(&root);
                }
            });
        });
        if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.shell.show_about = false;
        }
    }

    pub fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.shell.show_shortcuts {
            return;
        }
        let mut open = true;
        let f = |sc: &KeyboardShortcut| ctx.format_shortcut(sc);
        let rows: Vec<(&str, Vec<(String, &str)>)> = vec![
            ("File", vec![(f(&keys::NEW), "New circuit"), (f(&keys::OPEN), "Open a circuit file"), (f(&keys::SAVE), "Save"), (f(&keys::SAVE_AS), "Save as"), (f(&keys::PROJECTS), "Guided projects"), (f(&keys::SETTINGS), "Settings")]),
            ("Editing the circuit", vec![
                (f(&keys::UNDO), "Undo"), (format!("{} / Ctrl+Shift+Z", f(&keys::REDO)), "Redo"), ("Ctrl+C / Ctrl+X / Ctrl+V".into(), "Copy, cut, paste parts (also between Circuitville windows)"),
                (f(&keys::DUPLICATE), "Duplicate the selection"), ("Del".into(), "Delete the selection"), ("Ctrl+A".into(), "Select every part"), ("Shift+click / Shift+drag".into(), "Add to the selection / box select"),
                ("Arrow keys".into(), "Nudge the selection (Shift: further)"), ("M".into(), "Mirror the selected part"), ("Esc".into(), "Clear the selection"),
            ]),
            ("View", vec![("Wheel / Ctrl+wheel".into(), "Zoom (see Settings to make the wheel scroll)"), ("Middle drag / drag empty space".into(), "Pan"), (format!("{} / {}", f(&keys::ZOOM_IN), f(&keys::ZOOM_OUT)), "Zoom in / out"), (format!("{} / F", f(&keys::ZOOM_FIT)), "Fit to window"), (f(&keys::FOCUS), "Hide or show the side panels"), ("F11".into(), "Full screen")]),
            ("Simulation", vec![("F5 / Ctrl+Enter".into(), "Run main.py"), ("Shift+F5".into(), "Stop"), ("Space".into(), "Pause or resume the clock"), ("F10".into(), "Step 10 ms")]),
            ("Code editor", vec![("Tab / Shift+Tab".into(), "Indent / unindent"), ("Ctrl+/".into(), "Comment or uncomment the line or selection")]),
            ("Help", vec![("F1".into(), "Getting started")]),
        ];
        egui::Window::new(RichText::new("Keyboard shortcuts").strong()).open(&mut open).collapsible(false).resizable(true).default_size(vec2(520.0, 520.0)).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (group, items) in &rows {
                    ui.add_space(6.0);
                    ui.label(RichText::new(group.to_uppercase()).size(10.5).strong().color(pal().faint));
                    egui::Grid::new(*group).num_columns(2).min_col_width(210.0).spacing(vec2(18.0, 4.0)).striped(true).show(ui, |ui| {
                        for (k, what) in items {
                            ui.label(RichText::new(k).monospace().color(accent()));
                            ui.label(*what);
                            ui.end_row();
                        }
                    });
                }
            });
        });
        if !open {
            self.shell.show_shortcuts = false;
        }
    }
}

impl Document {
    /// Mark the document as changed (an import or a recovered autosave is not saved anywhere yet).
    pub fn saved_hash_reset(&mut self) {
        self.saved_hash = self.cur_hash.wrapping_add(1);
    }
}

/// Every scope channel as columns of a CSV table (one time column per channel, since channels sample on their own).
pub fn scope_csv(scope: &crate::scope::Scope) -> String {
    let nl = if cfg!(windows) { "\r\n" } else { "\n" };
    let names: Vec<&String> = scope.chans.keys().collect();
    let mut out = String::new();
    let header: Vec<String> = names.iter().flat_map(|n| {
        let unit = scope.chans[*n].unit;
        let n = n.replace('"', "\"\"");
        [format!("\"{n} time (s)\""), format!("\"{n} ({unit})\"")]
    }).collect();
    out.push_str(&header.join(","));
    out.push_str(nl);
    let rows = scope.chans.values().map(|c| c.pts.len()).max().unwrap_or(0);
    for i in 0..rows {
        let cells: Vec<String> = scope.chans.values().flat_map(|c| match c.pts.get(i) {
            Some((t, v)) => [format!("{t:.4}"), format!("{v:.5}")],
            None => [String::new(), String::new()],
        }).collect();
        out.push_str(&cells.join(","));
        out.push_str(nl);
    }
    out
}

/// Make Explorer open `.circuitville` files with this exe (per user, under HKEY_CURRENT_USER: no administrator rights).
#[cfg(windows)]
pub fn register_file_type() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = super::prefs::strip_verbatim(exe).display().to_string();
    let base = r"HKCU\Software\Classes";
    let entries: [(String, String); 4] = [
        (format!(r"{base}\.{EXT}"), "Circuitville.Circuit".into()),
        (format!(r"{base}\Circuitville.Circuit"), "Circuitville circuit".into()),
        (format!(r"{base}\Circuitville.Circuit\DefaultIcon"), format!("\"{exe}\",0")),
        (format!(r"{base}\Circuitville.Circuit\shell\open\command"), format!("\"{exe}\" \"%1\"")),
    ];
    for (key, value) in entries {
        let out = std::process::Command::new("reg").args(["add", &key, "/ve", "/d", &value, "/f"]).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn register_file_type() -> Result<(), String> {
    Err("only needed on Windows".into())
}

#[cfg(target_arch = "wasm32")]
impl CircuitvilleApp {
    pub fn save(&mut self, frame: &eframe::Frame, as_new: bool) -> bool {
        if as_new || self.shell.doc.path.is_none() {
            self.save_name.clear();
            self.shell.overwrite_save = None;
            self.open_save_window();
            return false;
        }
        let path = self.shell.doc.path.clone().unwrap();
        self.save_to(frame, &path)
    }
    fn spawn_dialog(&mut self, ctx: &egui::Context, kind: PickKind, _title: &str, file_name: Option<String>, filters: Vec<(&str, Vec<&str>)>, save: bool) {
        if self.shell.dialog.is_some() { return; }
        let (tx, rx) = std::sync::mpsc::channel();
        if save {
            let _ = tx.send(Some(saved_dir().join(file_name.unwrap_or_else(|| "circuit.circuitville".into()))));
        } else {
            let accept = filters.iter().flat_map(|(_, exts)| exts.iter()).filter(|e| **e != "*").map(|e| format!(".{e}")).collect::<Vec<_>>().join(",");
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let path = match crate::web::pick(&accept).await {
                    Ok(file) if !file.is_null() => {
                        let name = js_sys::Reflect::get(&file, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_else(|| "upload.circuitville".into());
                        let bytes = js_sys::Reflect::get(&file, &"bytes".into()).map(|v| js_sys::Uint8Array::new(&v).to_vec()).unwrap_or_default();
                        let path = saved_dir().join(std::path::Path::new(&name).file_name().unwrap_or_default());
                        let path = crate::web::storage::upload(&path, bytes);
                        Some(path)
                    }
                    Ok(_) => None,
                    Err(e) => { crate::web::status_error(&format!("Could not upload file: {e:?}")); None }
                };
                let _ = tx.send(path); ctx.request_repaint();
            });
        }
        self.shell.dialog = Some((rx, kind));
    }
}
#[cfg(test)]
mod browser_file_tests {
    use super::*;
    #[test]
    fn uploaded_circuit_accepts_bom_and_rejects_newer_formats() {
        let sim = Sim::new();
        let json = serde_json::to_vec(&SavedFile::of("Upload", &sim)).unwrap();
        let mut bom = vec![0xef, 0xbb, 0xbf]; bom.extend(&json);
        assert_eq!(SavedFile::from_bytes("upload.circuitville", &bom).unwrap().name, "Upload");
        assert!(SavedFile::from_bytes("bad.circuitville", b"not json").is_err());
        let mut future = serde_json::to_value(SavedFile::of("Future", &sim)).unwrap();
        future["version"] = (FORMAT_VERSION + 1).into();
        assert!(SavedFile::from_bytes("future.circuitville", &serde_json::to_vec(&future).unwrap()).is_err());
    }
}

#[cfg(target_arch = "wasm32")]
pub fn reveal(_path: &Path) {
    crate::web::status_error("Browser data stays in this browser. Use Save to download a circuit; native data-folder access is available in the desktop app.");
}
#[cfg(target_arch = "wasm32")]
pub fn open_with_default_app(path: &Path) {
    if path == Path::new("tutorial/index.html") { crate::web::open_guide(); }
    else { reveal(path); }
}
#[cfg(target_arch = "wasm32")]
pub fn field_guide() -> std::io::Result<PathBuf> { Ok("tutorial/index.html".into()) }

fn save_picture(path: &Path, image: &image::RgbaImage) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    { image.save(path).map_err(|e| e.to_string()) }
    #[cfg(target_arch = "wasm32")]
    {
        let mut data = std::io::Cursor::new(Vec::new());
        image.write_to(&mut data, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        crate::web::download(&path.file_name().unwrap_or_default().to_string_lossy(), data.get_ref()).map_err(|e| format!("{e:?}"))
    }
}
