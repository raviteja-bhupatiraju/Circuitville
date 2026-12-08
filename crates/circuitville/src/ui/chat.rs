//! The Assistant tab: chat transcript, proposals (Teach mode), provider settings.

use super::app::*;
use super::md;
use super::theme::*;
use crate::ai::{self, Line, Mode};
use crate::sim::Sim;
use egui::{vec2, Align, Color32, Layout, Margin, RichText, Stroke, TextEdit};
use std::sync::Arc;
use crate::platform::Mutex;

fn clear_key_editor_history(ctx: &egui::Context) {
    let id = egui::Id::unique("ai-api-key");
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        state.clear_undoer();
        egui::TextEdit::store_state(ctx, id, state);
    }
}

/// The searchable model list in the Assistant's settings: fetched from the provider in the background whenever the
/// provider, base URL or key changes, then filtered by whatever the user types in the Model box.
pub struct ModelPicker {
    /// what the current list was fetched for (provider | base URL | whether a key was set)
    fetched_for: String,
    state: Arc<Mutex<PickState>>,
    open: bool,
    pub free_only: bool,
    generation: Arc<std::sync::atomic::AtomicU64>,
    pending: Option<(String, crate::platform::time::Instant)>,
}

#[derive(Default)]
enum PickState {
    #[default]
    Idle,
    Loading,
    Ready(Vec<ai::ModelInfo>),
    Failed(String),
}

impl Default for ModelPicker {
    fn default() -> Self {
        // CIRCUITVILLE_MODELLIST (screenshot harness) starts with the list open
        ModelPicker { fetched_for: String::new(), state: Default::default(), open: std::env::var_os("CIRCUITVILLE_MODELLIST").is_some(), free_only: true, generation: Default::default(), pending: None }
    }
}

impl ModelPicker {
    fn ensure(&mut self, settings: &ai::Settings, key: &str, ctx: &egui::Context, force: bool) {
        let conf = ai::conf_for(settings, key);
        use std::hash::{Hash, Hasher};
        let mut fingerprint = std::collections::hash_map::DefaultHasher::new();
        conf.key.hash(&mut fingerprint);
        let want = format!("{}|{}|{}", settings.provider, conf.base_url, fingerprint.finish());
        if want == self.fetched_for && !force && self.pending.is_none() {
            return;
        }
        if !force {
            match &self.pending {
                Some((pending, since)) if pending == &want && since.elapsed() >= std::time::Duration::from_millis(350) => {}
                Some((pending, _)) if pending == &want => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    return;
                }
                _ => {
                    self.pending = Some((want.clone(), crate::platform::time::Instant::now()));
                    self.generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    ctx.request_repaint_after(std::time::Duration::from_millis(350));
                    return;
                }
            }
        }
        self.pending = None;
        self.fetched_for = want;
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = PickState::Loading;
        let generation = self.generation.clone();
        let current = generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let (st, settings, key) = (self.state.clone(), settings.clone(), key.to_string());
        #[cfg(not(target_arch = "wasm32"))]
        let ctx = ctx.clone();
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
        crate::platform::thread::spawn(move || {
            let r = ai::list_models(&settings, &key);
            if generation.load(std::sync::atomic::Ordering::SeqCst) != current { return; }
            *st.lock().unwrap_or_else(|e| e.into_inner()) = match r {
                Ok(v) => PickState::Ready(v),
                Err(e) => PickState::Failed(e),
            };
            #[cfg(not(target_arch = "wasm32"))]
            ctx.request_repaint();
        });
    }
}

impl CircuitvilleApp {
    pub fn assistant(&mut self, ui: &mut egui::Ui, _sim: &mut Sim) {
        let (busy, proposals) = {
            let c = self.chat.lock().unwrap_or_else(|e| e.into_inner());
            (c.busy, c.proposals.clone())
        };
        ui.horizontal(|ui| {
            for (m, l, tip) in [(Mode::Teach, "Teach", "Edits appear as proposals you Accept or Reject"), (Mode::Build, "Build", "Edits apply at once (undoable)"), (Mode::Auto, "Auto", "Applies edits and carries the task through: runs, reads errors, fixes")] {
                let sel = self.ai_settings.mode == m;
                if ui.add(egui::Button::new(RichText::new(l).strong().color(if sel { Color32::from_rgb(0x04, 0x1f, 0x16) } else { pal().muted })).fill(if sel { accent() } else { pal().bg2 }).stroke(Stroke::NONE).corner_radius(rad(12))).on_hover_text(tip).clicked() {
                    self.ai_settings.mode = m;
                    ai::save_settings(&self.ai_settings);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("⚙").size(16.0)).fill(if self.ai_show_settings { pal().bg3 } else { Color32::TRANSPARENT })).on_hover_text("Provider, model and API key").clicked() {
                    self.ai_show_settings = !self.ai_show_settings;
                }
                if ui.small_button("Clear").clicked() && !busy {
                    let mut c = self.chat.lock().unwrap_or_else(|e| e.into_inner());
                    c.lines.clear();
                    c.transcript.clear();
                    c.proposals.clear();
                }
            });
        });
        let preset = ai::preset(&self.ai_settings.provider);
        let has_key = !self.ai_key.is_empty() || (!preset.key_env.is_empty() && std::env::var(preset.key_env).is_ok()) || !preset.needs_key;
        if self.ai_show_settings || !has_key {
            super::theme::card_ui(ui, |ui| {
                ui.label(RichText::new("ASSISTANT SETTINGS").size(10.5).strong().color(pal().faint));
                let mut changed = false;
                #[cfg(target_arch = "wasm32")]
                ui.label("Your key stays in memory until you reload. Requests go to the selected endpoint. The endpoint must allow browser access (CORS).");
                egui::ComboBox::from_id_salt("ai_provider").selected_text(preset.label).width(ui.available_width() - 4.0).show_ui(ui, |ui| {
                    for p in ai::PRESETS {
                        if ui.selectable_label(self.ai_settings.provider == p.id, p.label).clicked() {
                            self.ai_show_settings = true;
                            self.ai_settings.provider = p.id.to_string();
                            self.ai_settings.model.clear();
                            self.ai_settings.base_url.clear();
                            // a key belongs to one provider: never carry it over to another
                            self.ai_key = if self.shell.prefs.remember_key { super::secrets::load(p.id).unwrap_or_default() } else { String::new() };
                            clear_key_editor_history(ui.ctx());
                            changed = true;
                        }
                    }
                });
                changed |= self.model_box(ui, preset);
                if preset.id == "custom" || !preset.needs_key || cfg!(target_arch = "wasm32") {
                    ui.label(RichText::new("Base URL").color(pal().muted).size(12.5));
                    let endpoint_changed = ui.add(TextEdit::singleline(&mut self.ai_settings.base_url).hint_text(preset.base_url).desired_width(f32::INFINITY)).changed();
                    changed |= endpoint_changed;
                    if endpoint_changed { self.ai_show_settings = true; }
                    // Never send an existing browser key to a newly edited endpoint.
                    if endpoint_changed && cfg!(target_arch = "wasm32") {
                        self.ai_key.clear();
                        clear_key_editor_history(ui.ctx());
                    }
                }
                if preset.needs_key || preset.id == "custom" {
                    let remember_ok = super::secrets::supported();
                    let note = if remember_ok && self.shell.prefs.remember_key { "API key (remembered, encrypted for your Windows account)" } else { "API key (kept in memory for this session only)" };
                    ui.label(RichText::new(note).color(pal().muted).size(12.5));
                    let r = super::code::EditMenu::edit_menu(ui.add(TextEdit::singleline(&mut self.ai_key).id(egui::Id::unique("ai-api-key")).password(true).hint_text(if preset.key_env.is_empty() { "key".to_string() } else { if cfg!(target_arch = "wasm32") { "Paste your API key".into() } else { format!("or set {}", preset.key_env) } }).desired_width(f32::INFINITY)));
                    if r.changed() { self.ai_show_settings = true; }
                    if remember_ok {
                        let mut rem = self.shell.prefs.remember_key;
                        if ui.checkbox(&mut rem, "Remember the key on this computer").on_hover_text("Stored encrypted with Windows DPAPI: only your Windows account can read it").changed() {
                            self.shell.prefs.remember_key = rem;
                            super::prefs::save(&self.shell.prefs);
                            if rem {
                                let _ = super::secrets::store(&self.ai_settings.provider, &self.ai_key);
                            } else {
                                super::secrets::forget(&self.ai_settings.provider);
                            }
                        }
                        if self.shell.prefs.remember_key && (r.lost_focus() || (r.changed() && self.ai_key.is_empty())) {
                            let _ = super::secrets::store(&self.ai_settings.provider, &self.ai_key);
                        }
                    }
                    if !preset.key_url.is_empty() {
                        ui.hyperlink_to("Get a key", preset.key_url);
                    }
                }
                if changed {
                    ai::save_settings(&self.ai_settings);
                }
            });
            ui.add_space(6.0);
        }
        // transcript
        let avail = ui.available_height() - 118.0;
        egui::ScrollArea::vertical().max_height(avail.max(80.0)).auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            // a long conversation shows its most recent part (everything stays in the transcript sent to the model)
            const SHOW: usize = 80;
            let (lines, hidden) = {
                let c = self.chat.lock().unwrap_or_else(|e| e.into_inner());
                let skip = c.lines.len().saturating_sub(SHOW);
                (c.lines[skip..].to_vec(), skip)
            };
            if hidden > 0 {
                ui.label(RichText::new(format!("{hidden} earlier messages are not shown")).size(12.0).color(pal().faint));
            }
            if lines.is_empty() {
                ui.add_space(6.0);
                let offline = ai::conf_for(&self.ai_settings, &self.ai_key).key.is_empty() && ai::preset(&self.ai_settings.provider).needs_key;
                ui.label(RichText::new(if offline { "Ask me about your circuit" } else { "Ask me to build or fix something" }).size(16.0).strong().color(pal().strong));
                ui.label(RichText::new(if offline { "No AI key is set, so I answer from what Circuitville knows: I can explain problems, ideas and parts. Add a key with the gear button to build circuits by chat. Try one:" } else { "I can add parts, wire them, write the Python, and explain problems. Try one:" }).color(pal().muted).size(13.0));
                let ideas: [&str; 4] = if offline { ["What is wrong with my circuit?", "What is voltage?", "Why does an LED need a resistor?", "What does a servo do?"] } else { ["Add a button that turns on the LED", "Why is my circuit showing a problem?", "Make an LED fade in and out with PWM", "Build a traffic light with three LEDs"] };
                for s in ideas {
                    if ui.add(egui::Button::new(RichText::new(s).color(pal().text)).fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(10)).min_size(vec2(ui.available_width(), 28.0))).clicked() {
                        self.ai_input = s.to_string();
                    }
                }
            }
            for l in &lines {
                match l {
                    Line::User(t) => {
                        ui.with_layout(Layout::top_down(Align::Max), |ui| {
                            egui::Frame::new().fill(pal().accent_dim).corner_radius(rad(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                                ui.set_max_width(ui.available_width() * 0.85);
                                ui.label(RichText::new(t).color(pal().strong));
                            });
                        });
                    }
                    Line::Assistant(t) => {
                        egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            md::render(ui, t);
                        });
                    }
                    Line::Note(t) => {
                        ui.label(RichText::new(format!("✎  {t}")).color(pal().muted).size(12.5));
                    }
                    Line::Error(t) => {
                        egui::Frame::new().fill(Color32::from_rgb(0x2a, 0x15, 0x1a)).stroke(Stroke::new(1.0, alpha(red(), 0.4))).corner_radius(rad(10)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(t).color(red()));
                        });
                    }
                }
                ui.add_space(4.0);
            }
            if busy {
                ui.label(RichText::new("● thinking…").color(accent()));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
            }
        });
        if !proposals.is_empty() {
            super::theme::card_ui(ui, |ui| {
                ui.label(RichText::new(format!("{} proposed change{}", proposals.len(), if proposals.len() > 1 { "s" } else { "" })).strong().color(pal().amber));
                ui.horizontal(|ui| {
                    if pill_button(ui, "Accept", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                        self.accept_request = true;
                    }
                    if ghost_button(ui, "Reject").clicked() {
                        self.chat.lock().unwrap_or_else(|e| e.into_inner()).proposals.clear();
                    }
                });
            });
        }
        // input
        let mut send = false;
        ui.add_space(2.0);
        let r = super::code::EditMenu::edit_menu(ui.add(TextEdit::multiline(&mut self.ai_input).desired_rows(3).lock_focus(true).hint_text("Ask the assistant…  (Ctrl+Enter to send)").desired_width(f32::INFINITY)));
        if r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)) {
            send = true;
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy && !self.ai_input.trim().is_empty(), egui::Button::new(RichText::new("Send").strong()).fill(accent()).corner_radius(rad(14))).clicked() {
                send = true;
            }
            if busy && ghost_button(ui, "Stop").clicked() {
                self.chat.lock().unwrap_or_else(|e| e.into_inner()).cancel = true;
            }
        });
        if send && !busy && !self.ai_input.trim().is_empty() {
            let text = std::mem::take(&mut self.ai_input);
            let (arc, chat, st, key) = (self.host.clone(), self.chat.clone(), self.ai_settings.clone(), self.ai_key.clone());
            ai::start_agent(arc, chat, st, key, text);
        }
    }

    /// The Model box: type to search the provider's models, click one to choose it (or type any name by hand).
    /// Returns true when the chosen model changed.
    fn model_box(&mut self, ui: &mut egui::Ui, preset: &ai::Preset) -> bool {
        let mut changed = false;
        let key_now = self.ai_key.clone();
        self.model_picker.ensure(&self.ai_settings, &key_now, ui.ctx(), false);
        let openrouter = preset.id == "openrouter";
        ui.horizontal(|ui| {
            ui.label(RichText::new("Model").color(pal().muted).size(12.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("↻").on_hover_text("Fetch the list of models again").clicked() {
                    self.model_picker.ensure(&self.ai_settings, &key_now, ui.ctx(), true);
                }
                if openrouter {
                    ui.checkbox(&mut self.model_picker.free_only, RichText::new("Free models only").size(12.0));
                }
            });
        });
        let r = ui.add(TextEdit::singleline(&mut self.ai_settings.model).hint_text(format!("{}   (type to search)", preset.model)).desired_width(f32::INFINITY));
        changed |= r.changed();
        if r.gained_focus() || r.changed() {
            self.model_picker.open = true;
        }
        if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.model_picker.open = false;
        }
        let state = self.model_picker.state.clone();
        let st = state.lock().unwrap_or_else(|e| e.into_inner());
        match &*st {
            PickState::Idle => {}
            PickState::Loading => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                ui.label(RichText::new("Loading the list of models…").size(11.5).color(pal().faint));
            }
            PickState::Failed(e) => {
                ui.label(RichText::new(format!("Could not load the model list ({e}). You can still type a model name.")).size(11.5).color(pal().faint));
            }
            PickState::Ready(all) => {
                // a box holding exactly one model's name lists everything (to switch models); otherwise it is a search
                let exact = all.iter().any(|m| m.id == self.ai_settings.model);
                let query = if exact { "" } else { self.ai_settings.model.as_str() };
                let shown = ai::filter_models(all, query, self.model_picker.free_only && openrouter);
                let knows_tools = all.iter().any(|m| m.tools.is_some());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} of {} models{}", shown.len(), all.len(), if knows_tools { " (only those that can build circuits)" } else { "" })).size(11.5).color(pal().faint));
                    if !self.model_picker.open && ui.small_button("Show list ▾").clicked() {
                        self.model_picker.open = true;
                    }
                });
                if self.model_picker.open {
                    let mut pick: Option<String> = None;
                    egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(8)).inner_margin(Margin::same(4)).show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("model_list").max_height(190.0).auto_shrink([false, true]).show(ui, |ui| {
                            if shown.is_empty() {
                                let tip = if openrouter && self.model_picker.free_only { "No model matches. Try fewer letters, or untick \"Free models only\"." } else { "No model matches. Try fewer letters." };
                                ui.label(RichText::new(tip).size(12.0).color(pal().muted));
                            }
                            for m in shown.iter().take(300) {
                                let sel = m.id == self.ai_settings.model;
                                // a whole-width row: the name on the left, a "free" tag on the right, highlighted on hover
                                let (rect, b) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::click());
                                if b.hovered() || sel {
                                    ui.painter().rect_filled(rect, 4.0, if sel { pal().accent_dim } else { pal().bg3 });
                                }
                                // long names end in "…" instead of running under the "free" tag (the tooltip has the rest)
                                let colour = if sel { pal().strong } else { pal().text };
                                let mut job = egui::text::LayoutJob::simple_singleline(m.id.clone(), egui::FontId::proportional(12.5), colour);
                                job.wrap = egui::text::TextWrapping { max_width: (rect.width() - if m.free { 44.0 } else { 12.0 }).max(20.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                                let galley = ui.painter().layout_job(job);
                                ui.painter().galley(rect.left_center() + vec2(6.0, -galley.size().y / 2.0), galley, colour);
                                if m.free {
                                    ui.painter().text(rect.right_center() - vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, "free", egui::FontId::proportional(10.5), accent());
                                }
                                let b = b.on_hover_cursor(egui::CursorIcon::PointingHand);
                                let b = if m.name != m.id { b.on_hover_text(format!("{}\n{}", m.name, m.id)) } else { b.on_hover_text(&m.id) };
                                if b.clicked() {
                                    pick = Some(m.id.clone());
                                }
                            }
                        });
                        if ui.small_button("Close list").clicked() {
                            self.model_picker.open = false;
                        }
                    });
                    if let Some(id) = pick {
                        self.ai_settings.model = id;
                        self.model_picker.open = false;
                        changed = true;
                    }
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod key_history_tests {
    use super::*;
    #[test]
    fn changing_credential_scope_cannot_restore_the_previous_key_with_undo() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("ai-api-key");
        let cursor = egui::text::CCursorRange::one(egui::text::CCursor::new(0));
        let mut state = egui::text_edit::TextEditState::default();
        let mut undoer = state.undoer();
        undoer.add_undo(&(cursor, "previous-provider-secret".to_string()));
        state.set_undoer(undoer);
        state.store(&ctx, id);
        let cleared = (cursor, String::new());
        assert!(egui::TextEdit::load_state(&ctx, id).unwrap().undoer().has_undo(&cleared));
        clear_key_editor_history(&ctx);
        assert!(egui::TextEdit::load_state(&ctx, id).unwrap().undoer().undo(&cleared).is_none());
    }
}
