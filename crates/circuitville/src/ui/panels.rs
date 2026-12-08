//! Side docks: parts palette (left), inspector / lesson / docs (right).

use super::app::*;
use super::dock::Panel;
use super::draw::{self, fmt_ohms};
use super::md::{self, MdAction};
use super::theme::*;
use crate::catalog::{self, PartDef, CATEGORY_ORDER};
use crate::parts::{is_simulated, V};
use crate::sim::Sim;
use egui::{pos2, vec2, Align, Align2, Color32, FontId, Layout, Margin, RichText, Sense, Stroke, TextEdit};
use serde_json::json;

fn matches(def: &PartDef, tokens: &[String]) -> bool {
    let hay = format!("{} {} {} {} {}", def.title, def.keywords.join(" "), def.category, def.summary, def.ty).to_lowercase();
    tokens.iter().all(|t| hay.contains(t))
}

fn allowed(rule: &Option<crate::quest::Palette>, d: &PartDef) -> bool {
    match rule {
        None => true,
        Some(r) => r.allow.iter().any(|a| *a == d.ty) || r.categories.iter().any(|c| *c == d.category),
    }
}

fn unit_for(key: &str) -> &'static str {
    match key {
        "ohms" => " Ω",
        "volts" | "max_v" | "vz" => " V",
        "uf" => " µF",
        "max_ma" => " mA",
        "henries" => " H",
        "watts" => " W",
        "threshold" => " %",
        "r25" => " Ω",
        _ => "",
    }
}

/// One undo step per edit of a field (typing a name, dragging a value), not one per keystroke or drag frame: the
/// checkpoint is taken at the first change, and the field is "armed" until it loses focus or the drag ends.
fn undo_point(ui: &egui::Ui, sim: &mut Sim, r: &egui::Response) {
    let key = egui::Id::unique("inspector-undo-armed");
    let armed: Option<egui::Id> = ui.data(|d| d.get_temp(key));
    if r.changed() && armed != Some(r.id) {
        sim.checkpoint();
        ui.data_mut(|d| d.insert_temp(key, r.id));
    }
    if (r.lost_focus() || r.drag_stopped()) && armed == Some(r.id) {
        ui.data_mut(|d| d.remove::<egui::Id>(key));
    }
}

/// Parse a typed part value. Resistances accept what is printed on parts and schematics: `4.7k`, `4k7`, `2R2`,
/// `1M`, `470 Ω`, `10 kohm`; other values accept a plain number with their unit and an optional `k` / `M`.
/// A comma works as the decimal separator too (`4,7k`).
pub fn parse_value(key: &str, text: &str) -> Option<f64> {
    let mut t: String = text.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let lower = t.to_lowercase();
    // strip a trailing unit
    for unit in ["ohms", "ohm", "Ω", "ω", "µf", "uf", "ma", "hz", "v", "w", "h", "%", "f", "a"] {
        if lower.ends_with(unit) && lower.len() > unit.len() {
            let keep = t.chars().count() - unit.chars().count();
            t = t.chars().take(keep).collect();
            break;
        }
    }
    if !t.contains('.') {
        // "10,000" is ten thousand (a thousands separator: a comma and exactly three digits); "4,7k" is 4.7k
        let thousands = t.split(',').count() > 1 && t.split(',').skip(1).all(|g| g.len() == 3 && g.chars().all(|c| c.is_ascii_digit()));
        t = if thousands { t.replace(',', "") } else { t.replace(',', ".") };
    } else {
        t = t.replace(',', "");
    }
    let ohms = key == "ohms" || key == "r25";
    let mult = |c: char| -> Option<f64> {
        match c {
            'R' | 'r' if ohms => Some(1.0),
            'k' | 'K' => Some(1e3),
            'M' => Some(1e6),
            'G' if ohms => Some(1e9),
            'm' if ohms => Some(1e-3),
            _ => None,
        }
    };
    if t.is_empty() {
        return None;
    }
    // a multiplier letter, either at the end (4.7k) or in place of the decimal point (4k7, 2R2)
    if let Some((pos, c)) = t.char_indices().find(|(_, c)| !c.is_ascii_digit() && *c != '.' && *c != '-' && *c != '+' && *c != 'e' && *c != 'E') {
        let m = mult(c)?;
        let (a, b) = (&t[..pos], &t[pos + c.len_utf8()..]);
        if b.is_empty() {
            return a.parse::<f64>().ok().map(|x| x * m).filter(|x| x.is_finite());
        }
        if a.contains('.') || b.contains('.') || !b.chars().all(|c| c.is_ascii_digit()) || a.is_empty() {
            return None;
        }
        return format!("{a}.{b}").parse::<f64>().ok().map(|x| x * m).filter(|x| x.is_finite());
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

#[cfg(test)]
mod tests {
    use super::parse_value;
    #[test]
    fn parses_part_values() {
        let p = |t| parse_value("ohms", t);
        assert_eq!(p("4.7k"), Some(4700.0));
        assert_eq!(p("4.7 kΩ"), Some(4700.0));
        assert_eq!(p("4k7"), Some(4700.0));
        assert_eq!(p("2R2"), Some(2.2));
        assert_eq!(p("470"), Some(470.0));
        assert_eq!(p("470 Ω"), Some(470.0));
        assert_eq!(p("1M"), Some(1e6));
        assert_eq!(p("1.5 MΩ"), Some(1.5e6));
        assert_eq!(p("10kohm"), Some(1e4));
        assert_eq!(p("4,7k"), Some(4700.0));
        assert_eq!(p("10,000"), Some(10000.0));
        assert_eq!(p("1,000,000 Ω"), Some(1e6));
        assert_eq!(p("2,2"), Some(2.2));
        assert_eq!(p("abc"), None);
        assert_eq!(p(""), None);
        assert_eq!(parse_value("volts", "3.3 V"), Some(3.3));
        assert_eq!(parse_value("uf", "100 µF"), Some(100.0));
        assert_eq!(parse_value("max_ma", "20 mA"), Some(20.0));
        assert_eq!(parse_value("threshold", "50 %"), Some(50.0));
    }
}

pub fn thumb(ui: &mut egui::Ui, def: &PartDef, size: egui::Vec2) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, rad(8), Color32::from_rgb(0x0d, 0x12, 0x19));
    let inner = r.shrink(4.0);
    if def.ty == "rpi" {
        let b = egui::Rect::from_center_size(inner.center(), vec2(inner.height() * 0.7, inner.height()));
        ui.painter().rect_filled(b, rad(3), Color32::from_rgb(0x12, 0x7a, 0x58));
        ui.painter().rect_filled(egui::Rect::from_center_size(b.center(), vec2(b.width() * 0.3, b.height() * 0.8)), rad(1), Color32::from_rgb(0x14, 0x16, 0x1b));
    } else if let Some(img) = draw::svg_image(&def.ty) {
        let aspect = def.size[0] / def.size[1];
        let (w, h) = if aspect > inner.width() / inner.height() { (inner.width(), inner.width() / aspect) } else { (inner.height() * aspect, inner.height()) };
        img.paint_at(ui, egui::Rect::from_center_size(inner.center(), vec2(w, h)));
    } else {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "▣", FontId::proportional(16.0), pal().faint);
    }
}

impl CircuitvilleApp {
    pub fn show_doc(&mut self, path: &str) {
        self.doc_goto(Some(path.to_string()));
        self.dock.focus(Panel::Docs);
    }

    /// Navigate to a page (`None` = the contents list), recording history like a browser: new visits clear Forward.
    fn doc_goto(&mut self, target: Option<String>) {
        if self.doc_path == target {
            return;
        }
        self.doc_back.push(self.doc_path.take());
        self.doc_fwd.clear();
        self.doc_path = target;
    }

    pub fn parts_body(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        {
            super::code::EditMenu::edit_menu(ui.add(TextEdit::singleline(&mut self.palette_filter).hint_text("Search: light, press, sound…").desired_width(f32::INFINITY)));
            ui.add_space(4.0);
            // one-shot override for every category header in this frame
            let mut force_open: Option<bool> = None;
            ui.horizontal(|ui| {
                if ghost_button(ui, "Collapse all").clicked() {
                    force_open = Some(false);
                }
                if ghost_button(ui, "Expand all").clicked() {
                    force_open = Some(true);
                }
            });
            ui.add_space(2.0);
            let tokens: Vec<String> = self.palette_filter.to_lowercase().split_whitespace().map(|s| s.to_string()).collect();
            let mut add: Option<String> = None;
            let mut toggle_unsim = false;
            let palette_rule = self.quest.as_ref().and_then(|q| q.level.start.palette.clone());
            if palette_rule.is_some() {
                let none = palette_rule.as_ref().map(|r| r.allow.is_empty() && r.categories.is_empty()).unwrap_or(false);
                ui.label(RichText::new(if none { "Quest: no new parts here. Use the ones on the canvas!" } else { "Quest: only the parts this level needs are shown." }).size(12.0).color(pal().amber));
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let cat = catalog::catalog();
                let mut cats: Vec<&str> = CATEGORY_ORDER.to_vec();
                for p in cat.parts.values() {
                    if !cats.contains(&p.category.as_str()) {
                        cats.push(&p.category);
                    }
                }
                let searching = !tokens.is_empty();
                let show_all = self.settings.show_unsimulated;
                let hidden = cat.parts.values().filter(|p| !is_simulated(p) && allowed(&palette_rule, p) && (!searching || matches(p, &tokens))).count();
                for c in cats {
                    let mut items: Vec<&PartDef> = cat.parts.values().filter(|p| p.category == c && (!searching || matches(p, &tokens)) && allowed(&palette_rule, p) && (show_all || is_simulated(p))).collect();
                    if items.is_empty() {
                        continue;
                    }
                    items.sort_by(|a, b| a.title.cmp(&b.title));
                    let header = format!("{c}   {}", items.len());
                    egui::CollapsingHeader::new(RichText::new(header).strong().color(pal().muted)).default_open(searching || matches!(c, "Board" | "Passive" | "Output" | "Input" | "Power" | "Measure")).id_salt(("cat", c, searching)).open(force_open).show(ui, |ui| {
                        for def in items {
                            let id = egui::Id::unique(("pal", &def.ty));
                            let r = ui.dnd_drag_source(id, def.ty.clone(), |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    thumb(ui, def, vec2(58.0, 36.0));
                                    ui.vertical(|ui| {
                                        ui.add(egui::Label::new(RichText::new(&def.title).size(13.0).color(pal().text)).truncate());
                                        let sim_tag = if is_simulated(def) { "" } else { "view only" };
                                        ui.label(RichText::new(if sim_tag.is_empty() { def.category.clone() } else { format!("{} · {}", def.category, sim_tag) }).size(11.0).color(if sim_tag.is_empty() { pal().faint } else { Color32::from_rgb(0x9a, 0x7a, 0x3a) }));
                                    });
                                });
                            });
                            let resp = r.response;
                            if resp.hovered() {
                                ui.painter().rect_stroke(resp.rect.expand(2.0), rad(8), Stroke::new(1.0, alpha(accent(), 0.5)), egui::StrokeKind::Outside);
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            let resp = resp.on_hover_ui(|ui| {
                                ui.set_max_width(260.0);
                                ui.label(RichText::new(&def.title).strong());
                                ui.label(RichText::new(&def.summary).color(pal().muted).size(12.5));
                                ui.label(RichText::new("Drag onto the canvas, or click to add").color(pal().faint).size(11.5));
                            });
                            if resp.clicked() {
                                add = Some(def.ty.clone());
                            }
                            ui.add_space(2.0);
                        }
                    });
                }
                if hidden > 0 && !show_all {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("{hidden} parts are hidden because they are not simulated yet (they would not do anything).")).size(11.5).color(pal().faint));
                    if ui.link(RichText::new("Show them anyway").size(11.5)).clicked() {
                        toggle_unsim = true;
                    }
                } else if show_all {
                    ui.add_space(8.0);
                    if ui.link(RichText::new("Hide parts that are not simulated").size(11.5)).clicked() {
                        toggle_unsim = true;
                    }
                }
            });
            if toggle_unsim {
                self.settings.show_unsimulated = !self.settings.show_unsimulated;
                crate::settings::save(&self.settings);
            }
            if let Some(ty) = add {
                let rect = self.canvas.last_rect;
                let c = self.canvas.center_world(rect);
                let def = catalog::part(&ty);
                let (w, h) = def.map(|d| (d.size[0], d.size[1])).unwrap_or((80.0, 40.0));
                let (mut x, mut y) = (((c.x - w / 2.0) / 20.0).round() * 20.0, ((c.y - h / 2.0) / 20.0).round() * 20.0);
                for _ in 0..40 {
                    let me = egui::Rect::from_min_size(pos2(x, y), vec2(w, h)).expand(10.0);
                    if sim.circuit.components.values().any(|o| draw::comp_rect_world(o).intersects(me)) {
                        x += 40.0;
                        y += 20.0;
                    } else {
                        break;
                    }
                }
                let id = sim.edit(|c| c.add_component(&ty, x, y, None, None, None));
                self.canvas.selected = id;
                self.dock.focus(Panel::Inspector);
            }
        }
    }


    pub fn inspector(&mut self, ui: &mut egui::Ui, sim: &mut Sim, _t: f64) {
        let Some(id) = self.canvas.selected.clone().filter(|i| sim.circuit.components.contains_key(i)) else {
            ui.add_space(8.0);
            ui.label(RichText::new("Nothing selected").size(16.0).strong().color(pal().strong));
            ui.label(RichText::new("Click a part on the canvas to see its live values, change its settings and move its sliders.").color(pal().muted));
            ui.add_space(10.0);
            for tip in ["Drag from a dot (port) to another dot to wire things up.", "Right-click a wire or part for more options.", "Press and hold a button on the canvas to press it.", "Shift+drag selects several parts; Ctrl+C / Ctrl+V copies them.", "Scroll to zoom, drag the background to pan. F fits everything."] {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("•").color(accent()));
                    ui.label(RichText::new(tip).color(pal().muted).size(13.0));
                });
            }
            return;
        };
        let comp = sim.circuit.components[&id].clone();
        let Some(def) = catalog::part(&comp.ty).cloned().or_else(|| if comp.ty == "rpi" { catalog::part("rpi").cloned() } else { None }) else { return };
        // header
        ui.horizontal(|ui| {
            thumb(ui, &def, vec2(64.0, 40.0));
            ui.vertical(|ui| {
                let mut name = comp.name.clone();
                let r = ui.add(TextEdit::singleline(&mut name).desired_width(120.0).font(FontId::proportional(16.0)));
                undo_point(ui, sim, &r);
                if r.changed() {
                    sim.edit_live(|c| {
                        if let Some(x) = c.components.get_mut(&id) {
                            x.name = name;
                        }
                    });
                }
                ui.label(RichText::new(&def.title).color(pal().muted).size(12.5));
            });
        });
        ui.add_space(4.0);
        ui.label(RichText::new(&def.summary).color(Color32::from_rgb(0xb9, 0xc6, 0xda)).size(13.0));
        if !is_simulated(&def) {
            ui.add_space(4.0);
            ui.label(RichText::new("ℹ  This part is drawn and can be wired, but its behaviour is not simulated in the Rust port yet.").color(pal().amber).size(12.5));
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // live card
            if let Some(live) = sim.eval.as_ref().and_then(|e| e.comps.get(&id)) {
                let live = live.clone();
                if !live.label.is_empty() || live.current_ma.abs() > 0.001 || !live.vals.is_empty() {
                    theme::card_ui(ui, |ui| {
                        ui.label(RichText::new("LIVE").size(10.5).strong().color(pal().faint));
                        if !live.label.is_empty() {
                            ui.label(RichText::new(&live.label).size(19.0).strong().color(if live.burnt { red() } else if live.lit { accent() } else { pal().strong }));
                        }
                        if live.brightness > 0.0 || live.lit {
                            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, pal().bg3);
                            ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * live.brightness as f32, r.height())), 3.0, live.color.map(rgb3).unwrap_or(accent()));
                        }
                        egui::Grid::new("live_grid").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
                            if live.current_ma.abs() > 0.001 {
                                ui.label(RichText::new("current").color(pal().muted).size(12.5));
                                ui.label(RichText::new(format!("{:+.2} mA", live.current_ma)).monospace());
                                ui.end_row();
                            }
                            for (k, v) in &live.vals {
                                if matches!(*k, "closed" | "powered") && matches!(v, V::B(_)) && live.vals.len() > 3 {
                                    continue;
                                }
                                ui.label(RichText::new(k.replace('_', " ")).color(pal().muted).size(12.5));
                                let s = match v {
                                    V::F(x) => if x.abs() >= 1000.0 { format!("{x:.0}") } else { format!("{x:.3}").trim_end_matches('0').trim_end_matches('.').to_string() },
                                    V::B(b) => if *b { "yes".into() } else { "no".into() },
                                    V::S(s) => s.clone(),
                                };
                                ui.label(RichText::new(s).monospace());
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
            }
            if comp.ty == "rpi" {
                ui.label(RichText::new("See the GPIO pins tab at the bottom for live pin state.").color(pal().muted).size(13.0));
            }
            // interaction
            if let Some(kind) = def.interactive.clone() {
                let key = sim.on_key(&id).unwrap_or_default();
                theme::card_ui(ui, |ui| {
                    ui.label(RichText::new("INTERACT").size(10.5).strong().color(pal().faint));
                    if kind == "momentary" {
                        let b = ui.add(egui::Button::new(RichText::new("Press and hold").strong()).min_size(vec2(ui.available_width(), 34.0)).corner_radius(rad(10)));
                        let down = b.is_pointer_button_down_on();
                        let cur = sim.state_of(&id, &key) != 0.0;
                        if down != cur {
                            sim.set_state(&id, &key, down as u8 as f64);
                        }
                    } else {
                        let mut on = sim.state_of(&id, &key) != 0.0;
                        if ui.checkbox(&mut on, RichText::new(def.toggle_key.replace('_', " ")).strong()).changed() {
                            sim.set_state(&id, &key, on as u8 as f64);
                        }
                    }
                });
                ui.add_space(8.0);
            }
            // sliders
            let sliders: Vec<_> = def.controls.iter().filter(|c| c.kind.is_none()).cloned().collect();
            let grids: Vec<_> = def.controls.iter().filter(|c| c.kind.as_deref() == Some("grid")).cloned().collect();
            if !sliders.is_empty() || !def.actions.is_empty() || !grids.is_empty() {
                theme::card_ui(ui, |ui| {
                    ui.label(RichText::new("SIMULATE THE WORLD").size(10.5).strong().color(pal().faint));
                    for c in &sliders {
                        let mut v = if sim.comp_state.get(&id).map(|s| s.contains_key(&c.key)).unwrap_or(false) { sim.state_of(&id, &c.key) } else { c.default };
                        ui.label(RichText::new(&c.label).color(Color32::from_rgb(0xc9, 0xd7, 0xea)).size(13.0));
                        let sl = egui::Slider::new(&mut v, c.min..=c.max).suffix(format!(" {}", c.unit)).step_by(c.step.max(0.0)).trailing_fill(true);
                        if ui.add_sized([ui.available_width(), 22.0], sl).changed() {
                            sim.set_state(&id, &c.key, v);
                        }
                    }
                    for g in &grids {
                        let labels = g.labels.clone().unwrap_or_default();
                        let cols = g.cols.unwrap_or(4).max(1);
                        let cur = if sim.comp_state.get(&id).map(|s| s.contains_key(&g.key)).unwrap_or(false) { sim.state_of(&id, &g.key) as i32 } else { -1 };
                        ui.label(RichText::new(&g.label).color(Color32::from_rgb(0xc9, 0xd7, 0xea)).size(13.0));
                        egui::Grid::new(("grid", &g.key)).spacing([4.0, 4.0]).show(ui, |ui| {
                            for (i, l) in labels.iter().enumerate() {
                                let b = egui::Button::new(RichText::new(l).strong()).min_size(vec2(36.0, 30.0)).fill(if cur == i as i32 { pal().accent_dim } else { pal().bg3 }).stroke(Stroke::new(1.0, if cur == i as i32 { accent() } else { pal().line }));
                                let r = ui.add(b);
                                if r.is_pointer_button_down_on() && cur != i as i32 {
                                    sim.set_state(&id, &g.key, i as f64);
                                } else if !r.is_pointer_button_down_on() && cur == i as i32 && r.hovered() {
                                    sim.set_state(&id, &g.key, -1.0);
                                }
                                if (i + 1) % cols == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    }
                    if !def.actions.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for a in &def.actions {
                                if ui.button(&a.label).clicked() {
                                    sim.do_action(&id, &a.name);
                                }
                            }
                        });
                    }
                });
                ui.add_space(8.0);
            }
            // parameters
            if !def.params.is_empty() {
                theme::card_ui(ui, |ui| {
                    ui.label(RichText::new("SETTINGS").size(10.5).strong().color(pal().faint));
                    let keys: Vec<String> = def.params.keys().cloned().collect();
                    for k in keys {
                        let cur = comp.params.get(&k).cloned().unwrap_or(json!(0));
                        let help = def.param_help.get(&k).cloned().unwrap_or_default();
                        if let Some(opts) = def.param_options.get(&k) {
                            let cur_s = cur.as_str().unwrap_or("").to_string();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k.replace('_', " ")).color(pal().muted));
                                egui::ComboBox::from_id_salt(("opt", &id, &k)).selected_text(&cur_s).show_ui(ui, |ui| {
                                    for o in opts {
                                        if ui.selectable_label(&cur_s == o, o).clicked() {
                                            let (kk, oo) = (k.clone(), o.clone());
                                            sim.edit(|c| {
                                                if let Some(x) = c.components.get_mut(&id) {
                                                    x.params.insert(kk, json!(oo));
                                                }
                                            });
                                        }
                                    }
                                });
                            });
                        } else if cur.is_number() {
                            let mut v = cur.as_f64().unwrap_or(0.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k.replace('_', " ")).color(pal().muted));
                                let speed = (v.abs() * 0.01).max(0.01);
                                let dv = egui::DragValue::new(&mut v).speed(speed).custom_formatter(|n, _| if k == "ohms" || k == "r25" { fmt_ohms(n) } else { format!("{}{}", (n * 1000.0).round() / 1000.0, unit_for(&k)) }).custom_parser(|t| parse_value(&k, t)).range(0.0..=f64::MAX);
                                let r = ui.add(dv);
                                undo_point(ui, sim, &r);
                                if r.changed() {
                                    let nv = if v.fract() == 0.0 && v.abs() < 1e15 { json!(v as i64) } else { json!(v) };
                                    let kk = k.clone();
                                    sim.edit_live(|c| {
                                        if let Some(x) = c.components.get_mut(&id) {
                                            x.params.insert(kk, nv);
                                        }
                                    });
                                }
                            });
                            if comp.ty == "resistor" && k == "ohms" {
                                ui.horizontal_wrapped(|ui| {
                                    for o in [100.0, 220.0, 330.0, 470.0, 1000.0, 4700.0, 10000.0, 47000.0] {
                                        let sel = (v - o).abs() < 0.5;
                                        if ui.add(egui::Button::new(RichText::new(fmt_ohms(o)).size(11.5).color(if sel { accent() } else { pal().muted })).fill(if sel { pal().accent_dim } else { pal().bg3 }).corner_radius(rad(10)).min_size(vec2(0.0, 20.0))).clicked() {
                                            sim.edit(|c| {
                                                if let Some(x) = c.components.get_mut(&id) {
                                                    x.params.insert("ohms".into(), json!(o as i64));
                                                }
                                            });
                                        }
                                    }
                                });
                            }
                        } else if let Some(s) = cur.as_str() {
                            let mut s = s.to_string();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(k.replace('_', " ")).color(pal().muted));
                                let r = ui.add(TextEdit::singleline(&mut s).desired_width(120.0));
                                undo_point(ui, sim, &r);
                                if r.changed() {
                                    let kk = k.clone();
                                    sim.edit_live(|c| {
                                        if let Some(x) = c.components.get_mut(&id) {
                                            x.params.insert(kk, json!(s));
                                        }
                                    });
                                }
                            });
                        }
                        if !help.is_empty() {
                            ui.label(RichText::new(help).size(11.5).color(pal().faint));
                        }
                        ui.add_space(2.0);
                    }
                });
                ui.add_space(8.0);
            }
            // actions
            ui.horizontal_wrapped(|ui| {
                if comp.ty != "rpi" && ui.button("Mirror").clicked() {
                    sim.edit(|c| {
                        if let Some(x) = c.components.get_mut(&id) {
                            x.flip = !x.flip;
                        }
                    });
                }
                if comp.ty != "rpi" && ui.button("Duplicate").clicked() {
                    self.canvas.duplicate(sim, &id);
                }
                if ui.add(egui::Button::new(RichText::new("✕  Delete").color(red()))).clicked() {
                    self.canvas.delete_selection(sim);
                }
                if catalog::doc(&format!("components/{}", comp.ty)).is_some() && ui.button("Part page").clicked() {
                    self.show_doc(&format!("components/{}", comp.ty));
                }
            });
        });
    }

    // ============================================================================================ lesson
    pub fn lesson(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        let Some(p) = sim.project.clone() else {
            ui.label("Open a project from Projects ▾.");
            return;
        };
        ui.label(RichText::new(&p.title).size(18.0).strong().color(pal().strong));
        ui.label(RichText::new(&p.summary).color(pal().muted));
        let done = sim.step_done.iter().filter(|d| **d).count();
        let total = p.steps.len().max(1);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 70.0, 8.0), Sense::hover());
            ui.painter().rect_filled(r, 4.0, pal().bg3);
            ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * done as f32 / total as f32, r.height())), 4.0, accent());
            ui.label(RichText::new(format!("{done}/{}", p.steps.len())).monospace().color(pal().muted));
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if p.pi && p.script.is_empty() == false || !p.pi {
                if pill_button(ui, "▶  Watch demo", pal().amber, Color32::BLACK).on_hover_text("A scripted user plays with the circuit").clicked() {
                    self.demo_request = true;
                }
            }
            if ghost_button(ui, "Show finished circuit").clicked() {
                self.pending_open = project::find(&p.id).map(|x| (x, true));
            }
            if ghost_button(ui, "Start over").clicked() {
                self.pending_open = project::find(&p.id).map(|x| (x, false));
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (t, l) in [(LessonTab::Steps, "Steps"), (LessonTab::Lesson, "Story"), (LessonTab::Wiring, "Wiring")] {
                let sel = self.lesson_tab == t;
                if ui.add(egui::Button::new(RichText::new(l).color(if sel { pal().strong } else { pal().muted }).strong()).fill(if sel { pal().bg3 } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(rad(12))).clicked() {
                    self.lesson_tab = t;
                }
            }
        });
        ui.separator();
        let mut action = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.lesson_tab {
            LessonTab::Steps => {
                let current = sim.step_done.iter().position(|d| !*d);
                for (i, s) in p.steps.iter().enumerate() {
                    let ok = sim.step_done.get(i).copied().unwrap_or(false);
                    let is_cur = Some(i) == current;
                    egui::Frame::new().fill(if is_cur { pal().bg2 } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, if is_cur { alpha(accent(), 0.5) } else { Color32::TRANSPARENT })).corner_radius(rad(10)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                            if ok {
                                ui.painter().circle_filled(r.center(), 10.0, accent());
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, "✓", FontId::proportional(13.0), Color32::from_rgb(0x04, 0x1f, 0x16));
                            } else {
                                ui.painter().circle_stroke(r.center(), 10.0, Stroke::new(1.5, if is_cur { accent() } else { pal().faint }));
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional(11.5), if is_cur { accent() } else { pal().faint });
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&s.title).strong().color(if ok { pal().muted } else { pal().strong }));
                                if is_cur || !ok && i == 0 {
                                    if let Some(a) = md::render(ui, &s.text) {
                                        action = Some(a);
                                    }
                                    if !s.hint.is_empty() {
                                        ui.label(RichText::new(format!("Hint: {}", s.hint)).color(pal().amber).size(12.5));
                                    }
                                }
                            });
                        });
                    });
                }
                if done == p.steps.len() && !p.steps.is_empty() {
                    ui.add_space(8.0);
                    theme::card_ui(ui, |ui| {
                        ui.label(RichText::new("★  Project complete!").size(16.0).strong().color(accent()));
                        ui.label(RichText::new("Try the “Try this” ideas in the Lesson tab, or pick the next project.").color(pal().muted));
                        if pill_button(ui, "Next project  →", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                            let all = project::all();
                            if let Some(i) = all.iter().position(|x| x.id == p.id) {
                                if let Some(n) = all.get(i + 1) {
                                    self.pending_open = Some((n, false));
                                }
                            }
                        }
                    });
                }
            }
            LessonTab::Lesson => {
                if let Some(a) = md::render(ui, &p.lesson) {
                    action = Some(a);
                }
            }
            LessonTab::Wiring => {
                ui.label(RichText::new("Parts").strong().color(accent()));
                for x in &p.parts {
                    ui.label(format!("•  {x}"));
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Wiring").strong().color(accent()));
                for (i, w) in p.wiring.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(format!("{}.", i + 1)).monospace().color(pal().muted));
                        ui.label(w);
                    });
                }
                if !p.stretch.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Try this").strong().color(accent()));
                    for x in &p.stretch {
                        ui.label(format!("•  {x}"));
                    }
                }
            }
        });
        match action {
            Some(MdAction::Link(l)) => self.show_doc(&l),
            Some(MdAction::UseCode(c)) => {
                sim.code = c;
                self.dock.focus(Panel::Code);
            }
            None => {}
        }
    }

    // ============================================================================================ docs
    pub fn docs(&mut self, ui: &mut egui::Ui, sim: &mut Sim) {
        let sel_type = self.canvas.selected.as_ref().and_then(|i| sim.circuit.components.get(i)).map(|c| c.ty.clone());
        ui.horizontal(|ui| {
            if super::icons::icon_button(ui, super::icons::Icon::Back, "Back", !self.doc_back.is_empty()).clicked() {
                if let Some(prev) = self.doc_back.pop() {
                    self.doc_fwd.push(self.doc_path.take());
                    self.doc_path = prev;
                }
            }
            if super::icons::icon_button(ui, super::icons::Icon::Forward, "Forward", !self.doc_fwd.is_empty()).clicked() {
                if let Some(next) = self.doc_fwd.pop() {
                    self.doc_back.push(self.doc_path.take());
                    self.doc_path = next;
                }
            }
            if super::icons::icon_button(ui, super::icons::Icon::Home, "Contents (all concepts)", self.doc_path.is_some()).clicked() {
                self.doc_goto(None);
            }
            if let Some(t) = &sel_type {
                if catalog::doc(&format!("components/{t}")).is_some() && ui.small_button("This part").clicked() {
                    self.show_doc(&format!("components/{t}"));
                }
            }
        });
        let mut act = None;
        // one scroll state per page, so a newly opened page starts at the top
        egui::ScrollArea::vertical().id_salt(("docs-scroll", self.doc_path.clone())).auto_shrink([false, false]).show(ui, |ui| {
            match self.doc_path.clone() {
                Some(p) => {
                    if let Some(txt) = catalog::doc(&p) {
                        act = md::render(ui, txt);
                    } else {
                        ui.label(format!("No page for {p}."));
                    }
                }
                None => {
                    ui.label(RichText::new("Concepts").size(18.0).strong().color(pal().strong));
                    ui.label(RichText::new("Short explanations of the ideas behind the circuits.").color(pal().muted));
                    ui.add_space(6.0);
                    if let Some(d) = catalog::ASSETS.get_dir("docs/concepts") {
                        let mut names: Vec<String> = d.files().filter_map(|f| f.path().file_stem().map(|s| s.to_string_lossy().to_string())).collect();
                        names.sort();
                        for n in names {
                            let title = catalog::doc(&format!("concepts/{n}")).and_then(|t| t.lines().next().map(|l| l.trim_start_matches('#').trim().to_string())).unwrap_or(n.clone());
                            if ui.add(egui::Button::new(RichText::new(title.clone()).color(pal().text)).fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).min_size(vec2(ui.available_width(), 30.0))).clicked() {
                                act = Some(MdAction::Link(format!("concepts/{n}")));
                            }
                        }
                    }
                }
            }
        });
        if let Some(MdAction::Link(l)) = act {
            self.show_doc(&l);
        }
        let _ = Align::Min;
        let _ = Layout::top_down(Align::Min);
    }
}

use crate::project;
use super::theme;
