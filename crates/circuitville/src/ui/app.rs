//! Application shell: frame loop, top bar, bottom dock, projects browser, toasts.

use super::canvas::Canvas;
use super::code;
use super::dock::{Dock, Pane, Panel};
use super::icons::{self, Icon};
use super::theme::*;
use crate::catalog;
use crate::project::{self, Project};
use crate::mcp::Host;
use crate::runner;
use crate::sim::{RunState, Sim};
use egui::{vec2, Align, Align2, Color32, FontId, Layout, Margin, RichText, Sense, Stroke, TextEdit};
use std::collections::HashSet;
use std::sync::Arc;
use crate::platform::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LessonTab {
    Steps,
    Lesson,
    Wiring,
}

/// Background start-up work shown on the splash screen.
const FACTS: &[&str] = &[
    "LED stands for Light Emitting Diode. A diode is a one-way street for current.",
    "Conventional current flows from + to −, but the electrons in a wire actually drift the other way.",
    "Resistors wear colour bands because numbers would be far too tiny to print on them.",
    "A 9 V battery is made of six small 1.5 V cells stacked inside.",
    "PWM flicks a pin on and off so fast that your eyes see a dimmer light instead of flicker.",
    "The first computer \"bug\" was a real moth, found stuck in a relay in 1947.",
    "A servo turns to an angle set by the length of a pulse: about 1 to 2 milliseconds.",
    "The Raspberry Pi's GPIO pins work at 3.3 volts. 5 volts can damage them.",
    "A breadboard has hidden metal strips under its holes that join them in rows.",
    "Ohm's law, V = I × R, is named after Georg Ohm, who measured it in the 1820s.",
    "A capacitor stores charge a bit like a tiny battery that fills and empties very fast.",
    "A short circuit is a path with almost no resistance, so the current becomes huge.",
    "The word \"transistor\" comes from \"transfer resistor\".",
    "I²C lets a Raspberry Pi talk to many chips using only two wires.",
    "TV remotes send their button codes as flashes of invisible infrared light.",
    "Even wires have a little resistance, which is why long thin wires can get warm.",
];

pub struct Loader {
    pub progress: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub label: std::sync::Arc<Mutex<String>>,
    pub done: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn start_loader() -> Loader {
    use std::sync::atomic::Ordering::SeqCst;
    let l = Loader { progress: Default::default(), label: Arc::new(Mutex::new("Starting…".into())), done: Default::default() };
    let (p, lab, d) = (l.progress.clone(), l.label.clone(), l.done.clone());
    let load = move || {
        let (lab2, d2) = (lab.clone(), d.clone());
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let step = |pct: u32, text: &str| {
            *lab.lock().unwrap_or_else(|e| e.into_inner()) = text.to_string();
            p.store(pct, SeqCst);
        };
        step(5, "Loading the part library…");
        let n = catalog::catalog().parts.len();
        step(35, &format!("{n} parts ready · loading projects…"));
        let m = project::all().len();
        step(65, &format!("{m} guided projects ready · warming up the solver…"));
        let mut sim = crate::sim::Sim::new();
        sim.new_blank();
        step(90, "Almost there…");
        let _ = crate::layout::needs_layout(&sim.circuit);
        step(100, "Ready");
        d.store(true, SeqCst);
        }));
        if r.is_err() {
            // the splash must never hang: report it, let the app start anyway (data loads on demand)
            *lab2.lock().unwrap_or_else(|e| e.into_inner()) = "Startup problem (see crash.log in your .circuitville folder)".into();
            d2.store(true, SeqCst);
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    crate::platform::thread::spawn(load);
    #[cfg(target_arch = "wasm32")]
    load();
    l
}

pub struct CircuitvilleApp {
    pub profiles: crate::profile::Profiles,
    pub quest: Option<crate::quest::QuestRun>,
    pub show_quest: bool,
    pub quest_world: usize,
    pub quest_selected: Option<String>,
    pub new_profile: Option<super::quest::NewProfile>,
    pub delete_profile_confirm: bool,
    pub pending_quest: Option<&'static crate::quest::Level>,
    pub quest_exit_request: bool,
    pub quest_leave_request: bool,
    pub tutorial_open: bool,
    pub tutorial_page: usize,
    pub celebration: Option<super::quest::Celebration>,
    pub guess_text: String,
    pub quiz_level: Option<String>,
    pub quiz_choice: Option<usize>,
    pub solve_request: bool,
    pub sim: Arc<Mutex<Sim>>,
    pub canvas: Canvas,
    pub host: Arc<Host>,
    pub dock: Dock,
    pub lesson_tab: LessonTab,
    pub palette_filter: String,
    pub show_projects: bool,
    pub project_filter: String,
    pub doc_path: Option<String>,
    pub doc_back: Vec<Option<String>>,
    pub doc_fwd: Vec<Option<String>>,
    pub toast: Option<(String, f64)>,
    pub progress: HashSet<String>,
    pub syntax: Option<(u32, String)>,
    code_hash: u64,
    pub follow_console: bool,
    pub show_all_pins: bool,
    pub shot: Option<crate::ui::shot::Shot>,
    pub completed_toast_for: Option<String>,
    pub pending_open: Option<(&'static Project, bool)>,
    pub demo_request: bool,
    pub show_save: bool,
    pub show_settings: bool,
    pub scope_window: f32,
    pub recover: Option<std::path::PathBuf>,
    pub autosave_hash: u64,
    pub last_autosave: f64,
    pub settings: crate::settings::Settings,
    pub confirm_reset: bool,
    pub save_name: String,
    pub saved: Vec<(String, std::path::PathBuf)>,
    pub new_request: bool,
    pub pending_load: Option<std::path::PathBuf>,
    pub chat: crate::ai::SharedChat,
    pub ai_settings: crate::ai::Settings,
    pub ai_key: String,
    pub ai_input: String,
    pub ai_show_settings: bool,
    pub model_picker: super::chat::ModelPicker,
    pub loader: Loader,
    pub mcp_port: Option<u16>,
    pub accept_request: bool,
    pub splash_shot_done: bool,
    pub splash_finished: bool,
    pub window_sized: u8,
    pub show_trophies: bool,
    pub collection_tab: u8,
    /// hide the side panes so the circuit gets the whole window (Ctrl+B)
    pub focus_mode: bool,
    /// the Quest goal card is shrunk to a pill
    pub hud_collapsed: bool,
    pub review: Option<super::progress_ui::ReviewSession>,
    pub banners: Vec<super::progress_ui::Banner>,
    pub banner_shown: bool,
    pub rank_seen: std::collections::HashMap<String, usize>,
    pub bb: super::breadboard::BbState,
    pub import_path: String,
    pub main_bb: bool,
    pub pending_run_stop: (bool, bool),
    pub ready_at: Option<f64>,
    pub shown: f32,
    pub shot_pending_open: bool,
    /// the desktop shell: open file, menus, dialogs, status bar
    pub shell: super::shell::Shell,
    /// the current frame's time (for toasts raised outside the frame loop's arguments)
    pub now: f64,
    /// syntax-highlighted code, re-built only when the text, the error lines or the running line change
    hl_cache: Option<(u64, egui::text::LayoutJob)>,
    /// a saved circuit waiting for a second click on "Delete"
    pub confirm_delete: Option<std::path::PathBuf>,
    saved_listed: bool,
    recent_outside: Vec<std::path::PathBuf>,
    console_cache: Option<(u64, egui::text::LayoutJob)>,
    pub find: super::find::FindState,
    last_running_line: u32,
}

impl CircuitvilleApp {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<crate::ui::shot::Shot>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        #[cfg(target_arch = "wasm32")]
        crate::web::http::set_context(cc.egui_ctx.clone());
        let loaded_settings = crate::settings::load();
        let prefs = super::prefs::load();
        apply(&cc.egui_ctx);
        // Ctrl+= / Ctrl+- / Ctrl+0 zoom the circuit (as in schematic editors); the interface size lives in Settings
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // a window size saved by a previous run wins over the first-run "fit to the screen"
        let has_saved_window = cc.storage.and_then(|s| s.get_string("window")).is_some();
        cc.egui_ctx.set_zoom_factor(loaded_settings.text_scale);
        let mut profiles = crate::profile::Profiles::load(crate::profile::default_root());
        if profiles.is_empty() && shot.is_some() && std::env::var("CIRCUITVILLE_WELCOME").is_err() {
            profiles.create("Player 1", crate::profile::COLORS[0]);
        }
        let profiles_progress: HashSet<String> = profiles.active().map(|p| p.projects_done.iter().cloned().collect()).unwrap_or_default();
        let recover_ok = shot.is_none() || std::env::var("CIRCUITVILLE_RECOVER").is_ok();
        let sim_arc = crate::sim::shared();
        let host = Host::new(sim_arc.clone());
        host.set_ctx(cc.egui_ctx.clone());
        let port: u16 = std::env::var("CIRCUITVILLE_MCP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8765);
        let mcp_port = if port != 0 && host.serve_http(port) { Some(port) } else { None };
        let mut app = CircuitvilleApp {
            mcp_port,
            sim: sim_arc.clone(),
            canvas: Canvas::default(),
            profiles,
            quest: None,
            show_quest: false,
            quest_world: 0,
            quest_selected: None,
            new_profile: None,
            delete_profile_confirm: false,
            pending_quest: None,
            quest_exit_request: false,
            quest_leave_request: false,
            tutorial_open: false,
            tutorial_page: 0,
            celebration: None,
            guess_text: String::new(),
            quiz_level: None,
            quiz_choice: None,
            solve_request: false,
            host,
            dock: {
                let mut d = if std::env::var("CIRCUITVILLE_HOME").is_ok() && std::env::var("CIRCUITVILLE_SHOT").is_ok() { Dock::default() } else { Dock::load() };
                if std::env::var("CIRCUITVILLE_DOCK").as_deref() == Ok("main") {
                    d.move_to(Panel::Code, Pane::Main);
                }
                if std::env::var("CIRCUITVILLE_DOCK").as_deref() == Ok("right") {
                    d.move_to(Panel::Code, Pane::Right);
                }
                if std::env::var("CIRCUITVILLE_FLOAT").is_ok() {
                    d.move_to(Panel::Assistant, Pane::Float);
                    d.move_to(Panel::Scope, Pane::Float);
                }
                d
            },
            lesson_tab: LessonTab::Steps,
            palette_filter: String::new(),
            show_projects: false,
            project_filter: String::new(),
            doc_path: None,
            doc_back: vec![],
            doc_fwd: vec![],
            toast: None,
            progress: profiles_progress,
            syntax: None,
            code_hash: 0,
            follow_console: true,
            show_all_pins: false,
            shot,
            completed_toast_for: None,
            pending_open: None,
            demo_request: false,
            show_save: false,
            recover: if recover_ok { autosave_path().filter(|p| crate::storage::exists(p)) } else { None },
            autosave_hash: 0,
            last_autosave: 0.0,
            scope_window: 10.0,
            show_settings: std::env::var("CIRCUITVILLE_SETTINGS").is_ok(),
            settings: crate::settings::load(),
            confirm_reset: false,
            save_name: String::new(),
            saved: vec![],
            new_request: false,
            pending_load: None,
            chat: Default::default(),
            ai_settings: crate::ai::load_settings(),
            ai_key: String::new(),
            ai_input: String::new(),
            ai_show_settings: false,
            model_picker: Default::default(),
            loader: start_loader(),
            accept_request: false,
            splash_shot_done: false,
            splash_finished: false,
            window_sized: 0,
            show_trophies: false,
            collection_tab: 0,
            focus_mode: false,
            hud_collapsed: false,
            review: None,
            banners: vec![],
            banner_shown: false,
            rank_seen: Default::default(),
            pending_run_stop: (false, false),
            bb: Default::default(),
            import_path: String::new(),
            main_bb: std::env::var("CIRCUITVILLE_VIEW").as_deref() == Ok("breadboard"),
            ready_at: None,
            shown: 0.0,
            shot_pending_open: false,
            shell: super::shell::Shell { prefs, ..Default::default() },
            now: 0.0,
            hl_cache: None,
            confirm_delete: None,
            saved_listed: false,
            recent_outside: vec![],
            console_cache: None,
            find: Default::default(),
            last_running_line: 0,
        };
        if has_saved_window {
            app.window_sized = 3;
        }
        if app.shell.prefs.remember_key && app.shot.is_none() {
            if let Some(k) = super::secrets::load(&app.ai_settings.provider) {
                app.ai_key = k;
            }
        }
        {
            let g = app.sim.lock().unwrap_or_else(|e| e.into_inner());
            app.shell.doc.mark_saved(&g);
        }
        // `circuitville circuit.circuitville` (also how Explorer's "Open with" passes a file)
        #[cfg(not(target_arch = "wasm32"))]
        if app.shot.is_none() {
            if let Some(f) = std::env::args().skip(1).find(|a| !a.starts_with("--")).map(std::path::PathBuf::from).filter(|p| p.is_file()) {
                app.recover = None;
                app.queue(super::shell::Cmd::OpenPath(f));
            }
        }
        app.shot_pending_open = app.shot.is_some();
        if !app.profiles.is_empty() && app.shot.is_none() && app.profiles.active().map(|p| p.total_stars() == 0 && p.projects_done.is_empty()).unwrap_or(false) {
            app.show_quest = true;
        }
        if app.profiles.is_empty() {
            app.new_profile = Some(super::quest::NewProfile { name: String::new(), color: crate::profile::COLORS[0], required: true });
        }
        app
    }

    pub fn toast(&mut self, t: f64, msg: impl Into<String>) {
        self.toast = Some((msg.into(), t + 2.8));
    }

    pub fn open_project(&mut self, p: &Project, finished: bool) {
        let arc = self.sim.clone();
        self.host.stop();
        let mut s = arc.lock().unwrap_or_else(|e| e.into_inner());
        s.open_project(p.clone());
        if !finished {
            let code = s.code.clone();
            s.load_circuit(crate::model::Circuit::default());
            s.code = code;
        }
        self.shell.doc.path = None;
        self.shell.doc.mark_saved(&s);
        drop(s);
        self.canvas.fit_next = true;
        self.canvas.selected = None;
        self.canvas.multi.clear();
        self.dock.focus(Panel::Lesson);
        self.lesson_tab = LessonTab::Steps;
        self.dock.focus(if p.pi { Panel::Code } else { Panel::Problems });
        self.completed_toast_for = None;
        self.show_projects = false;
    }

    fn run(&mut self, ctx: &egui::Context) {
        self.host.set_ctx(ctx.clone());
        self.host.run();
        self.dock.focus(Panel::Console);
    }

    pub(crate) fn stop(&mut self) {
        self.host.stop();
    }
}

pub fn autosave_path() -> Option<std::path::PathBuf> {
    Some(crate::profile::default_root().join("autosave.json"))
}

/// Saved circuits in the Circuitville "saved" folder (`.circuitville`, and older `.pisim` / `.json` saves), sorted by name.
pub fn list_saved() -> Vec<(String, std::path::PathBuf)> {
    let d = super::shell::saved_dir();
    let mut v: Vec<(String, std::path::PathBuf)> = crate::storage::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| x == super::shell::EXT || super::shell::OLD_EXTS.contains(&x)))
        .map(|e| (e.path().file_stem().unwrap_or_default().to_string_lossy().to_string(), e.path()))
        .collect();
    v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    v
}

fn same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    let c = |p: &std::path::Path| crate::storage::canonicalize(p).map(super::prefs::strip_verbatim).unwrap_or_else(|_| p.to_path_buf());
    c(a) == c(b)
}

fn code_hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

pub fn pill_button(ui: &mut egui::Ui, text: impl Into<String>, fill: Color32, fg: Color32) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(fg).strong()).fill(fill).stroke(Stroke::NONE).corner_radius(rad(16)).min_size(vec2(0.0, 30.0)))
}

pub fn ghost_button(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(pal().text)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(16)).min_size(vec2(0.0, 30.0)))
}

impl eframe::App for CircuitvilleApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.043, 0.059, 0.086, 1.0] // pal().bg0: never flash white while the window is created or resized
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let t = ctx.input(|i| i.time);
        self.now = t;
        self.fit_window_to_screen(&ctx);
        self.handle_close(&ctx, frame);
        // the "System" theme follows the operating system's light / dark switch while the app runs
        if self.settings.theme == super::theme::SYSTEM_THEME {
            let dark = ctx.system_theme().map(|t| t == egui::Theme::Dark);
            if dark != self.shell.system_dark {
                self.shell.system_dark = dark;
                super::theme::apply_visuals(&ctx);
            }
        }
        if !self.splash(ui, t) {
            return;
        }
        if self.shot_pending_open {
            self.shot_pending_open = false;
            if let Some(id) = self.shot.as_ref().and_then(|s| s.open.clone()) {
                if let Some(p) = project::find(&id) {
                    self.open_project(p, true);
                    if std::env::var("CIRCUITVILLE_TIDY").is_ok() {
                        self.sim.lock().unwrap_or_else(|e| e.into_inner()).edit(crate::layout::tidy);
                        self.canvas.fit_next = true;
                    }
                }
            }
        }
        let arc = self.sim.clone();
        let mut guard = arc.lock().unwrap_or_else(|e| e.into_inner());
        let sim: &mut Sim = &mut guard;
        sim.tick();
        if self.host.is_running() || sim.has_dynamics() || sim.run_state == RunState::Running || sim.demo_active() || sim.clock.paused {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        // live syntax check
        let h = code_hash(&sim.code);
        if h != self.code_hash {
            self.code_hash = h;
            self.syntax = runner::check_syntax(&sim.code);
        }
        // keyboard shortcuts
        let (run_key, undo, redo, proj) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::Enter),
                i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                (i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z)) || (i.modifiers.command && i.key_pressed(egui::Key::Y)),
                false,
            )
        });
        // Ctrl+Enter runs the program from the editor or the canvas; in another text box (the assistant) it means "send"
        let typing_elsewhere = ctx.egui_wants_keyboard_input() && !ctx.memory(|m| m.has_focus(egui::Id::unique("circuitville-code-editor")));
        let mut want_run = run_key && !typing_elsewhere && sim.run_state != RunState::Running;
        if undo && !ctx.egui_wants_keyboard_input() {
            self.undo_redo(sim, true);
        }
        if redo && !ctx.egui_wants_keyboard_input() {
            self.undo_redo(sim, false);
        }
        let _ = proj;
        let mut want_stop = false;
        self.shortcuts(&ctx, sim, &mut want_run, &mut want_stop);
        if ctx.input(|i| i.key_pressed(egui::Key::Space) && i.modifiers.is_none()) && !ctx.egui_wants_keyboard_input() && ctx.memory(|m| m.focused().is_none()) {
            let p = sim.clock.paused;
            sim.clock.set_paused(!p);
        }

        self.canvas.reserve_left = if self.quest.is_some() && !self.hud_collapsed { 370.0 } else { 0.0 };
        self.canvas.quest_mode = self.quest.is_some();
        if self.chat.lock().unwrap_or_else(|e| e.into_inner()).busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.menu_bar(ui, sim, &mut want_run, &mut want_stop);
        self.top_bar(ui, sim, t, &mut want_run, &mut want_stop);
        self.status_bar(ui, sim);
        self.side_pane(ui, sim, t, Pane::Bottom, &mut want_run, &mut want_stop);
        self.side_pane(ui, sim, t, Pane::Right, &mut want_run, &mut want_stop);
        self.side_pane(ui, sim, t, Pane::Left, &mut want_run, &mut want_stop);
        self.floating_panels(ui.ctx(), sim, t);
        let (pr, ps) = std::mem::take(&mut self.pending_run_stop);
        want_run |= pr && sim.run_state != RunState::Running;
        want_stop |= ps;
        let main_panel = self.dock.main_panel_for(sim.project.is_some());
        egui::CentralPanel::default().frame(egui::Frame::new().fill(if main_panel.is_some() { pal().bg1 } else { pal().bg0 })).show(ui, |ui| {
            if let Some(p) = main_panel {
                ui.add_space(46.0);
                self.panel_body(ui, sim, t, p, &mut want_run, &mut want_stop);
            } else if self.main_bb {
                self.breadboard_view(ui, sim, t);
            } else {
                self.canvas.show(ui, sim, t);
                self.canvas_overlay(ui, sim, t);
            }
            let has_project = sim.project.is_some();
            {
                // view switcher floating at the top of the main area
                let r = ui.max_rect();
                egui::Area::new(egui::Id::unique("main_switch")).fixed_pos(r.min + vec2(14.0, 10.0)).order(egui::Order::Background).show(ui.ctx(), |ui| {
                    egui::Frame::new().fill(pal().bg1).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(16)).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Circuit / Breadboard, then every panel the user docked into the main area
                            let mut views: Vec<(u8, String)> = vec![(0, "Circuit".into()), (1, "Breadboard".into())];
                            for (i, p) in self.dock.list(Pane::Main).iter().enumerate() {
                                if *p == Panel::Lesson && !has_project {
                                    continue;
                                }
                                views.push((10 + i as u8, p.title().to_string()));
                            }
                            for (v, label) in views {
                                let cur = match main_panel {
                                    Some(p) => 10 + self.dock.list(Pane::Main).iter().position(|x| *x == p).unwrap_or(0) as u8,
                                    None if self.main_bb => 1,
                                    None => 0,
                                };
                                let sel = cur == v;
                                let resp = ui.add(egui::Button::new(RichText::new(&label).strong().color(if sel { Color32::from_rgb(0x04, 0x1f, 0x16) } else { pal().muted })).fill(if sel { accent() } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(rad(12)).sense(Sense::click_and_drag()));
                                if resp.clicked() {
                                    if v >= 10 {
                                        let p = self.dock.list(Pane::Main)[(v - 10) as usize];
                                        self.dock.set_active(Pane::Main, p);
                                    } else {
                                        self.dock.show_main_view();
                                        self.main_bb = v == 1;
                                    }
                                }
                                if v >= 10 && resp.drag_started() {
                                    egui::DragAndDrop::set_payload(ui.ctx(), self.dock.list(Pane::Main)[(v - 10) as usize]);
                                }
                            }
                        });
                    });
                });
            }
        });
        if self.demo_request {
            self.demo_request = false;
            sim.start_demo();
            if sim.project.as_ref().map(|p| p.pi).unwrap_or(false) && sim.run_state != RunState::Running {
                want_run = true;
            }
        }
        {
            use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
            static FR: AtomicU32 = AtomicU32::new(0);
            static SOLVED: AtomicU32 = AtomicU32::new(0);
            let f = FR.fetch_add(1, SeqCst);
            if self.shot.is_some() {
                if f == 4 {
                    if let Ok(id) = std::env::var("CIRCUITVILLE_QUEST") {
                        self.pending_quest = crate::quest::campaign().find(&id);
                    }
                    if std::env::var("CIRCUITVILLE_TROPHIES").is_ok() {
                        self.show_trophies = true;
                        self.collection_tab = std::env::var("CIRCUITVILLE_TROPHIES").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                    }
                    if std::env::var("CIRCUITVILLE_REVIEW").is_ok() {
                        if let Some(p) = self.profiles.active().cloned() {
                            let items = crate::progress::due_reviews(&p, crate::progress::today(), 4);
                            if !items.is_empty() {
                                self.review = Some(super::progress_ui::ReviewSession { items, idx: 0, choice: None, right: 0, first_try_ok: true, finished: false });
                            }
                        }
                    }
                    if std::env::var("CIRCUITVILLE_BANNER").is_ok() {
                        self.progress_event(t);
                    }
                    if let Ok(q) = std::env::var("CIRCUITVILLE_FIND") {
                        self.find.open = true;
                        self.find.replace_open = true;
                        self.find.query = q;
                    }
                    if std::env::var("CIRCUITVILLE_ABOUT").is_ok() {
                        self.shell.show_about = true;
                    }
                    if std::env::var("CIRCUITVILLE_KEYS").is_ok() {
                        self.shell.show_shortcuts = true;
                    }
                    if std::env::var("CIRCUITVILLE_QUESTMAP").is_ok() {
                        self.show_quest = true;
                        self.quest_selected = std::env::var("CIRCUITVILLE_QUESTSEL").ok();
                    }
                }
                // CIRCUITVILLE_ASK="text" sends a message to the assistant (CIRCUITVILLE_AIMODE=teach|build|auto picks the mode)
                if f == 10 {
                    if let Ok(text) = std::env::var("CIRCUITVILLE_ASK") {
                        match std::env::var("CIRCUITVILLE_AIMODE").as_deref() {
                            Ok("build") => self.ai_settings.mode = crate::ai::Mode::Build,
                            Ok("auto") => self.ai_settings.mode = crate::ai::Mode::Auto,
                            Ok("teach") => self.ai_settings.mode = crate::ai::Mode::Teach,
                            _ => {}
                        }
                        self.focus_mode = false;
                        self.dock.focus(super::dock::Panel::Assistant);
                        let (arc, chat, st, key) = (self.host.clone(), self.chat.clone(), self.ai_settings.clone(), self.ai_key.clone());
                        crate::ai::start_agent(arc, chat, st, key, text);
                    }
                }
                if std::env::var("CIRCUITVILLE_NOTUT").is_ok() {
                    self.tutorial_open = false;
                }
                if f > 12 && SOLVED.load(SeqCst) == 0 && std::env::var("CIRCUITVILLE_SOLVE").is_ok() {
                    if let Some(q) = self.quest.as_mut() {
                        SOLVED.store(1, SeqCst);
                        let sol = &q.level.solution;
                        sim.load_circuit(crate::model::Circuit::from_project(&sol.circuit));
                        if let Some(c) = &sol.code {
                            sim.code = c.clone();
                        }
                        q.guess = sol.guess;
                        sim.start_script(&sol.script, q.level.start.pi);
                        self.tutorial_open = false;
                        if q.level.start.pi {
                            self.host.run();
                        }
                    }
                }
            }
        }
        self.quest_frame(&ctx, sim, t);
        self.projects_window(&ctx, sim);
        self.drop_overlay(&ctx);
        self.save_window(&ctx, sim, t, frame);
        self.update_title(&ctx, sim);
        self.dropped_files(&ctx);
        self.settings_window(&ctx);
        self.autosave(&ctx, sim, t);
        {
            // buzzers sound while they are driven (paused sim stays quiet)
            let mut f: Option<f32> = None;
            if !sim.clock.paused {
                if let Some(ev) = &sim.eval {
                    for live in ev.comps.values() {
                        if live.flag("sounding") {
                            let hz = live.f("freq").unwrap_or(0.0) as f32;
                            f = Some(f.unwrap_or(0.0).max(if hz > 20.0 { hz.min(4000.0) } else { 2700.0 }));
                        }
                    }
                }
            }
            crate::audio::buzzer(f);
        }
        self.toasts(&ctx, t);
        self.profile_windows(&ctx);
        self.quiz_window(&ctx);
        self.quest_window(&ctx);
        if self.tutorial_open {
            egui::Area::new(egui::Id::unique("tut_dim")).fixed_pos(ctx.content_rect().min).order(egui::Order::Middle).show(&ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(ctx.content_rect().size(), Sense::click_and_drag());
                ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(170));
            });
        }
        self.tutorial_window(&ctx);
        let crect = self.canvas.last_rect;
        if !self.tutorial_open {
            self.quest_hud(&ctx, crect, sim);
        }
        self.celebration_window(&ctx, t);
        self.review_window(&ctx, t);
        self.trophies_window(&ctx);
        self.banner_ui(&ctx, t);
        self.about_window(&ctx);
        self.shortcuts_window(&ctx);
        // project completion
        if let Some(p) = sim.project.clone() {
            if !sim.step_done.is_empty() && sim.step_done.iter().all(|d| *d) && !self.progress.contains(&p.id) {
                self.progress.insert(p.id.clone());
                if let Some(pr) = self.profiles.active_mut() {
                    pr.projects_done.insert(p.id.clone());
                }
                self.profiles.save_active();
                self.progress_event(t);
                self.toast(t, format!("★  Project complete: {}", p.title));
            }
        }
        // screenshot harness
        if self.shot.as_ref().map(|s| s.right.as_deref() == Some("lessontext")).unwrap_or(false) {
            self.lesson_tab = LessonTab::Lesson;
            self.dock.focus(Panel::Lesson);
        }
        if let Some(shot) = self.shot.as_mut() {
            shot.drive(&ctx, sim, &mut self.canvas, &mut self.dock, t, &mut want_run, &mut self.show_projects);
        }
        drop(guard);
        if std::mem::take(&mut self.quest_exit_request) || std::mem::take(&mut self.quest_leave_request) {
            self.stop();
            let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
            if self.quest.take().is_some() {
                crate::quest::QuestRun::leave(&mut g);
                g.new_blank();
                self.shell.doc.path = None;
                self.shell.doc.mark_saved(&g);
            }
            drop(g);
            self.celebration = None;
            self.tutorial_open = false;
            self.canvas.fit_next = true;
        }
        if let Some(level) = self.pending_quest.take().filter(|l| self.guard(frame, super::shell::Deferred::Quest(*l))) {
            self.stop();
            let first = {
                let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                self.quest = Some(crate::quest::QuestRun::start(level, &mut g));
                self.shell.doc.path = None;
                self.shell.doc.mark_saved(&g);
                !self.profiles.active().map(|p| p.tutorials_seen.contains(&level.id)).unwrap_or(false)
            };
            self.celebration = None;
            self.show_projects = false;
            self.tutorial_open = first;
            self.tutorial_page = 0;
            self.guess_text.clear();
            self.canvas.fit_next = true;
            self.canvas.selected = None;
            self.dock.focus(if level.start.pi { Panel::Code } else { Panel::Problems });
            self.dock.focus(Panel::Inspector);
            if let Some(p) = self.profiles.active_mut() {
                p.quest.entry(level.id.clone()).or_default().attempts += 1;
            }
            self.profiles.save_active();
        }
        if self.accept_request {
            self.accept_request = false;
            let msgs = crate::ai::accept_proposals(&self.host, &self.chat);
            self.chat.lock().unwrap_or_else(|e| e.into_inner()).lines.push(crate::ai::Line::Note(format!("Applied: {}", msgs.join(" · "))));
            self.canvas.fit_next = true;
        }
        if self.new_request {
            self.new_request = false;
            self.stop();
            {
                let mut g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
                if self.quest.take().is_some() {
                    crate::quest::QuestRun::leave(&mut g);
                }
                g.new_blank();
                self.shell.doc.path = None;
                self.shell.doc.mark_saved(&g);
            }
            self.canvas.multi.clear();
            self.canvas.fit_next = true;
            self.canvas.selected = None;
            self.dock.focus(Panel::Inspector);
            self.dock.focus(Panel::Code);
        }
        if let Some(path) = self.pending_load.take() {
            self.queue(super::shell::Cmd::OpenPath(path));
        }
        if let Some((p, finished)) = self.pending_open.take() {
            if self.guard(frame, super::shell::Deferred::Project(p, finished)) {
                self.open_project(p, finished);
            }
            want_run = false;
        }
        if want_stop {
            self.stop();
        }
        if want_run {
            self.run(&ctx);
        }
        self.confirm_window(&ctx, frame);
        self.run_commands(&ctx, frame);
    }
}

impl CircuitvilleApp {
    /// Draws the splash while loading; returns true once the main UI should show.
    /// Evaluate the running level; on completion record the result and start the celebration.
    fn quest_frame(&mut self, _ctx: &egui::Context, sim: &mut Sim, t: f64) {
        if std::mem::take(&mut self.solve_request) {
            if let Some(q) = self.quest.as_mut() {
                let sol = &q.level.solution;
                sim.load_circuit(crate::model::Circuit::from_project(&sol.circuit));
                if let Some(c) = &sol.code {
                    sim.code = c.clone();
                }
                q.guess = sol.guess.or(q.guess);
                sim.start_script(&sol.script, q.level.start.pi);
                if q.level.start.pi {
                    self.host.run();
                }
            }
        }
        let Some(q) = self.quest.as_mut() else { return };
        q.update(sim);
        if q.outcome.is_none() && !self.tutorial_open {
            let hp = q.hint_ports();
            if !hp.is_empty() {
                self.canvas.focus = hp;
                self.canvas.focus_until = t + 1.0;
            }
        }
        if q.recorded || q.outcome.is_none() {
            return;
        }
        q.recorded = true;
        let o = q.outcome.clone().unwrap();
        let level = q.level;
        let Some(prof) = self.profiles.active_mut() else { return };
        let before = prof.total_stars();
        self.rank_seen.entry(prof.id.clone()).or_insert(super::quest::rank_of(before).0);
        let prev = prof.quest.get(&level.id).cloned().unwrap_or_default();
        let first_time = prev.stars == 0;
        let new_best = !first_time && (o.stars > prev.stars || (o.stars == prev.stars && o.time_s < prev.best_time_s));
        let camp = crate::quest::campaign();
        let unlocked_before: HashSet<String> = camp.levels.iter().flatten().filter(|l| camp.prerequisites(l).iter().all(|r| prof.completed(r))).map(|l| l.id.clone()).collect();
        prof.record(&level.id, o.stars, o.time_s, o.parts, o.hints_used);
        for t in &level.teaches {
            prof.codex.insert(t.clone());
        }
        for c in sim.circuit.components.values() {
            prof.codex.insert(c.ty.clone());
        }
        let after = prof.total_stars();
        let mut unlocked = vec![];
        for l in camp.levels.iter().flatten() {
            if !unlocked_before.contains(&l.id) && camp.prerequisites(l).iter().all(|r| prof.completed(r)) {
                unlocked.push(l.title.clone());
            }
        }
        for w in &camp.worlds {
            if before < w.requires_stars && after >= w.requires_stars {
                unlocked.push(format!("World: {}", w.title));
            }
        }
        self.profiles.save_active();
        self.progress_event(t);
        crate::audio::play(if o.stars >= 3 || level.kind == "boss" { crate::audio::Sfx::Fanfare } else { crate::audio::Sfx::Chime });
        self.celebration = Some(super::quest::Celebration {
            start: t,
            level_id: level.id.clone(),
            stars: o.stars,
            earned_text: level.goals.iter().map(|g| (g.text.clone(), true)).collect(),
            bonus_text: level.stars.iter().zip(o.bonus_met.iter()).map(|(s, b)| (s.text.clone(), *b)).collect(),
            time_s: o.time_s,
            new_best,
            first_time,
            boss: level.kind == "boss",
            xp: o.stars * 100 + if first_time { 50 } else { 0 },
            total_before: before,
            total_after: after,
            unlocked,
            learned: level.teaches.clone(),
            recap: level.recap.clone(),
            has_quiz: level.quiz.is_some(),
        });
        self.canvas.celebrate_from = Some(t);
    }

    fn splash(&mut self, ui: &mut egui::Ui, t: f64) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        if self.splash_finished {
            return true;
        }
        let real = self.loader.progress.load(SeqCst) as f32 / 100.0;
        let done = self.loader.done.load(SeqCst) || self.ready_at.map(|s| t - s > 8.0).unwrap_or(false);
        let min_show = if self.shot.is_some() && std::env::var("CIRCUITVILLE_SPLASHSHOT").is_err() { 0.0 } else { 0.9 };
        if let Ok(path) = std::env::var("CIRCUITVILLE_SPLASHSHOT") {
            if t > 0.45 && !self.splash_shot_done {
                self.splash_shot_done = true;
                let c2 = ui.ctx().clone();
                ui.ctx().request_screenshot(move |img| {
                    let (w, h) = (img.size[0] as u32, img.size[1] as u32);
                    let buf: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), p.a()]).collect();
                    if let Some(im) = image::RgbaImage::from_raw(w, h, buf) {
                        let _ = im.save(&path);
                    }
                    c2.send_viewport_cmd(egui::ViewportCommand::Close);
                });
            }
        }
        // ease the displayed progress so the bar always moves smoothly
        let dt = ui.ctx().input(|i| i.stable_dt).min(0.05);
        let target = if done { 1.0 } else { real.min(0.97) };
        self.shown += (target - self.shown) * (1.0 - (-9.0 * dt).exp());
        if self.shown > 0.995 {
            self.shown = 1.0;
        }
        let start = *self.ready_at.get_or_insert(t);
        let finished = done && self.shown >= 1.0 && (t - start) as f32 >= min_show;
        if finished && self.shown >= 1.0 {
            // fade out
            let fade = ((t - start) as f32 - min_show).max(0.0);
            if self.ready_at.is_some() && fade > 0.0 && self.shot.is_none() {
                self.ready_at = None;
                self.splash_finished = true;
            }
        }
        if finished && self.shot.is_some() {
            self.splash_finished = true;
            return true;
        }
        let rect = ui.max_rect();
        let p = ui.painter();
        p.rect_filled(rect, 0.0, pal().bg0);
        let c = rect.center() + vec2(0.0, -30.0);
        // faint circuit-board grid
        for gx in 0..((rect.width() / 28.0) as i32 + 1) {
            for gy in 0..((rect.height() / 28.0) as i32 + 1) {
                p.circle_filled(rect.min + vec2(gx as f32 * 28.0, gy as f32 * 28.0), 1.0, Color32::from_rgb(0x16, 0x1d, 0x29));
            }
        }
        // pulsing logo
        let pulse = ((t * 2.2).sin() as f32 * 0.5 + 0.5) * 0.5;
        for k in 0..5 {
            p.circle_filled(c, 62.0 + k as f32 * 9.0, alpha(accent(), (0.05 - k as f32 * 0.009) * (0.6 + pulse)));
        }
        p.circle_filled(c, 52.0, pal().accent_dim);
        p.circle_stroke(c, 52.0, Stroke::new(3.0, accent()));
        p.text(c + vec2(0.0, -2.0), Align2::CENTER_CENTER, "π", FontId::proportional(64.0), accent());
        p.text(c + vec2(0.0, 96.0), Align2::CENTER_CENTER, "Circuitville", FontId::proportional(40.0), Color32::WHITE);
        p.text(c + vec2(0.0, 132.0), Align2::CENTER_CENTER, "Raspberry Pi circuit simulator", FontId::proportional(15.0), pal().muted);
        // progress bar
        let bar = egui::Rect::from_center_size(c + vec2(0.0, 186.0), vec2(340.0, 8.0));
        p.rect_filled(bar, rad(4), pal().bg3);
        let fill = egui::Rect::from_min_size(bar.min, vec2(bar.width() * self.shown.min(1.0), bar.height()));
        p.rect_filled(fill.expand2(vec2(0.0, 3.0)), rad(7), alpha(accent(), 0.12));
        p.rect_filled(fill, rad(4), accent());
        let label = self.loader.label.lock().unwrap_or_else(|e| e.into_inner()).clone();
        p.text(c + vec2(0.0, 214.0), Align2::CENTER_CENTER, format!("{}   {:.0}%", label, self.shown.min(1.0) * 100.0), FontId::proportional(12.5), pal().faint);
        // a fun fact while you wait (the same one for the whole splash)
        let idx = (crate::profile::now_secs() / 7) as usize % FACTS.len();
        let g = p.layout(format!("Did you know?  {}", FACTS[idx]), FontId::proportional(14.0), pal().muted, (rect.width() - 80.0).min(520.0));
        p.galley(egui::pos2(c.x - g.size().x / 2.0, c.y + 250.0), g, pal().muted);
        ui.ctx().request_repaint();
        false
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, sim: &mut Sim, _t: f64, want_run: &mut bool, want_stop: &mut bool) {
        let frame = egui::Frame::new().fill(pal().bg1).inner_margin(Margin::symmetric(14, 8)).stroke(Stroke::new(1.0, pal().line));
        egui::Panel::top("top").exact_size(52.0).frame(frame).show(ui, |ui| {
            let narrow = ui.available_width() < 1240.0;
            ui.horizontal_centered(|ui| {
                // logo
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 15.0, pal().accent_dim);
                ui.painter().circle_stroke(r.center(), 15.0, Stroke::new(1.5, accent()));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "π", FontId::proportional(19.0), accent());
                ui.label(RichText::new("Circuitville").size(19.0).strong().color(pal().strong));
                ui.add_space(10.0);
                if ui.add(egui::Button::new(RichText::new("Projects  ▾").strong().color(accent())).fill(pal().accent_dim).stroke(Stroke::new(1.0, accent())).corner_radius(rad(16)).min_size(vec2(0.0, 30.0))).on_hover_text(format!("{} guided projects (Ctrl+P)", project::all().len())).clicked() {
                    self.show_projects = true;
                }
                let quest_btn = ui.add(egui::Button::new(RichText::new("Quest").strong().color(pal().amber)).fill(mix(pal().bg1, pal().amber, 0.18)).stroke(Stroke::new(1.0, pal().amber)).corner_radius(rad(16)).min_size(vec2(0.0, 30.0))).on_hover_text("Play levels: goals, stars and a new idea each time");
                if let Some(p) = self.profiles.active() {
                    let today = crate::progress::today();
                    if p.review_day != today && crate::progress::due_count(p, today, 1) > 0 {
                        // a small dot: your daily review is waiting
                        let r = quest_btn.rect;
                        ui.painter().circle_filled(r.right_top() + vec2(-4.0, 4.0), 5.0, red());
                        ui.painter().circle_stroke(r.right_top() + vec2(-4.0, 4.0), 5.0, Stroke::new(1.0, pal().bg1));
                    }
                }
                if quest_btn.clicked() {
                    self.show_quest = true;
                }
                let mut do_new = false;
                let mut do_save = false;
                let menus = self.shell.prefs.menu_bar;
                if narrow && menus {
                    // the menu bar's File menu has these
                } else if narrow {
                    ui.menu_button("File", |ui| {
                        if ui.button("New circuit").clicked() {
                            do_new = true;
                            ui.close();
                        }
                        if ui.button("Save").clicked() {
                            do_save = true;
                            ui.close();
                        }
                    });
                } else {
                    do_new = ui.add(egui::Button::new("New").corner_radius(rad(10)).min_size(vec2(0.0, 30.0))).on_hover_text("Start an empty circuit (Ctrl+N)").clicked();
                    do_save = ui.add(egui::Button::new("Save").corner_radius(rad(10)).min_size(vec2(0.0, 30.0))).on_hover_text("Save this circuit and its code (Ctrl+S)").clicked();
                }
                if do_new {
                    self.queue(super::shell::Cmd::New);
                }
                if do_save {
                    self.queue(super::shell::Cmd::Save);
                }
                if let (false, Some(p)) = (narrow, &sim.project) {
                    ui.label(RichText::new(&p.title).color(pal().muted));
                }
                ui.add_space(14.0);
                // run controls
                let running = sim.run_state == RunState::Running;
                if sim.project.as_ref().map(|p| p.pi).unwrap_or(true) && !sim.no_pi_mode {
                    if running {
                        if icons::icon_label_button(ui, Icon::Stop, "Stop", Color32::from_rgb(0x4a, 0x1a, 0x22), red(), None, true).on_hover_text("Stop the program (Shift+F5)").clicked() {
                            *want_stop = true;
                        }
                    } else if icons::icon_label_button(ui, Icon::Play, "Run", accent(), Color32::from_rgb(0x04, 0x1f, 0x16), None, true).on_hover_text("Run main.py (F5 or Ctrl+Enter)").clicked() {
                        *want_run = true;
                    }
                }
                // clock controls are rarely needed: folded into one menu
                let paused = sim.clock.paused;
                let title = if paused { "Clock · paused".to_string() } else if (sim.clock.speed - 1.0).abs() > 1e-9 { format!("Clock · {}×", sim.clock.speed) } else { "Clock".to_string() };
                ui.menu_button(RichText::new(title).color(if paused || (sim.clock.speed - 1.0).abs() > 1e-9 { pal().amber } else { pal().text }), |ui| {
                    ui.set_min_width(210.0);
                    ui.label(RichText::new(format!("simulated time  {:.2} s", sim.clock.now())).monospace().color(pal().muted));
                    ui.add_space(4.0);
                    ui.label(RichText::new("SPEED").size(10.5).strong().color(pal().faint));
                    ui.horizontal_wrapped(|ui| {
                        for sp in [0.1, 0.5, 1.0, 2.0, 5.0, 10.0] {
                            let sel = (sim.clock.speed - sp).abs() < 1e-9;
                            let label = if sp < 1.0 { format!("{sp}×") } else { format!("{sp:.0}×") };
                            if ui.add(egui::Button::new(RichText::new(label).color(if sel { accent() } else { pal().text })).fill(if sel { pal().accent_dim } else { pal().bg2 }).corner_radius(rad(10))).clicked() {
                                sim.clock.set_speed(sp);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if icons::icon_label_button(ui, if paused { Icon::Play } else { Icon::Pause }, if paused { "Resume" } else { "Pause" }, pal().bg2, pal().text, Some(pal().line), true).clicked() {
                            sim.clock.set_paused(!paused);
                        }
                        if icons::icon_label_button(ui, Icon::Step, "Step 10 ms", pal().bg2, pal().text, Some(pal().line), paused).on_hover_text("Advance 10 ms while paused").clicked() {
                            sim.clock.step(0.01);
                        }
                    });
                });
                // right side
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (errs, warns) = sim.problem_counts();
                    let (txt, col, bg) = if errs > 0 {
                        (if narrow { format!("✖ {errs}") } else { format!("✖  {errs} error{}", if errs > 1 { "s" } else { "" }) }, red(), Color32::from_rgb(0x3a, 0x17, 0x1d))
                    } else if warns > 0 {
                        (if narrow { format!("⚠ {warns}") } else { format!("⚠  {warns} warning{}", if warns > 1 { "s" } else { "" }) }, pal().amber, Color32::from_rgb(0x33, 0x27, 0x12))
                    } else {
                        (if narrow { "✓".to_string() } else { "✓  No problems".to_string() }, accent(), pal().accent_dim)
                    };
                    if ui.add(egui::Button::new(RichText::new(txt).color(col).strong()).fill(bg).stroke(Stroke::NONE).corner_radius(rad(16)).min_size(vec2(0.0, 30.0))).clicked() {
                        self.dock.focus(Panel::Problems);
                    }
                    ui.add_space(6.0);
                    if ui.add(egui::Button::new(RichText::new("⚙").size(16.0)).min_size(vec2(32.0, 30.0)).corner_radius(rad(10))).on_hover_text("Settings").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                    ui.add_space(6.0);
                    self.profile_chip(ui);
                    ui.add_space(6.0);
                    let mut tidy = false;
                    let mut fit = false;
                    if narrow && self.shell.prefs.menu_bar {
                        if ui.add(egui::Button::new(RichText::new("↶").size(16.0)).min_size(vec2(32.0, 30.0)).corner_radius(rad(10))).on_hover_text("Undo (Ctrl+Z)").clicked() {
                            self.undo_redo(sim, true);
                        }
                    } else if narrow {
                        ui.menu_button("Edit", |ui| {
                            if ui.add_enabled(sim.can_undo(), egui::Button::new("Undo   Ctrl+Z")).clicked() {
                                self.undo_redo(sim, true);
                                ui.close();
                            }
                            if ui.add_enabled(sim.can_redo(), egui::Button::new("Redo   Ctrl+Shift+Z")).clicked() {
                                self.undo_redo(sim, false);
                                ui.close();
                            }
                            if ui.button("Fit to window   F").clicked() {
                                fit = true;
                                ui.close();
                            }
                            if ui.button("Tidy up the parts").clicked() {
                                tidy = true;
                                ui.close();
                            }
                            if ui.button(if self.focus_mode { "Show the side panels   Ctrl+B" } else { "Focus on the canvas   Ctrl+B" }).clicked() {
                                self.focus_mode = !self.focus_mode;
                                ui.close();
                            }
                        });
                    } else {
                        if ui.add_enabled(sim.can_redo(), egui::Button::new(RichText::new("↷").size(16.0)).min_size(vec2(32.0, 30.0)).corner_radius(rad(10))).on_hover_text("Redo (Ctrl+Shift+Z)").clicked() {
                            self.undo_redo(sim, false);
                        }
                        if ui.add_enabled(sim.can_undo(), egui::Button::new(RichText::new("↶").size(16.0)).min_size(vec2(32.0, 30.0)).corner_radius(rad(10))).on_hover_text("Undo (Ctrl+Z)").clicked() {
                            self.undo_redo(sim, true);
                        }
                        fit = icons::icon_button(ui, Icon::Fit, "Fit to window (F)", true).clicked();
                        if ui.add(egui::Button::new(RichText::new(if self.focus_mode { "Panels" } else { "Focus" }).color(pal().muted)).corner_radius(rad(10)).min_size(vec2(0.0, 30.0))).on_hover_text("Hide or show the side panels so the circuit gets the whole window (Ctrl+B)").clicked() {
                            self.focus_mode = !self.focus_mode;
                        }
                        tidy = ui.add(egui::Button::new("✦  Tidy").min_size(vec2(0.0, 30.0)).corner_radius(rad(10))).on_hover_text("Tidy: arrange the parts neatly").clicked();
                    }
                    if fit {
                        self.canvas.fit_next = true;
                    }
                    if tidy {
                        sim.edit(crate::layout::tidy);
                        self.canvas.fit_next = true;
                    }
                });
            });
        });
    }

    fn canvas_overlay(&mut self, ui: &mut egui::Ui, sim: &mut Sim, _t: f64) {
        let rect = self.canvas.last_rect;
        // zoom pill, bottom-left of the canvas
        egui::Area::new(egui::Id::unique("zoom_pill")).fixed_pos(rect.left_bottom() + vec2(14.0, -48.0)).order(egui::Order::Background).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(pal().bg1).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(16)).inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if icons::icon_button(ui, Icon::Minus, "Zoom out", true).clicked() {
                        self.canvas.zoom_by(1.0 / 1.2);
                    }
                    ui.label(RichText::new(format!("{:.0}%", self.canvas.zoom * 100.0)).monospace().size(12.0).color(pal().muted));
                    if icons::icon_button(ui, Icon::Plus, "Zoom in", true).clicked() {
                        self.canvas.zoom_by(1.2);
                    }
                });
            });
        });
        // empty-canvas quick start
        if sim.circuit.components.is_empty() && !self.show_projects {
            egui::Area::new(egui::Id::unique("quick")).fixed_pos(rect.center() + vec2(-170.0, 40.0)).order(egui::Order::Middle).show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    if pill_button(ui, "Blink an LED  →", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                        if let Some(p) = project::find("01-01-blink") {
                            self.pending_open = Some((p, true));
                        }
                    }
                    if ghost_button(ui, format!("Browse {} projects", project::all().len())).clicked() {
                        self.show_projects = true;
                    }
                });
            });
        }
        // status line
        let s = &*sim;
        let state = match s.run_state {
            RunState::Idle => ("idle", pal().muted),
            RunState::Running => ("running", accent()),
            RunState::Finished => ("finished", pal().blue),
            RunState::Failed => ("stopped with an error", red()),
        };
        if self.shell.prefs.status_bar {
            return;
        }
        ui.painter().text(rect.right_bottom() + vec2(-16.0, -16.0), Align2::RIGHT_BOTTOM, format!("{}   ·   {} parts · {} wires", state.0, s.circuit.components.len(), s.circuit.wires.len()), FontId::proportional(12.0), state.1);
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let before = self.settings.clone();
        let mut reset = false;
        egui::Window::new(RichText::new("Settings").strong()).open(&mut open).collapsible(false).resizable(false).vscroll(true).max_height((ctx.content_rect().height() - 80.0).max(240.0)).anchor(Align2::CENTER_CENTER, vec2(0.0, -10.0)).show(ctx, |ui| {
            ui.set_min_width(340.0);
            ui.label(RichText::new("LOOK").size(10.5).strong().color(pal().faint));
            ui.horizontal(|ui| {
                ui.label("Text size");
                let mut percent = (self.settings.text_scale * 100.0).round() as i32;
                let mut changed = ui.add(egui::DragValue::new(&mut percent).range(80..=160).speed(1).suffix("%")).changed();
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if ui.add_enabled(percent < 160, egui::Button::new(RichText::new("▲").size(8.0)).min_size(vec2(16.0, 10.0))).on_hover_text("Increase text size").clicked() {
                        percent += 1;
                        changed = true;
                    }
                    if ui.add_enabled(percent > 80, egui::Button::new(RichText::new("▼").size(8.0)).min_size(vec2(16.0, 10.0))).on_hover_text("Decrease text size").clicked() {
                        percent -= 1;
                        changed = true;
                    }
                });
                if changed {
                    self.settings.text_scale = percent as f32 / 100.0;
                }
                if ghost_button(ui, "Reset").clicked() {
                    self.settings.text_scale = 1.0;
                }
            });
            ui.checkbox(&mut self.settings.high_contrast, "High contrast (brighter text and outlines)");
            ui.checkbox(&mut self.settings.colour_blind_safe, "Colour-blind safe colours (blue and orange instead of red and green)");
            ui.checkbox(&mut self.settings.reduce_motion, "Reduce motion (no confetti, no flowing dots)");
            ui.add_space(6.0);
            ui.label(RichText::new("THEME").size(10.5).strong().color(pal().faint));
            ui.horizontal_wrapped(|ui| {
                {
                    // "System": half Daylight, half Midnight, follows the Windows light / dark setting
                    let sel = self.settings.theme == super::theme::SYSTEM_THEME;
                    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 54.0), Sense::click());
                    let (l, d) = (&super::theme::THEMES[1], &super::theme::THEMES[0]);
                    let p = ui.painter();
                    let left = egui::Rect::from_min_max(rect.min, egui::pos2(rect.center().x, rect.max.y));
                    let right = egui::Rect::from_min_max(egui::pos2(rect.center().x, rect.min.y), rect.max);
                    p.rect_filled(left, egui::CornerRadius { nw: rad(10).nw, sw: rad(10).sw, ne: 0, se: 0 }, l.bg1);
                    p.rect_filled(right, egui::CornerRadius { ne: rad(10).ne, se: rad(10).se, nw: 0, sw: 0 }, d.bg1);
                    p.circle_filled(rect.min + vec2(24.0, 20.0), 6.0, l.accent);
                    p.circle_filled(rect.min + vec2(72.0, 20.0), 6.0, d.accent);
                    let lab = egui::Rect::from_center_size(rect.center_bottom() + vec2(0.0, -10.0), vec2(52.0, 15.0));
                    p.rect_filled(lab, rad(6), d.bg2);
                    p.text(lab.center(), Align2::CENTER_CENTER, "System", FontId::proportional(11.5), d.text);
                    p.rect_stroke(rect, rad(10), Stroke::new(if sel { 2.5 } else { 1.0 }, if sel { accent() } else { pal().line }), egui::StrokeKind::Inside);
                    if resp.on_hover_text("Follow the operating system's light or dark mode").clicked() {
                        self.settings.theme = super::theme::SYSTEM_THEME.to_string();
                    }
                }
                for th in super::theme::THEMES.iter() {
                    let sel = self.settings.theme == th.name;
                    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 54.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(rect, rad(10), th.bg1);
                    p.rect_filled(egui::Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(30.0, 20.0)), rad(5), th.bg2);
                    p.rect_filled(egui::Rect::from_min_size(rect.min + vec2(40.0, 6.0), vec2(50.0, 8.0)), rad(4), th.text);
                    p.rect_filled(egui::Rect::from_min_size(rect.min + vec2(40.0, 18.0), vec2(32.0, 8.0)), rad(4), th.muted);
                    p.circle_filled(rect.min + vec2(82.0, 22.0), 5.0, th.accent);
                    p.text(rect.center_bottom() + vec2(0.0, -9.0), Align2::CENTER_CENTER, th.name, FontId::proportional(11.5), th.text);
                    p.rect_stroke(rect, rad(10), Stroke::new(if sel { 2.5 } else { 1.0 }, if sel { accent() } else { th.line }), egui::StrokeKind::Inside);
                    if resp.clicked() {
                        self.settings.theme = th.name.to_string();
                    }
                }
            });
            ui.add_space(6.0);
            if ghost_button(ui, "Reset the panel layout").on_hover_text("Put every panel back where it started").clicked() {
                self.dock.reset();
            }
            ui.add_space(6.0);
            ui.label(RichText::new("DESKTOP").size(10.5).strong().color(pal().faint));
            let before_prefs = self.shell.prefs.clone();
            ui.checkbox(&mut self.shell.prefs.wheel_zooms, "Mouse wheel zooms the circuit (off: the wheel scrolls, Ctrl+wheel zooms)");
            ui.checkbox(&mut self.shell.prefs.native_look, "Compact native look (square corners, like Windows controls)");
            if cfg!(windows) {
                ui.checkbox(&mut self.shell.prefs.system_font, "Use the Windows fonts (Segoe UI, Cascadia Mono or Consolas)");
            }
            ui.checkbox(&mut self.shell.prefs.confirm_unsaved, "Ask before closing or replacing a circuit with unsaved changes");
            ui.checkbox(&mut self.shell.prefs.menu_bar, "Show the menu bar (File, Edit, View…)");
            ui.checkbox(&mut self.shell.prefs.status_bar, "Show the status bar");
            if cfg!(windows) {
                ui.horizontal(|ui| {
                    if ghost_button(ui, "Open .circuitville files with Circuitville").on_hover_text("Double-clicking a .circuitville file in Explorer opens it here (just for your Windows account, no administrator needed)").clicked() {
                        let msg = match super::shell::register_file_type() {
                            Ok(()) => "Done: .circuitville files now open in Circuitville.".to_string(),
                            Err(e) => format!("Could not register the file type: {e}"),
                        };
                        let t = ctx.input(|i| i.time);
                        self.toast(t, msg);
                    }
                });
            }
            if self.shell.prefs != before_prefs {
                super::prefs::save(&self.shell.prefs);
                if self.shell.prefs.system_font != before_prefs.system_font {
                    super::theme::apply(ctx);
                } else {
                    super::theme::apply_visuals(ctx);
                }
            }
            if !self.shell.prefs.menu_bar {
                ui.label(RichText::new("Settings stay on the ⚙ button; F1 opens help.").size(12.0).color(pal().faint));
            }
            ui.add_space(6.0);
            ui.label(RichText::new("SOUND").size(10.5).strong().color(pal().faint));
            ui.checkbox(&mut self.settings.sound, "Sound effects");
            ui.add_enabled(self.settings.sound, egui::Slider::new(&mut self.settings.volume, 0.0..=1.0).text("Volume"));
            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("PROGRESS").size(10.5).strong().color(pal().faint));
            if self.confirm_reset {
                ui.label(RichText::new("Erase this player's Quest stars and progress? This cannot be undone.").color(pal().amber));
                ui.horizontal(|ui| {
                    if pill_button(ui, "Yes, erase", red(), Color32::WHITE).clicked() {
                        reset = true;
                        self.confirm_reset = false;
                    }
                    if ghost_button(ui, "Keep it").clicked() {
                        self.confirm_reset = false;
                    }
                });
            } else if ghost_button(ui, "Reset this player's progress…").clicked() {
                self.confirm_reset = true;
            }
        });
        if reset {
            if let Some(p) = self.profiles.active_mut() {
                p.quest.clear();
                p.quiz_done.clear();
                p.tutorials_seen.clear();
                p.codex.clear();
            }
            self.profiles.save_active();
        }
        if self.settings != before {
            if (self.settings.text_scale - before.text_scale).abs() > f32::EPSILON {
                ctx.set_zoom_factor(self.settings.text_scale);
            }
            crate::settings::save(&self.settings);
            super::theme::apply_visuals(ctx);
        }
        if !open {
            self.show_settings = false;
            self.confirm_reset = false;
        }
    }

    /// Show the in-app "Save to My circuits" window (desktops without a native file dialog).
    pub fn open_save_window(&mut self) {
        self.show_save = true;
        if self.save_name.is_empty() {
            let g = self.sim.lock().unwrap_or_else(|e| e.into_inner());
            self.save_name = if self.shell.doc.path.is_some() { self.shell.doc.name() } else { g.project.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| "My circuit".into()) };
        }
    }

    /// The in-app save window: a name, saved into the Circuitville "saved" folder, plus SPICE import by path. Only used
    /// where no native file dialog is available (File > Save and the dialogs replace it everywhere else).
    fn save_window(&mut self, ctx: &egui::Context, sim: &mut Sim, t: f64, frame: &eframe::Frame) {
        if !self.show_save {
            return;
        }
        let mut open = true;
        let mut do_save = false;
        egui::Window::new(RichText::new("Save circuit").strong()).open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, -80.0)).show(ctx, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            ui.label(RichText::new(format!("Saved in {} — open it again from Projects ▾.", super::shell::saved_dir().display())).color(pal().muted).size(12.5));
            ui.add_space(4.0);
            #[cfg(target_arch = "wasm32")]
            ui.label("Save in My circuits in this browser and download a copy.");
            let r = ui.add(TextEdit::singleline(&mut self.save_name).desired_width(280.0).hint_text("Name"));
            #[cfg(target_arch = "wasm32")]
            {
                if r.changed() { self.shell.overwrite_save = None; }
                if self.shell.overwrite_save.is_some() { ui.label("That name is already saved. Choose another name or click Save again to replace it."); }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if pill_button(ui, "Save", accent(), pal().on_accent).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                    do_save = true;
                }
                if ghost_button(ui, "Cancel").clicked() {
                    self.show_save = false;
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("IMPORT A SPICE FILE").size(10.5).strong().color(pal().faint));
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.import_path).hint_text("path to a .cir / .sp file").desired_width(230.0));
                if ui.button("Import").clicked() {
                    match crate::storage::read(self.import_path.trim()).map_err(|e| e.to_string()).map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n")).and_then(|t| crate::netlist_io::import_spice(&t)) {
                        Ok(c) => {
                            sim.project = None;
                            sim.load_circuit(c);
                            self.shell.doc.path = None;
                            self.shell.doc.saved_hash_reset();
                            self.canvas.fit_next = true;
                            self.show_save = false;
                            self.toast(t, "Imported. Check the values: SPICE files do not say which part is which LED colour.");
                        }
                        Err(e) => self.toast(t, e),
                    }
                }
            });
        });
        if !open {
            self.show_save = false;
        }
        if do_save && !self.save_name.trim().is_empty() {
            let safe: String = self.save_name.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
            let path = super::shell::saved_dir().join(format!("{safe}.{}", super::shell::EXT));
            #[cfg(target_arch = "wasm32")]
            if crate::storage::exists(&path) && self.shell.overwrite_save.as_ref() != Some(&path) {
                self.shell.overwrite_save = Some(path);
                return;
            }
            #[cfg(target_arch = "wasm32")]
            { self.shell.overwrite_save = None; }
            self.show_save = false;
            self.shell.pending_save_to = Some(path);
        }
        let _ = frame;
    }

    /// The first frames: size and centre the window for the screen it opened on. `monitor_size` is in egui points, i.e. already
    /// divided by the display scaling, so a 1920x1080 screen at 150 % gives 1280x720 points.
    fn fit_window_to_screen(&mut self, ctx: &egui::Context) {
        if self.window_sized >= 3 || self.shot.is_some() {
            return;
        }
        let Some(mon) = ctx.input(|i| i.viewport().monitor_size) else {
            self.window_sized += 1; // some platforms report it a frame late; give up after a few tries
            return;
        };
        self.window_sized = 3;
        // leave room for the title bar and taskbar: use at most ~88 % of the screen, never more than the comfortable size
        let w = (mon.x * 0.88).clamp(640.0, 1480.0);
        let h = (mon.y * 0.86).clamp(440.0, 920.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(w, h)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(((mon.x - w) / 2.0).max(0.0), ((mon.y - h) / 2.0 - 12.0).max(0.0))));
    }

    /// Undo / redo change the circuit only: the view (zoom and pan) stays exactly where the user left it.
    pub fn undo_redo(&mut self, sim: &mut Sim, undo: bool) {
        let (pan, zoom, fit) = (self.canvas.pan, self.canvas.zoom, self.canvas.fit_next);
        if undo {
            sim.undo();
        } else {
            sim.redo();
        }
        self.canvas.pan = pan;
        self.canvas.zoom = zoom;
        self.canvas.fit_next = fit && false;
    }

    /// Free-build work is saved every few seconds, so a crash or a closed window loses nothing.
    fn autosave(&mut self, ctx: &egui::Context, sim: &mut Sim, t: f64) {
        if (self.shot.is_some() && self.recover.is_none()) || t - self.last_autosave < 6.0 {
            return;
        }
        self.last_autosave = t;
        if let Some(path) = self.recover.clone() {
            // ask before touching the old file
            let (mut restore, mut dismiss) = (false, false);
            egui::Window::new(RichText::new("Pick up where you left off?").strong()).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, -60.0)).show(ctx, |ui| {
                ui.label("Your last circuit was saved automatically.");
                ui.horizontal(|ui| {
                    restore = pill_button(ui, "Restore it", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked();
                    dismiss = ghost_button(ui, "Start fresh").clicked();
                });
            });
            if restore {
                self.pending_load = Some(path);
                self.recover = None;
            } else if dismiss {
                self.recover = None;
            }
            self.last_autosave = 0.0; // keep the window responsive
            return;
        }
        if sim.project.is_some() || self.quest.is_some() || sim.circuit.components.len() <= 1 {
            return;
        }
        // cheap change check first: the content hash only changes when the circuit or the code did
        self.shell.doc.refresh(sim);
        let h = self.shell.doc.current_hash();
        if h != self.autosave_hash {
            let json = serde_json::to_string(&super::shell::SavedFile::of("Autosave", sim)).unwrap_or_default();
            if let Some(p) = autosave_path() {
                if super::prefs::write_atomic(&p, json.as_bytes()).is_ok() {
                    self.autosave_hash = h;
                }
            }
        }
    }

    fn toasts(&mut self, ctx: &egui::Context, t: f64) {
        if let Some((msg, until)) = self.toast.clone() {
            if t > until {
                self.toast = None;
                return;
            }
            let rect = ctx.content_rect();
            egui::Area::new(egui::Id::unique("toast")).fixed_pos(rect.center_bottom() + vec2(-140.0, -86.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
                egui::Frame::new().fill(Color32::from_rgb(0x0d, 0x2a, 0x22)).stroke(Stroke::new(1.0, accent())).corner_radius(rad(18)).inner_margin(Margin::symmetric(18, 10)).show(ui, |ui| {
                    ui.label(RichText::new(msg).color(Color32::WHITE).strong());
                });
            });
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    pub fn code_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim, want_run: &mut bool, want_stop: &mut bool) {
        use super::find;
        let editor_id = egui::Id::unique("circuitville-code-editor");
        let query_id = egui::Id::unique("circuitville-find-query");
        let ctx = ui.ctx().clone();
        // ---- Find / Replace / Go to line shortcuts (while the editor or the find bar has the keyboard)
        let editor_focus = ctx.memory(|m| m.has_focus(editor_id));
        let bar_focus = ctx.memory(|m| m.focused().map(|f| f == query_id || f == egui::Id::unique("circuitville-find-repl") || f == egui::Id::unique("circuitville-goto")).unwrap_or(false));
        if editor_focus || bar_focus || self.find.open {
            let (f, h, g, f3, sf3) = ctx.input_mut(|i| {
                (
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F)),
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::H)),
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::G)),
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::NONE, egui::Key::F3)),
                    i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::F3)),
                )
            });
            if f || h {
                // start from the selected text, like every editor
                if let Some(sel) = egui::TextEdit::load_state(&ctx, editor_id).and_then(|st| st.cursor.char_range()).filter(|r| r.primary.index.0 != r.secondary.index.0) {
                    let (a, b) = (sel.primary.index.0.min(sel.secondary.index.0), sel.primary.index.0.max(sel.secondary.index.0));
                    let text: String = sim.code.chars().skip(a).take(b - a).collect();
                    if !text.contains('\n') {
                        self.find.query = text;
                    }
                }
                self.find.open = true;
                self.find.goto = false;
                self.find.replace_open = h;
                self.find.focus_query = true;
            }
            if g {
                self.find.open = true;
                self.find.goto = true;
                self.find.focus_query = true;
                self.find.line_text = self.shell.code_cursor.map(|c| c.0.to_string()).unwrap_or_default();
            }
            if (f3 || sf3) && !self.find.query.is_empty() {
                self.find.open = true;
                self.find_step(&ctx, editor_id, &sim.code, if sf3 { -1 } else { 1 });
            }
        }
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let _ = (&want_run, &want_stop);
            if let Some(p) = &sim.project {
                if let Some(orig) = p.files.get("main.py") {
                    if *orig != sim.code && ghost_button(ui, "↺ Restore project code").clicked() {
                        sim.code = orig.clone();
                    }
                }
            }
            match &self.syntax {
                Some((line, msg)) => {
                    let line = *line;
                    if ui.add(egui::Label::new(RichText::new(format!("✖ line {line}: {msg}")).color(red()).size(12.5)).sense(Sense::click())).on_hover_text("Click to go to the line").clicked() {
                        let at = find::line_start(&sim.code, line as usize);
                        self.goto_char(&ctx, editor_id, at, at);
                    }
                }
                None => {
                    ui.label(RichText::new("✓ syntax OK").color(pal().faint).size(12.5));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icons::icon_button(ui, Icon::Search, "Find and replace (Ctrl+F / Ctrl+H)", true).clicked() {
                    self.find.open = !self.find.open;
                    self.find.goto = false;
                    self.find.focus_query = self.find.open;
                }
                ui.label(RichText::new("gpiozero · RPi.GPIO · time · random · math").color(pal().faint).size(12.0));
            });
        });
        // ---- the find bar
        let matches = if self.find.open && !self.find.goto { find::find_matches(&sim.code, &self.find.query, self.find.match_case, self.find.whole_word) } else { vec![] };
        if self.find.current >= matches.len() {
            self.find.current = 0;
        }
        if self.find.open {
            self.find_bar(ui, sim, &matches, editor_id, query_id);
        }
        ui.add_space(2.0);
        let err_lines: Vec<u32> = self.syntax.iter().map(|(l, _)| *l).collect();
        let cur = if sim.run_state == RunState::Running { sim.running_line } else { 0 };
        let hl_cache = &mut self.hl_cache;
        let cur_match = if matches.is_empty() { None } else { Some(self.find.current) };
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
            // tokenising the whole program every frame is wasted work: rebuild only when something it depends on changed
            let key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                text.as_str().hash(&mut h);
                err_lines.hash(&mut h);
                cur.hash(&mut h);
                wrap.to_bits().hash(&mut h);
                matches.hash(&mut h);
                cur_match.hash(&mut h);
                h.finish()
            };
            let job = match hl_cache {
                Some((k, job)) if *k == key => job.clone(),
                _ => {
                    let mut job = code::highlight(text.as_str(), &err_lines, cur);
                    find::mark(&mut job, &matches, cur_match);
                    job.wrap.max_width = wrap;
                    *hl_cache = Some((key, job.clone()));
                    job
                }
            };
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let mut code_cursor = None;
        // while the program runs, keep its current line in view (unless the user is typing in the editor)
        if cur > 0 && cur != self.last_running_line && !ctx.memory(|m| m.has_focus(editor_id)) && self.find.scroll_to.is_none() {
            self.find.scroll_to = Some(find::line_start(&sim.code, cur as usize));
        }
        self.last_running_line = cur;
        let scroll_to = self.find.scroll_to.take();
        egui::Frame::new().fill(super::theme::BG0).show(ui, |ui| egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let gutter_x = ui.cursor().min.x;
                ui.add_space(46.0);
                code::tab_key(ui.ctx(), editor_id, &mut sim.code);
                code::comment_key(ui.ctx(), editor_id, &mut sim.code);
                let out = TextEdit::multiline(&mut sim.code).id(editor_id).font(code::font()).code_editor().desired_width(f32::INFINITY).desired_rows(8).lock_focus(true).layouter(&mut layouter).frame(egui::Frame::NONE).show(ui);
                let _ = code::EditMenu::edit_menu(out.response.response.clone());
                // Ln / Col for the status bar, like any code editor
                code_cursor = out.cursor_range.map(|r| code::line_col(&sim.code, r.primary.index.0));
                if let Some(at) = scroll_to {
                    let r = out.galley.pos_from_cursor(egui::text::CCursor::new(at)).translate(out.galley_pos.to_vec2());
                    ui.scroll_to_rect(r.expand(36.0), None);
                }
                // gutter
                let painter = ui.painter();
                let mut line = 1;
                let mut new_line = true;
                for row in out.galley.rows.iter() {
                    if new_line {
                        let y = out.galley_pos.y + row.min_y() + row.height() / 2.0;
                        let is_cur = line == cur;
                        let is_err = err_lines.contains(&line);
                        painter.text(egui::pos2(gutter_x + 34.0, y), Align2::RIGHT_CENTER, line.to_string(), FontId::monospace(12.0), if is_err { red() } else if is_cur { accent() } else { pal().faint });
                        if is_cur {
                            painter.text(egui::pos2(gutter_x + 40.0, y), Align2::CENTER_CENTER, "▸", FontId::proportional(11.0), accent());
                        }
                    }
                    new_line = row.ends_with_newline;
                    if row.ends_with_newline {
                        line += 1;
                    }
                }
            });
        }));
        self.shell.code_cursor = code_cursor;
    }

    /// Select characters `a..b` in the editor, give it the keyboard and scroll them into view.
    fn goto_char(&mut self, ctx: &egui::Context, editor_id: egui::Id, a: usize, b: usize) {
        let mut st = egui::TextEdit::load_state(ctx, editor_id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
        st.store(ctx, editor_id);
        ctx.memory_mut(|m| m.request_focus(editor_id));
        self.find.scroll_to = Some(a);
    }

    /// Move to the next (`dir` = 1) or previous (-1) match and select it (the find field keeps the keyboard).
    fn find_step(&mut self, ctx: &egui::Context, editor_id: egui::Id, code: &str, dir: i32) {
        let m = super::find::find_matches(code, &self.find.query, self.find.match_case, self.find.whole_word);
        if m.is_empty() {
            return;
        }
        let n = m.len();
        self.find.current = if dir >= 0 { (self.find.current + 1) % n } else { (self.find.current + n - 1) % n };
        let (a, b) = m[self.find.current];
        let mut st = egui::TextEdit::load_state(ctx, editor_id).unwrap_or_default();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
        st.store(ctx, editor_id);
        self.find.scroll_to = Some(a);
    }

    fn find_bar(&mut self, ui: &mut egui::Ui, sim: &mut Sim, matches: &[(usize, usize)], editor_id: egui::Id, query_id: egui::Id) {
        use super::find;
        let ctx = ui.ctx().clone();
        let mut close = false;
        egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(8)).inner_margin(Margin::symmetric(8, 4)).outer_margin(Margin::symmetric(10, 2)).show(ui, |ui| {
            if self.find.goto {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Go to line").color(pal().muted));
                    let r = ui.add(TextEdit::singleline(&mut self.find.line_text).id(egui::Id::unique("circuitville-goto")).desired_width(70.0).hint_text("line"));
                    if std::mem::take(&mut self.find.focus_query) {
                        r.request_focus();
                    }
                    let total = sim.code.lines().count().max(1);
                    ui.label(RichText::new(format!("of {total}")).color(pal().faint).size(12.0));
                    let go = (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.button("Go").clicked();
                    if go {
                        if let Ok(n) = self.find.line_text.trim().parse::<usize>() {
                            let at = find::line_start(&sim.code, n.clamp(1, total));
                            self.goto_char(&ctx, editor_id, at, at);
                            close = true;
                        }
                    }
                    if ui.button("✕").on_hover_text("Close (Esc)").clicked() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                        close = true;
                    }
                });
                return;
            }
            ui.horizontal(|ui| {
                let toggle = if self.find.replace_open { "▾" } else { "▸" };
                if ui.small_button(toggle).on_hover_text("Show replace (Ctrl+H)").clicked() {
                    self.find.replace_open = !self.find.replace_open;
                }
                let r = ui.add(TextEdit::singleline(&mut self.find.query).id(query_id).desired_width(180.0).hint_text("Find"));
                if std::mem::take(&mut self.find.focus_query) {
                    r.request_focus();
                    if let Some(mut st) = egui::TextEdit::load_state(&ctx, query_id) {
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.find.query.chars().count()))));
                        st.store(&ctx, query_id);
                    }
                }
                if r.changed() {
                    // jump to the first match at or after the cursor as you type
                    let m = find::find_matches(&sim.code, &self.find.query, self.find.match_case, self.find.whole_word);
                    let from = egui::TextEdit::load_state(&ctx, editor_id).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index.0.min(r.secondary.index.0)).unwrap_or(0);
                    self.find.current = m.iter().position(|(a, _)| *a >= from).unwrap_or(0);
                    if let Some(&(a, b)) = m.get(self.find.current) {
                        let mut st = egui::TextEdit::load_state(&ctx, editor_id).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                        st.store(&ctx, editor_id);
                        self.find.scroll_to = Some(a);
                    }
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter {
                    let back = ui.input(|i| i.modifiers.shift);
                    self.find_step(&ctx, editor_id, &sim.code, if back { -1 } else { 1 });
                    r.request_focus();
                }
                let count = if self.find.query.is_empty() { String::new() } else if matches.is_empty() { "No results".into() } else { format!("{} of {}", self.find.current + 1, matches.len()) };
                ui.label(RichText::new(count).size(12.0).color(if !self.find.query.is_empty() && matches.is_empty() { red() } else { pal().muted }));
                if ui.selectable_label(self.find.match_case, "Aa").on_hover_text("Match case").clicked() {
                    self.find.match_case = !self.find.match_case;
                }
                if ui.selectable_label(self.find.whole_word, RichText::new("ab").underline()).on_hover_text("Whole words only").clicked() {
                    self.find.whole_word = !self.find.whole_word;
                }
                if ui.add_enabled(!matches.is_empty(), egui::Button::new("↑")).on_hover_text("Previous match (Shift+F3)").clicked() {
                    self.find_step(&ctx, editor_id, &sim.code, -1);
                }
                if ui.add_enabled(!matches.is_empty(), egui::Button::new("↓")).on_hover_text("Next match (F3, Enter)").clicked() {
                    self.find_step(&ctx, editor_id, &sim.code, 1);
                }
                if ui.button("✕").on_hover_text("Close (Esc)").clicked() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                    close = true;
                }
            });
            if self.find.replace_open {
                ui.horizontal(|ui| {
                    ui.add_space(26.0);
                    ui.add(TextEdit::singleline(&mut self.find.replacement).id(egui::Id::unique("circuitville-find-repl")).desired_width(180.0).hint_text("Replace with"));
                    if ui.add_enabled(!matches.is_empty(), egui::Button::new("Replace")).on_hover_text("Replace this match and find the next").clicked() {
                        if let Some(&m) = matches.get(self.find.current) {
                            sim.code = find::replace_ranges(&sim.code, &[m], &self.find.replacement);
                            // the next match is now at the same index
                            let next = find::find_matches(&sim.code, &self.find.query, self.find.match_case, self.find.whole_word);
                            let start = m.0 + self.find.replacement.chars().count();
                            self.find.current = next.iter().position(|(a, _)| *a >= start).unwrap_or(0);
                            if let Some(&(a, b)) = next.get(self.find.current) {
                                let mut st = egui::TextEdit::load_state(&ctx, editor_id).unwrap_or_default();
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                                st.store(&ctx, editor_id);
                                self.find.scroll_to = Some(a);
                            }
                        }
                    }
                    if ui.add_enabled(!matches.is_empty(), egui::Button::new("Replace all")).clicked() {
                        let n = matches.len();
                        sim.code = find::replace_ranges(&sim.code, matches, &self.find.replacement);
                        self.find.current = 0;
                        let t = ctx.input(|i| i.time);
                        self.toast(t, format!("Replaced {n} match{}", if n == 1 { "" } else { "es" }));
                    }
                });
            }
        });
        if close {
            self.find.open = false;
            self.find.goto = false;
            ctx.memory_mut(|m| m.request_focus(editor_id));
        }
    }

    pub fn console_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if ghost_button(ui, "Clear").clicked() {
                sim.console.clear();
            }
            if ghost_button(ui, "Copy all").on_hover_text("Copy the whole console to the clipboard").clicked() {
                ui.ctx().copy_text(sim.console.iter().map(|l| l.text.as_str()).collect::<String>());
            }
            if ghost_button(ui, "Save…").on_hover_text("Save the console output to a text file").clicked() {
                self.queue(super::shell::Cmd::ExportConsole);
            }
            ui.checkbox(&mut self.follow_console, "Auto-scroll").on_hover_text("Keep the newest output in view");
            let st = match sim.run_state {
                RunState::Running => ("● running", accent()),
                RunState::Failed => ("● ended with an error", red()),
                RunState::Finished => ("● finished", pal().blue),
                RunState::Idle => ("● idle", pal().muted),
            };
            ui.label(RichText::new(st.0).color(st.1));
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(self.follow_console).show(ui, |ui| {
            ui.add_space(4.0);
            if sim.console.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("Program output appears here. Press ▶ Run.").color(pal().faint));
                });
            }
            if !sim.console.is_empty() {
                // one selectable text block (select across lines, Ctrl+C) instead of thousands of widgets, rebuilt
                // only when lines arrive or leave
                let key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    sim.console.len().hash(&mut h);
                    sim.console.first().map(|l| &l.text).hash(&mut h);
                    sim.console.last().map(|l| &l.text).hash(&mut h);
                    crate::settings::colour_blind_safe().hash(&mut h);
                    h.finish()
                };
                if self.console_cache.as_ref().map(|c| c.0) != Some(key) {
                    let mut job = egui::text::LayoutJob::default();
                    let font = FontId::monospace(13.0);
                    let n = sim.console.len();
                    for (k, l) in sim.console.iter().enumerate() {
                        let col = if l.is_error { red() } else { Color32::from_rgb(0xd6, 0xde, 0xeb) };
                        let text = if k + 1 == n { l.text.trim_end_matches('\n') } else { l.text.as_str() };
                        job.append(text, 0.0, egui::TextFormat { font_id: font.clone(), color: col, ..Default::default() });
                    }
                    self.console_cache = Some((key, job));
                }
                if let Some((_, job)) = &self.console_cache {
                    ui.horizontal_top(|ui| {
                        ui.add_space(12.0);
                        ui.add(egui::Label::new(job.clone()).selectable(true).wrap());
                    });
                }
            }
        });
    }

    pub fn problems_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim, t: f64) {
        let probs = sim.problems();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            if probs.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new("✓").size(22.0).color(accent()));
                    ui.vertical(|ui| {
                        ui.label(RichText::new("No problems found").strong().color(pal().strong));
                        ui.label(RichText::new("Circuitville checks your circuit continuously. Try removing the resistor!").color(pal().muted));
                    });
                });
            }
            let mut fix = None;
            let mut focus = None;
            let mut doc = None;
            for p in &probs {
                let (icon, col, bg) = match p.severity {
                    crate::problems::Sev::Error => ("✖", red(), Color32::from_rgb(0x2a, 0x15, 0x1a)),
                    crate::problems::Sev::Warning => ("⚠", pal().amber, Color32::from_rgb(0x2a, 0x22, 0x12)),
                };
                egui::Frame::new().fill(bg).stroke(Stroke::new(1.0, alpha(col, 0.35))).corner_radius(rad(10)).inner_margin(Margin::symmetric(12, 8)).outer_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(icon).size(16.0).color(col));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&p.message).color(pal().strong).strong());
                            ui.label(RichText::new(&p.why).color(pal().muted).size(13.0));
                            ui.horizontal(|ui| {
                                if let Some(f) = &p.fix {
                                    if pill_button(ui, format!("✦  {}", f.label), accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                                        fix = Some(f.clone());
                                    }
                                }
                                if !p.targets.is_empty() && ghost_button(ui, "Show me").clicked() {
                                    focus = Some(p.targets.clone());
                                }
                                if catalog::doc(&p.doc).is_some() && ghost_button(ui, "Learn why").clicked() {
                                    doc = Some(p.doc.clone());
                                }
                            });
                        });
                    });
                });
            }
            if let Some(f) = fix {
                sim.apply_fix(&f);
                self.toast(t, format!("Applied: {}", f.label));
            }
            if let Some(tg) = focus {
                self.canvas.focus_on(sim, &tg, t);
            }
            if let Some(d) = doc {
                self.show_doc(&d);
            }
            if sim.circuit.components.values().any(|c| sim.comp_state.get(&c.id).map(|s| s.keys().any(|k| k.starts_with("burnt"))).unwrap_or(false)) || sim.pins.values().any(|p| p.damaged) {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if pill_button(ui, "⚙  Repair burnt parts", pal().amber, Color32::BLACK).clicked() {
                        sim.reset_damage();
                    }
                });
            }
        });
    }

    pub fn pins_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.checkbox(&mut self.show_all_pins, "Show all 28 GPIO pins");
            ui.label(RichText::new("level · mode · voltage · current").color(pal().faint).size(12.0));
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let Some(ev) = &sim.eval else { return };
            ui.add_space(4.0);
            ui.vertical(|ui| {
                for b in 0..28u8 {
                    let Some(pe) = ev.pins.get(&b) else { continue };
                    let used = sim.claimed.contains(&b) || sim.pins.contains_key(&b);
                    let wired = ev.nets.members.get(&pe.net).map(|m| m.len() > 1).unwrap_or(false);
                    if !self.show_all_pins && !used && !wired {
                        continue;
                    }
                    let hi = pe.v > 1.65;
                    let col = if pe.st.damaged { red() } else if pe.st.out { if pe.st.duty.map(|d| d > 0.0 && d < 1.0).unwrap_or(false) { pal().amber } else if hi { Color32::from_rgb(0xff, 0xe0, 0x4d) } else { pal().faint } } else if hi { pal().blue } else { pal().faint };
                    egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, if used { alpha(col, 0.5) } else { pal().line })).corner_radius(rad(10)).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(138.0));
                        let mode = if pe.st.damaged { "damaged".to_string() } else if pe.st.out { match pe.st.duty { Some(d) if d > 0.0 && d < 1.0 => format!("PWM {:.0}% @ {:.0} Hz", d * 100.0, pe.st.freq), _ => format!("output {}", if hi { "HIGH" } else { "LOW" }) } } else if used { format!("input · reads {}", if pe.read { "1" } else { "0" }) } else { "idle".to_string() };
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                            if hi {
                                super::draw::glow(ui.painter(), r.center(), 9.0, col, 0.8);
                            }
                            ui.painter().circle_filled(r.center(), 4.5, col);
                            ui.label(RichText::new(format!("GPIO{b}")).strong().color(pal().strong));
                            ui.add_space(8.0);
                            ui.label(RichText::new(mode.clone()).size(12.0).color(pal().muted));
                            ui.add_space(8.0);
                            ui.label(RichText::new(format!("{:.2} V   {:+.1} mA", pe.v, pe.current_ma)).monospace().size(12.0).color(Color32::from_rgb(0xb9, 0xc6, 0xda)));
                        });
                    });
                }
            });
        });
    }

    pub fn scope_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if ghost_button(ui, "Clear").clicked() {
                sim.scope.clear();
            }
            if ghost_button(ui, "Export CSV…").on_hover_text("Save every trace as a table you can open in Excel").clicked() {
                self.queue(super::shell::Cmd::ExportScopeCsv);
            }
            ui.add(egui::Slider::new(&mut self.scope_window, 1.0..=20.0).text("seconds shown").logarithmic(true));
            ui.label(RichText::new("GPIO pins in use, meters, LEDs and capacitors, against simulated time.").color(pal().faint).size(12.0));
        });
        if sim.scope.chans.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new("Nothing to draw yet. Run a program or close a switch.").color(pal().faint));
            });
            return;
        }
        let now = sim.clock.now() as f32;
        let win = self.scope_window;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // time axis: the right edge is "now", the left edge is `win` seconds ago
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 16.0), egui::Sense::hover());
            let hp = ui.painter_at(hr);
            let (x0, x1) = (hr.min.x + 170.0, hr.max.x - 10.0);
            for k in 0..=4 {
                let x = x0 + (x1 - x0) * k as f32 / 4.0;
                let txt = if k == 4 { "now".to_string() } else { format!("{:.1}s", -(win * (4 - k) as f32 / 4.0)) };
                hp.text(egui::pos2(x, hr.center().y), if k == 4 { Align2::RIGHT_CENTER } else if k == 0 { Align2::LEFT_CENTER } else { Align2::CENTER_CENTER }, txt, FontId::monospace(10.0), pal().faint);
            }
            for (name, ch) in &sim.scope.chans {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 56.0), egui::Sense::hover());
                let p = ui.painter_at(rect);
                p.rect_filled(rect, 8.0, pal().bg0);
                p.rect_stroke(rect, 8.0, Stroke::new(1.0, pal().line), egui::StrokeKind::Inside);
                let plot = egui::Rect::from_min_max(rect.min + vec2(170.0, 6.0), rect.max - vec2(10.0, 6.0));
                let (mut lo, mut hi) = if ch.digital { (0.0f32, 3.3f32) } else { (f32::MAX, f32::MIN) };
                if !ch.digital {
                    for q in ch.pts.iter().filter(|q| q.0 >= now - win) {
                        lo = lo.min(q.1);
                        hi = hi.max(q.1);
                    }
                    if lo > hi {
                        lo = 0.0;
                        hi = 1.0;
                    }
                    // never zoom in on tiny wobbles: show at least 1 V / 1 mA of range so a steady value is a flat line
                    let min_span = 1.0f32;
                    if hi - lo < min_span {
                        let mid = (hi + lo) / 2.0;
                        lo = mid - min_span / 2.0;
                        hi = mid + min_span / 2.0;
                    }
                    let pad = (hi - lo) * 0.1;
                    lo -= pad;
                    hi += pad;
                }
                let col = if ch.digital { accent() } else if ch.unit == "mA" { pal().amber } else { pal().blue };
                let last = ch.pts.back().map(|q| q.1).unwrap_or(0.0);
                p.text(rect.min + vec2(10.0, 14.0), Align2::LEFT_CENTER, name, FontId::proportional(12.5), pal().text);
                p.text(rect.min + vec2(10.0, 34.0), Align2::LEFT_CENTER, format!("{last:.2} {}", ch.unit), FontId::monospace(12.0), col);
                // scale labels: top and bottom of the vertical axis
                let (top_txt, bot_txt) = if ch.digital { ("3.3".to_string(), "0".to_string()) } else { (format!("{hi:.1}"), format!("{lo:.1}")) };
                p.text(egui::pos2(plot.min.x - 6.0, plot.min.y + 5.0), Align2::RIGHT_CENTER, top_txt, FontId::monospace(10.0), pal().faint);
                p.text(egui::pos2(plot.min.x - 6.0, plot.max.y - 5.0), Align2::RIGHT_CENTER, bot_txt, FontId::monospace(10.0), pal().faint);
                let to = |tt: f32, v: f32| egui::pos2(plot.min.x + (tt - (now - win)) / win * plot.width(), plot.max.y - (v - lo) / (hi - lo).max(1e-6) * plot.height());
                for k in 0..=4 {
                    let x = plot.min.x + plot.width() * k as f32 / 4.0;
                    p.line_segment([egui::pos2(x, plot.min.y), egui::pos2(x, plot.max.y)], Stroke::new(1.0, alpha(pal().line, 0.6)));
                }
                let mut pts: Vec<egui::Pos2> = vec![];
                let mut prev: Option<(f32, f32)> = None;
                for &(tt, v) in ch.pts.iter().filter(|q| q.0 >= now - win - 0.1) {
                    if ch.digital {
                        // step shape for logic levels
                        if let Some((_, pv)) = prev {
                            pts.push(to(tt, pv));
                        }
                    }
                    pts.push(to(tt, v));
                    prev = Some((tt, v));
                }
                // hold the last value up to the present
                if let Some((_, pv)) = prev {
                    pts.push(to(now, pv));
                }
                if pts.len() > 1 {
                    p.add(egui::Shape::line(pts, Stroke::new(1.6, col)));
                }
                if resp.hovered() {
                    if let Some(h) = ui.input(|i| i.pointer.hover_pos()).filter(|h| plot.contains(*h)) {
                        let tt = now - win + (h.x - plot.min.x) / plot.width() * win;
                        if let Some(q) = ch.pts.iter().min_by(|a, b| (a.0 - tt).abs().partial_cmp(&(b.0 - tt).abs()).unwrap_or(std::cmp::Ordering::Equal)) {
                            p.line_segment([egui::pos2(h.x, plot.min.y), egui::pos2(h.x, plot.max.y)], Stroke::new(1.0, alpha(Color32::WHITE, 0.5)));
                            p.text(egui::pos2(h.x + 6.0, plot.min.y + 8.0), Align2::LEFT_CENTER, format!("{:.2} s  {:.3} {}", q.0, q.1, ch.unit), FontId::monospace(11.5), Color32::WHITE);
                        }
                    }
                }
            }
        });
    }

    pub fn bus_tab(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if ghost_button(ui, "Clear").clicked() {
                sim.i2c.log.clear();
            }
            ui.label(RichText::new("Every I²C transaction on GPIO2 (SDA) / GPIO3 (SCL). NACK = nobody answered at that address.").color(pal().faint).size(12.0));
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if sim.i2c.log.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("No I²C traffic yet. Run a program that uses smbus2.").color(pal().faint));
                });
            }
            for e in sim.i2c.log.iter().rev().take(200).collect::<Vec<_>>().into_iter().rev() {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new(format!("{:7.3}s", e.t)).monospace().color(pal().faint));
                    ui.label(RichText::new(format!("0x{:02x}", e.addr)).monospace().color(pal().blue));
                    let dev = e.dev.clone().unwrap_or_else(|| "—".into());
                    ui.label(RichText::new(format!("{dev:<6}")).monospace().color(pal().muted));
                    let hex = |v: &Vec<u8>| v.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
                    if !e.write.is_empty() {
                        ui.label(RichText::new(format!("W {}", hex(&e.write))).monospace().color(pal().amber));
                    }
                    if !e.read.is_empty() {
                        ui.label(RichText::new(format!("R {}", hex(&e.read))).monospace().color(accent()));
                    }
                    if !e.ok {
                        ui.label(RichText::new("NACK").monospace().color(red()));
                    }
                });
            }
        });
    }

    // ============================================================================================ projects window
    fn projects_window(&mut self, ctx: &egui::Context, sim: &mut Sim) {
        if !self.show_projects {
            self.saved.clear();
            self.saved_listed = false;
            self.confirm_delete = None;
            return;
        }
        let mut open = true;
        let mut chosen: Option<(String, bool)> = None;
        egui::Window::new(RichText::new("Guided projects").size(17.0).strong())
            .open(&mut open)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_size(vec2(780.0, 600.0))
            .min_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    code::EditMenu::edit_menu(ui.add(TextEdit::singleline(&mut self.project_filter).hint_text(format!("Search {} projects…  (try: servo, buzzer, button)", project::all().len())).desired_width(f32::INFINITY)));
                });
                let done = self.progress.len();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{done} of {} completed", project::all().len())).color(pal().muted));
                    let (r, _) = ui.allocate_exact_size(vec2(200.0, 8.0), Sense::hover());
                    ui.painter().rect_filled(r, 4.0, pal().bg3);
                    let frac = done as f32 / project::all().len() as f32;
                    ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * frac, r.height())), 4.0, accent());
                });
                ui.add_space(4.0);
                if !self.saved_listed {
                    // read the folder once when the window opens (not every frame)
                    self.saved = list_saved();
                    self.saved_listed = true;
                    let saved_dir = super::shell::saved_dir();
                    self.recent_outside = self.shell.prefs.recent.iter().filter(|r| crate::storage::exists(r) && r.parent().map(|d| !same_dir(d, &saved_dir)).unwrap_or(true)).take(5).cloned().collect();
                }
                let outside = self.recent_outside.clone();
                if !outside.is_empty() && self.project_filter.is_empty() {
                    ui.label(RichText::new("Recent files").size(15.0).strong().color(pal().blue));
                    for path in outside {
                        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(10)).inner_margin(Margin::symmetric(12, 6)).outer_margin(Margin::symmetric(0, 2)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&name).strong().color(pal().strong));
                                ui.add(egui::Label::new(RichText::new(path.parent().map(|d| d.display().to_string()).unwrap_or_default()).size(12.0).color(pal().faint)).truncate());
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_button(ui, "Open", accent(), pal().on_accent).clicked() {
                                        self.pending_load = Some(path.clone());
                                    }
                                });
                            });
                        });
                    }
                    ui.add_space(6.0);
                }
                if !self.saved.is_empty() && self.project_filter.is_empty() {
                    ui.label(RichText::new("My circuits").size(15.0).strong().color(pal().blue));
                    let mut remove = None;
                    for (name, path) in &self.saved {
                        egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(10)).inner_margin(Margin::symmetric(12, 6)).outer_margin(Margin::symmetric(0, 2)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(name).strong().color(pal().strong));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if self.confirm_delete.as_ref() == Some(path) {
                                        if ghost_button(ui, "Keep it").clicked() {
                                            self.confirm_delete = None;
                                        }
                                        if pill_button(ui, "Delete for good", red(), Color32::WHITE).clicked() {
                                            remove = Some(path.clone());
                                        }
                                        ui.label(RichText::new("Delete this circuit?").color(pal().amber));
                                    } else {
                                        if ghost_button(ui, "Delete…").clicked() {
                                            self.confirm_delete = Some(path.clone());
                                        }
                                        if ghost_button(ui, "Show in folder").on_hover_text(path.display().to_string()).clicked() {
                                            super::shell::reveal(path.parent().unwrap_or(path));
                                        }
                                        if pill_button(ui, "Open", accent(), pal().on_accent).clicked() {
                                            self.pending_load = Some(path.clone());
                                        }
                                    }
                                });
                            });
                        });
                    }
                    if let Some(p) = remove {
                        let _ = crate::storage::remove_file(&p);
                        self.shell.prefs.recent.retain(|r| r != &p);
                        super::prefs::save(&self.shell.prefs);
                        self.confirm_delete = None;
                        self.saved_listed = false;
                    }
                    ui.add_space(6.0);
                }
                let f = self.project_filter.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let show_all = self.settings.show_unsimulated;
                    let filtering = !f.is_empty();
                    let list: Vec<&project::Project> = project::all()
                        .iter()
                        .filter(|p| show_all || !p.uses_unsimulated())
                        .filter(|p| !filtering || p.title.to_lowercase().contains(&f) || p.summary.to_lowercase().contains(&f) || p.chapter.to_lowercase().contains(&f) || p.parts.iter().any(|x| x.to_lowercase().contains(&f)))
                        .collect();
                    let progress = &self.progress;
                    let current_id = sim.project.as_ref().map(|c| c.id.clone());
                    let mut card = |ui: &mut egui::Ui, p: &project::Project| {
                        let current = current_id.as_ref() == Some(&p.id);
                        egui::Frame::new().fill(if current { pal().accent_dim } else { pal().bg2 }).stroke(Stroke::new(1.0, if current { accent() } else { pal().line })).corner_radius(rad(10)).inner_margin(Margin::symmetric(12, 8)).outer_margin(Margin::symmetric(0, 2)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let done = progress.contains(&p.id);
                                ui.label(RichText::new(if done { "✓" } else { "○" }).size(17.0).color(if done { accent() } else { pal().faint }));
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 230.0).max(120.0));
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&p.title).strong().color(pal().strong));
                                        let lv = p.level.clamp(0, 3) as usize;
                                        ui.label(RichText::new("●".repeat(lv) + &"○".repeat(3 - lv)).size(9.0).color(pal().amber));
                                        if !p.pi {
                                            ui.label(RichText::new("no Pi").size(10.5).color(pal().amber));
                                        }
                                    });
                                    ui.add(egui::Label::new(RichText::new(&p.summary).size(12.5).color(pal().muted)).truncate());
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ghost_button(ui, "Let me build it").on_hover_text("Start from an empty canvas and follow the steps").clicked() {
                                        chosen = Some((p.id.clone(), false));
                                    }
                                    if pill_button(ui, "Show me", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).on_hover_text("Open the finished, working circuit").clicked() {
                                        chosen = Some((p.id.clone(), true));
                                    }
                                });
                            });
                        });
                    };
                    // a tree: Basic Electronics, and Starter Kit > chapters; collapsed unless searching
                    let open_if = if filtering { Some(true) } else { None };
                    let basics: Vec<&project::Project> = list.iter().copied().filter(|p| p.is_basics()).collect();
                    if !basics.is_empty() {
                        egui::CollapsingHeader::new(RichText::new(format!("Basic Electronics — no Raspberry Pi needed  ({})", basics.len())).size(15.0).strong().color(pal().amber)).id_salt("proj-basics").default_open(false).open(open_if).show(ui, |ui| {
                            for p in &basics {
                                card(ui, p);
                            }
                        });
                    }
                    let kit: Vec<&project::Project> = list.iter().copied().filter(|p| !p.is_basics()).collect();
                    if !kit.is_empty() {
                        egui::CollapsingHeader::new(RichText::new(format!("Starter Kit  ({})", kit.len())).size(15.0).strong().color(accent())).id_salt("proj-kit").default_open(false).open(open_if).show(ui, |ui| {
                            let mut i = 0;
                            while i < kit.len() {
                                let no = kit[i].chapter_no;
                                let j = (i..kit.len()).find(|&k| kit[k].chapter_no != no).unwrap_or(kit.len());
                                egui::CollapsingHeader::new(RichText::new(format!("{}. {}  ({})", no, kit[i].chapter, j - i)).strong().color(pal().strong)).id_salt(("proj-ch", no)).default_open(false).open(open_if).show(ui, |ui| {
                                    for p in &kit[i..j] {
                                        card(ui, p);
                                    }
                                });
                                i = j;
                            }
                        });
                    }
                });
            });
        if !open {
            self.show_projects = false;
        }
        if let Some((id, finished)) = chosen {
            if let Some(p) = project::find(&id) {
                self.pending_open = Some((p, finished));
            }
        }
    }
}
