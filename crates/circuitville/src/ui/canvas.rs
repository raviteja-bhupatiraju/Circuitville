//! The schematic canvas: pan/zoom, parts, voltage-coloured wires, drag-to-wire, selection and context menus.

use super::draw::*;
use super::theme::*;
use crate::catalog;
use crate::model::split_ep;
use crate::parts::is_simulated;
use crate::sim::Sim;
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Shape, Stroke, Vec2};

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Port { comp: String, port: String },
    Part(String),
    Wire(String),
    None,
}

#[derive(Clone, Debug)]
enum Drag {
    None,
    Pan,
    Part { id: String, off: Vec2, start: Pos2, moved: bool },
    Wire { from: String },
    Box { start: Pos2 },
}

pub struct Canvas {
    pub pan: Vec2,
    pub zoom: f32,
    pub selected: Option<String>,
    pub selected_wire: Option<String>,
    /// every part in a multi-selection (also contains `selected` when it is part of a group)
    pub multi: std::collections::BTreeSet<String>,
    clip_parts: Vec<crate::model::Comp>,
    clip_wires: Vec<(String, String)>,
    /// the clipboard text of the last copy (to recognise our own copy when it is pasted back)
    clip_text: String,
    paste_n: f32,
    drag: Drag,
    ctx_target: Hit,
    pub fit_next: bool,
    /// problem targets to pulse
    pub focus: Vec<(String, String)>,
    pub focus_until: f64,
    pressed: Option<String>,
    pub last_rect: Rect,
    pub hover_hit: Hit,
    pub celebrate_from: Option<f64>,
    /// pixels at the left of the canvas covered by a HUD (the fit avoids them)
    pub reserve_left: f32,
    /// a Quest level is active: no free-play hints
    pub quest_mode: bool,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            pan: vec2(60.0, 40.0),
            zoom: 1.0,
            selected: None,
            selected_wire: None,
            multi: Default::default(),
            clip_parts: vec![],
            clip_wires: vec![],
            clip_text: String::new(),
            paste_n: 0.0,
            drag: Drag::None,
            ctx_target: Hit::None,
            fit_next: true,
            focus: vec![],
            focus_until: 0.0,
            pressed: None,
            last_rect: Rect::NOTHING,
            hover_hit: Hit::None,
            celebrate_from: None,
            reserve_left: 0.0,
            quest_mode: false,
        }
    }
}

const CLIP_VERSION: u32 = 1;

/// Parts on the system clipboard.
#[derive(serde::Serialize, serde::Deserialize)]
struct ClipText {
    #[serde(alias = "pisim_parts")] // copied from a window of the app under its old name
    circuitville_parts: u32,
    parts: Vec<crate::model::Comp>,
    wires: Vec<(String, String)>,
}

fn snap(v: f32) -> f32 {
    (v / 20.0).round() * 20.0
}

/// Orthogonal route between two ports with rounded corners (world coordinates).
pub fn route(a: Pos2, da: Vec2, b: Pos2, db: Vec2) -> Vec<Pos2> {
    let s = 16.0;
    let a1 = a + da * s;
    let b1 = b + db * s;
    let mut pts = vec![a, a1];
    let horiz_a = da.x != 0.0;
    let horiz_b = db.x != 0.0;
    if horiz_a && horiz_b {
        let midx = if da.x * db.x < 0.0 && (b1.x - a1.x) * da.x > 0.0 {
            (a1.x + b1.x) / 2.0
        } else if da.x > 0.0 {
            a1.x.max(b1.x) + 14.0
        } else {
            a1.x.min(b1.x) - 14.0
        };
        pts.push(pos2(midx, a1.y));
        pts.push(pos2(midx, b1.y));
    } else if !horiz_a && !horiz_b {
        let midy = if da.y > 0.0 { a1.y.max(b1.y) + 14.0 } else { a1.y.min(b1.y) - 14.0 };
        pts.push(pos2(a1.x, midy));
        pts.push(pos2(b1.x, midy));
    } else if horiz_a {
        pts.push(pos2(b1.x, a1.y));
    } else {
        pts.push(pos2(a1.x, b1.y));
    }
    pts.push(b1);
    pts.push(b);
    // drop duplicate points
    pts.dedup_by(|p, q| (p.x - q.x).abs() < 0.01 && (p.y - q.y).abs() < 0.01);
    pts
}

/// Sample a polyline with quadratic-rounded corners (screen coordinates).
fn rounded(pts: &[Pos2], r: f32) -> Vec<Pos2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..pts.len() - 1 {
        let (p0, p1, p2) = (pts[i - 1], pts[i], pts[i + 1]);
        let d0 = (p0 - p1).length();
        let d1 = (p2 - p1).length();
        let rr = r.min(d0 / 2.0).min(d1 / 2.0);
        if rr < 0.5 {
            out.push(p1);
            continue;
        }
        let a = p1 + (p0 - p1).normalized() * rr;
        let b = p1 + (p2 - p1).normalized() * rr;
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            let q = (a.to_vec2() * (1.0 - t) * (1.0 - t) + p1.to_vec2() * 2.0 * t * (1.0 - t) + b.to_vec2() * t * t).to_pos2();
            out.push(q);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn dist_to_polyline(p: Pos2, pts: &[Pos2]) -> f32 {
    let mut best = f32::MAX;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let l2 = ab.length_sq();
        let t = if l2 < 1e-6 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) };
        best = best.min((a + ab * t - p).length());
    }
    best
}

impl Canvas {
    pub fn xf(&self, rect: Rect) -> Xf {
        Xf { origin: rect.min, pan: self.pan, zoom: self.zoom }
    }

    pub fn fit(&mut self, sim: &Sim, full: Rect) {
        let rect = Rect::from_min_max(pos2(full.min.x + self.reserve_left, full.min.y), full.max);
        let mut bb: Option<Rect> = None;
        for c in sim.circuit.components.values() {
            let r = comp_rect_world(c);
            bb = Some(bb.map(|b| b.union(r)).unwrap_or(r));
        }
        let Some(bb) = bb else {
            self.zoom = 1.0;
            self.pan = vec2(80.0, 60.0);
            return;
        };
        let bb = bb.expand(60.0);
        let z = (rect.width() / bb.width()).min(rect.height() / bb.height()).clamp(0.25, 1.4);
        self.zoom = z;
        self.pan = vec2(self.reserve_left + rect.width() / 2.0 - bb.center().x * z, rect.height() / 2.0 - bb.center().y * z);
    }

    pub fn center_world(&self, rect: Rect) -> Pos2 {
        self.xf(rect).inv(rect.center())
    }

    pub fn focus_on(&mut self, sim: &Sim, targets: &[(String, String)], now: f64) {
        self.focus = targets.to_vec();
        self.focus_until = now + 2.5;
        if let Some((c, _)) = targets.first() {
            if sim.circuit.components.contains_key(c) {
                self.selected = Some(c.clone());
            }
        }
    }

    fn hit_test(&self, sim: &Sim, xf: &Xf, s: Pos2) -> Hit {
        // ports first
        // (called every frame for the hover: no allocation per port, and parts far from the pointer are skipped)
        let radius = (9.0 * self.zoom.max(0.8)).max(7.0);
        let wp = xf.inv(s);
        let reach = radius / self.zoom.max(0.05) + 4.0;
        let mut best: Option<(f32, String, String)> = None;
        for c in sim.circuit.components.values() {
            if !comp_rect_world(c).expand(reach).contains(wp) {
                continue;
            }
            let names: Box<dyn Iterator<Item = &str>> = if c.ty == "rpi" {
                Box::new(crate::pins::pins().iter().map(|p| p.port.as_str()))
            } else {
                match catalog::part(&c.ty) {
                    Some(d) => Box::new(d.ports.iter().map(|p| p.name.as_str())),
                    None => continue,
                }
            };
            for p in names {
                if let Some(w) = port_world(c, p) {
                    let d = (xf.p(w) - s).length();
                    if d < radius && best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                        best = Some((d, c.id.clone(), p.to_string()));
                    }
                }
            }
        }
        if let Some((_, comp, port)) = best {
            return Hit::Port { comp, port };
        }
        // parts (later ones are drawn on top)
        let w = xf.inv(s);
        for c in sim.circuit.components.values().rev() {
            if comp_rect_world(c).expand(2.0).contains(w) {
                return Hit::Part(c.id.clone());
            }
        }
        // wires
        for wire in sim.circuit.wires.values() {
            let pts = self.wire_points(sim, &wire.a, &wire.b);
            if pts.len() > 1 {
                let sp: Vec<Pos2> = pts.iter().map(|p| xf.p(*p)).collect();
                if dist_to_polyline(s, &sp) < 6.0 {
                    return Hit::Wire(wire.id.clone());
                }
            }
        }
        Hit::None
    }

    /// Current (amps) flowing *into* a part through one of its ports, if the part is a two-terminal element we can read.
    pub fn port_inflow(sim: &Sim, ep: &str) -> Option<f64> {
        let (cid, port) = split_ep(ep);
        let c = sim.circuit.components.get(cid)?;
        let ev = sim.eval.as_ref()?;
        if c.ty == "rpi" {
            let b = crate::pins::port_info(port)?.bcm?;
            return Some(-ev.pins.get(&b)?.current_ma / 1000.0);
        }
        let (p_in, p_out) = match c.ty.as_str() {
            "resistor" | "ldr" | "thermistor" | "capacitor" | "inductor" | "button" | "pushbutton_6mm" | "toggle_switch" | "tilt_switch" | "reed_switch" | "dc_motor" | "vibration_motor" | "solenoid" | "water_pump" | "dc_fan" => ("a", "b"),
            "led" | "led_ir" | "diode" | "schottky_1n5819" => ("anode", "cathode"),
            "buzzer_active" | "passive_buzzer" | "speaker_8ohm" => ("plus", "minus"),
            "ammeter" => ("in", "out"),
            "battery" => ("minus", "plus"),
            _ => return None,
        };
        let i = ev.sol.current(cid);
        if port == p_in {
            Some(i)
        } else if port == p_out {
            Some(-i)
        } else {
            None
        }
    }

    /// Signed current along a wire in the a -> b direction (amps), when readable at an end that has no other wire.
    pub fn wire_current(sim: &Sim, counts: &std::collections::HashMap<String, usize>, a: &str, b: &str) -> Option<f64> {
        if counts.get(a).copied().unwrap_or(0) == 1 {
            if let Some(f) = Self::port_inflow(sim, a) {
                return Some(-f);
            }
        }
        if counts.get(b).copied().unwrap_or(0) == 1 {
            if let Some(f) = Self::port_inflow(sim, b) {
                return Some(f);
            }
        }
        None
    }

    fn wire_points(&self, sim: &Sim, a: &str, b: &str) -> Vec<Pos2> {
        let (ca, pa) = split_ep(a);
        let (cb, pb) = split_ep(b);
        let (Some(c1), Some(c2)) = (sim.circuit.components.get(ca), sim.circuit.components.get(cb)) else { return vec![] };
        let (Some(wa), Some(wb)) = (port_world(c1, pa), port_world(c2, pb)) else { return vec![] };
        route(wa, port_dir(c1, pa), wb, port_dir(c2, pb))
    }

    pub fn show(&mut self, ui: &mut egui::Ui, sim: &mut Sim, t: f64) {
        let avail = ui.available_rect_before_wrap();
        let (resp, painter) = ui.allocate_painter(avail.size(), Sense::click_and_drag());
        let rect = resp.rect;
        self.last_rect = rect;
        if self.fit_next && rect.width() > 50.0 {
            self.fit(sim, rect);
            self.fit_next = false;
        }
        // background + grid
        painter.rect_filled(rect, 0.0, BG0);
        let xf = self.xf(rect);
        self.draw_grid(&painter, rect, &xf);

        // ---- input ------------------------------------------------------------------------------------------
        let pointer = ui.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));
        let hover_hit = match pointer {
            Some(p) if resp.hovered() || !matches!(self.drag, Drag::None) => self.hit_test(sim, &xf, p),
            _ => Hit::None,
        };
        self.hover_hit = hover_hit.clone();
        // zoom / scroll
        if resp.hovered() {
            let (scroll, zoom_d, ptr) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
            if (zoom_d - 1.0).abs() > 1e-4 {
                self.zoom_at(ptr.unwrap_or(rect.center()), zoom_d, rect);
            } else if scroll.y.abs() > 0.0 || scroll.x.abs() > 0.0 {
                let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
                if ctrl {
                    self.zoom_at(ptr.unwrap_or(rect.center()), (scroll.y * 0.004).exp(), rect);
                } else if super::prefs::get().wheel_zooms && scroll.x.abs() < 0.5 {
                    self.zoom_at(ptr.unwrap_or(rect.center()), (scroll.y * 0.0018).exp(), rect);
                } else {
                    // scroll mode (and two-finger touchpad swipes): pan; egui already maps Shift+wheel to sideways
                    self.pan += scroll;
                }
            }
        }
        let (pressed, released, down, delta, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.primary_down(), i.pointer.delta(), i.modifiers.shift));
        let mid_down = ui.input(|i| i.pointer.middle_down());
        if resp.hovered() && mid_down {
            self.pan += delta;
        }
        if pressed && resp.hovered() {
            if let Some(p) = pointer {
                match self.hit_test(sim, &xf, p) {
                    Hit::Port { comp, port } => {
                        self.drag = Drag::Wire { from: format!("{comp}.{port}") };
                    }
                    Hit::Part(id) if shift => {
                        // Shift+click adds or removes a part from the group
                        if let Some(s) = self.selected.clone() {
                            self.multi.insert(s);
                        }
                        if !self.multi.remove(&id) {
                            self.multi.insert(id.clone());
                        }
                        self.selected = Some(id);
                        self.selected_wire = None;
                    }
                    Hit::Part(id) => {
                        if !(self.multi.len() > 1 && self.multi.contains(&id)) {
                            self.multi.clear();
                        }
                        self.selected = Some(id.clone());
                        self.selected_wire = None;
                        let c = &sim.circuit.components[&id];
                        let w = xf.inv(p);
                        self.drag = Drag::Part { id: id.clone(), off: vec2(w.x - c.x, w.y - c.y), start: p, moved: false };
                        if sim.on_key(&id).is_some() && catalog::part(&c.ty).and_then(|d| d.interactive.clone()).as_deref() == Some("momentary") {
                            if let Some(k) = sim.on_key(&id) {
                                sim.set_state(&id, &k, 1.0);
                                self.pressed = Some(id);
                            }
                        }
                    }
                    Hit::Wire(id) => {
                        self.selected_wire = Some(id);
                        self.selected = None;
                    }
                    Hit::None if shift => {
                        self.drag = Drag::Box { start: p };
                    }
                    Hit::None => {
                        self.selected = None;
                        self.selected_wire = None;
                        self.multi.clear();
                        self.drag = Drag::Pan;
                    }
                }
            }
        }
        if down {
            match self.drag.clone() {
                Drag::Pan => self.pan += delta,
                Drag::Part { id, off, start, moved } => {
                    if let Some(p) = pointer {
                        let far = (p - start).length() > 6.0;
                        if far && !moved {
                            if let Some(pid) = self.pressed.take() {
                                if let Some(k) = sim.on_key(&pid) {
                                    sim.set_state(&pid, &k, 0.0);
                                }
                            }
                            sim.checkpoint();
                            self.drag = Drag::Part { id: id.clone(), off, start, moved: true };
                        }
                        if far || moved {
                            let w = xf.inv(p);
                            let (nx, ny) = (snap(w.x - off.x), snap(w.y - off.y));
                            let changed = sim.circuit.components.get(&id).map(|c| c.x != nx || c.y != ny).unwrap_or(false);
                            if changed {
                                let (mut dx, mut dy) = (0.0, 0.0);
                                if let Some(c) = sim.circuit.components.get_mut(&id) {
                                    dx = nx - c.x;
                                    dy = ny - c.y;
                                    c.x = nx;
                                    c.y = ny;
                                }
                                if self.multi.len() > 1 && self.multi.contains(&id) {
                                    for o in self.multi.iter().filter(|o| **o != id) {
                                        if let Some(c) = sim.circuit.components.get_mut(o) {
                                            c.x += dx;
                                            c.y += dy;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if released {
            let prev = std::mem::replace(&mut self.drag, Drag::None);
            if let Some(pid) = self.pressed.take() {
                if let Some(k) = sim.on_key(&pid) {
                    sim.set_state(&pid, &k, 0.0);
                }
            }
            match prev {
                Drag::Box { start } => {
                    if let Some(p) = pointer {
                        let sel = Rect::from_two_pos(start, p);
                        if sel.width() > 4.0 || sel.height() > 4.0 {
                            for c in sim.circuit.components.values() {
                                if Rect::from_min_size(xf.pt(c.x, c.y), comp_size(c) * self.zoom).intersects(sel) {
                                    self.multi.insert(c.id.clone());
                                }
                            }
                            self.selected = self.multi.iter().next().cloned();
                            self.selected_wire = None;
                        }
                    }
                }
                Drag::Wire { from } => {
                    if let (Some(p), true) = (pointer, resp.hovered()) {
                        if let Hit::Port { comp, port } = self.hit_test(sim, &xf, p) {
                            let to = format!("{comp}.{port}");
                            if to != from {
                                sim.edit(|c| c.add_wire(&from, &to));
                            }
                        }
                    }
                }
                Drag::Part { id, moved, .. } => {
                    if moved {
                        sim.circuit_changed();
                    } else if let Some(k) = sim.on_key(&id) {
                        // a click on a latching part flips it
                        if sim.circuit.components.get(&id).and_then(|c| catalog::part(&c.ty)).and_then(|d| d.interactive.clone()).as_deref() == Some("toggle") {
                            let cur = sim.state_of(&id, &k);
                            sim.set_state(&id, &k, if cur != 0.0 { 0.0 } else { 1.0 });
                        }
                    }
                }
                _ => {}
            }
        }
        let _ = shift;
        // context menu target
        if resp.secondary_clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.ctx_target = self.hit_test(sim, &xf, p);
                // the menu acts on what was right-clicked: a part (keeping a group it belongs to) or one wire
                if let Hit::Part(id) = &self.ctx_target {
                    if !self.multi.contains(id) {
                        self.multi.clear();
                    }
                    self.selected = Some(id.clone());
                    self.selected_wire = None;
                }
                if let Hit::Wire(id) = &self.ctx_target {
                    self.selected_wire = Some(id.clone());
                    self.selected = None;
                    self.multi.clear();
                }
            }
        }
        // palette drop
        if let Some(payload) = resp.dnd_release_payload::<String>() {
            if let Some(p) = pointer {
                let w = xf.inv(p);
                let ty = (*payload).clone();
                if let Some(def) = catalog::part(&ty) {
                    let (x, y) = (snap(w.x - def.size[0] / 2.0), snap(w.y - def.size[1] / 2.0));
                    let id = sim.edit(|c| c.add_component(&ty, x, y, None, None, None));
                    self.selected = id;
                }
            }
        }
        // keys
        if resp.hovered() || self.selected.is_some() || self.selected_wire.is_some() {
            let plain = ui.input(|i| !i.modifiers.command && !i.modifiers.alt);
            let (del, mirror, fitk) = ui.input(|i| (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace), plain && i.key_pressed(Key::M), plain && i.key_pressed(Key::F)));
            let (nudge, dup) = ui.input(|i| {
                let step = if i.modifiers.shift { 100.0 } else { 20.0 };
                let mut d = vec2(0.0, 0.0);
                if i.key_pressed(Key::ArrowLeft) {
                    d.x -= step;
                }
                if i.key_pressed(Key::ArrowRight) {
                    d.x += step;
                }
                if i.key_pressed(Key::ArrowUp) {
                    d.y -= step;
                }
                if i.key_pressed(Key::ArrowDown) {
                    d.y += step;
                }
                (d, i.modifiers.command && i.key_pressed(Key::D))
            });
            let (all, copy, cut, paste, esc, pasted) = ui.input(|i| {
                let cmd = i.modifiers.command;
                let pasted = i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None });
                (
                    cmd && i.key_pressed(Key::A),
                    i.events.iter().any(|e| matches!(e, egui::Event::Copy)) || (cmd && i.key_pressed(Key::C)),
                    i.events.iter().any(|e| matches!(e, egui::Event::Cut)) || (cmd && i.key_pressed(Key::X)),
                    pasted.is_some() || (cmd && i.key_pressed(Key::V)),
                    i.key_pressed(Key::Escape),
                    pasted,
                )
            });
            if !ui.ctx().egui_wants_keyboard_input() {
                if all {
                    self.select_all(sim);
                }
                if esc {
                    self.multi.clear();
                    self.selected = None;
                    self.selected_wire = None;
                }
                if copy || cut {
                    self.copy_selection(sim, ui.ctx());
                    if cut {
                        self.delete_selection(sim);
                    }
                }
                if paste {
                    // parts copied in another Circuitville window arrive as text on the system clipboard
                    if let Some(t) = &pasted {
                        self.load_clip_text(t);
                    }
                    self.paste(sim);
                }
                if dup {
                    self.duplicate_selection(sim);
                }
                if nudge != vec2(0.0, 0.0) && ui.ctx().memory(|m| m.focused().is_none()) {
                    let ids: Vec<String> = self.selection_ids().into_iter().filter(|i| !sim.locked.contains(i)).collect();
                    if !ids.is_empty() {
                        sim.edit(|c| {
                            for id in &ids {
                                if let Some(p) = c.components.get_mut(id) {
                                    p.x += nudge.x;
                                    p.y += nudge.y;
                                }
                            }
                        });
                    }
                }
                if del {
                    self.delete_selection(sim);
                }
                if mirror {
                    if let Some(id) = self.selected.clone() {
                        sim.edit(|c| {
                            if let Some(p) = c.components.get_mut(&id) {
                                p.flip = !p.flip;
                            }
                        });
                    }
                }
                if fitk {
                    self.fit_next = true;
                }
            }
        }

        // ---- painting ---------------------------------------------------------------------------------------
        let clip = painter.with_clip_rect(rect);
        let focus_on = t < self.focus_until;
        // parts
        let hovered_part = match &hover_hit {
            Hit::Part(id) => Some(id.clone()),
            _ => None,
        };
        for c in sim.circuit.components.values() {
            let def = catalog::part(&c.ty);
            let r = Rect::from_min_size(xf.pt(c.x, c.y), comp_size(c) * self.zoom);
            if !r.expand(60.0).intersects(rect) {
                continue;
            }
            draw_part(ui, &clip, &xf, c, def, sim, self.selected.as_deref() == Some(&c.id) || self.multi.contains(&c.id), hovered_part.as_deref() == Some(&c.id), t);
        }
        if let Drag::Box { start } = &self.drag {
            if let Some(p) = pointer {
                let r = Rect::from_two_pos(*start, p);
                clip.rect_filled(r, 4.0, alpha(accent(), 0.10));
                clip.rect_stroke(r, 4.0, Stroke::new(1.0, alpha(accent(), 0.8)), egui::StrokeKind::Inside);
            }
        }
        // wires
        let mut connected: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for w in sim.circuit.wires.values() {
            *counts.entry(w.a.clone()).or_default() += 1;
            *counts.entry(w.b.clone()).or_default() += 1;
        }
        for w in sim.circuit.wires.values() {
            connected.insert(w.a.clone());
            connected.insert(w.b.clone());
            let pts = self.wire_points(sim, &w.a, &w.b);
            if pts.len() < 2 {
                continue;
            }
            let v = sim.eval.as_ref().map(|e| e.sol.v(&e.nets.of.get(&w.a).cloned().unwrap_or_default())).unwrap_or(0.0);
            let col = volt_color(v);
            let sp: Vec<Pos2> = rounded(&pts.iter().map(|p| xf.p(*p)).collect::<Vec<_>>(), 9.0 * self.zoom);
            let sel = self.selected_wire.as_deref() == Some(&w.id);
            let hov = matches!(&hover_hit, Hit::Wire(id) if *id == w.id);
            let width = (2.6 * self.zoom).clamp(1.6, 5.0);
            clip.add(Shape::line(sp.clone(), Stroke::new(width + 3.0, Color32::from_black_alpha(110))));
            if sel || hov {
                clip.add(Shape::line(sp.clone(), Stroke::new(width + 4.0, alpha(if sel { accent() } else { Color32::WHITE }, 0.35))));
            }
            clip.add(Shape::line(sp.clone(), Stroke::new(width, col)));
            if let Some(c0) = self.celebrate_from {
                // the whole circuit energises: a bright wave runs along every wire
                let age = (t - c0) as f32;
                if age < 4.0 {
                    let fade = (1.0 - age / 4.0).clamp(0.0, 1.0);
                    let mut acc = 0.0f32;
                    for pw in sp.windows(2) {
                        let seg = (pw[1] - pw[0]).length();
                        let mid = acc + seg / 2.0;
                        let wave = ((mid * 0.035 - age * 9.0).sin() * 0.5 + 0.5).powf(3.0);
                        clip.line_segment([pw[0], pw[1]], Stroke::new(width + 5.0, alpha(Color32::WHITE, 0.55 * wave * fade)));
                        acc += seg;
                    }
                }
            }
            // charge flow: dots drifting along the wire in the direction of conventional current
            if let Some(i) = Self::wire_current(sim, &counts, &w.a, &w.b).filter(|_| !crate::settings::reduce_motion()) {
                let ma = i.abs() * 1000.0;
                if ma > 0.02 && sp.len() > 1 {
                    let mut lens = vec![0.0f32];
                    for p in sp.windows(2) {
                        lens.push(lens.last().unwrap() + (p[1] - p[0]).length());
                    }
                    let total = *lens.last().unwrap();
                    let speed = 26.0 + 30.0 * ((1.0 + ma).log10() as f32);
                    let gap = (20.0 * self.zoom).max(12.0);
                    let dir = if i >= 0.0 { 1.0 } else { -1.0 };
                    let phase = (t as f32 * speed * dir).rem_euclid(gap);
                    let mut d = phase;
                    while d < total {
                        // find the segment containing arclength d
                        let k = lens.partition_point(|l| *l <= d).clamp(1, lens.len() - 1);
                        let (l0, l1) = (lens[k - 1], lens[k]);
                        let f = if l1 > l0 { (d - l0) / (l1 - l0) } else { 0.0 };
                        let pt = sp[k - 1] + (sp[k] - sp[k - 1]) * f;
                        clip.circle_filled(pt, (width * 0.9).max(2.0), alpha(Color32::WHITE, 0.9));
                        d += gap;
                    }
                }
            }
        }
        // ports
        for c in sim.circuit.components.values() {
            let ports: Vec<(String, String, String)> = if c.ty == "rpi" {
                crate::pins::pins().iter().map(|p| (p.port.clone(), p.name.to_string(), "".to_string())).collect()
            } else {
                catalog::part(&c.ty).map(|d| d.ports.iter().map(|p| (p.name.clone(), p.label.clone(), p.kind.clone())).collect()).unwrap_or_default()
            };
            for (name, _label, kind) in ports {
                let Some(w) = port_world(c, &name) else { continue };
                let sp = xf.p(w);
                if !rect.expand(10.0).contains(sp) {
                    continue;
                }
                let ep = format!("{}.{}", c.id, name);
                let is_conn = connected.contains(&ep);
                let hovered = matches!(&hover_hit, Hit::Port { comp, port } if *comp == c.id && *port == name);
                let r = (4.2 * self.zoom).clamp(3.0, 7.0);
                let kc = match kind.as_str() {
                    "power" => Color32::from_rgb(0xff, 0x8a, 0x5c),
                    "ground" => Color32::from_rgb(0x7d, 0x92, 0xb8),
                    "gpio" => Color32::from_rgb(0x34, 0xd3, 0x99),
                    "input" => Color32::from_rgb(0x5e, 0xa1, 0xff),
                    "output" => Color32::from_rgb(0xe0, 0x8a, 0xff),
                    _ => Color32::from_rgb(0xc9, 0xd2, 0xe0),
                };
                if c.ty == "rpi" && !is_conn && !hovered {
                    continue; // the board's own pin badges already mark these
                }
                let v = sim.eval.as_ref().map(|e| e.sol.v(&e.nets.of.get(&ep).cloned().unwrap_or_default())).unwrap_or(0.0);
                if is_conn {
                    clip.circle_filled(sp, r, volt_color(v));
                    clip.circle_stroke(sp, r, Stroke::new(1.2, Color32::from_black_alpha(160)));
                } else {
                    clip.circle_filled(sp, r, BG0);
                    clip.circle_stroke(sp, r, Stroke::new(1.6, kc));
                }
                if hovered {
                    clip.circle_stroke(sp, r + 4.0, Stroke::new(2.0, alpha(accent(), 0.9)));
                }
                // problem focus pulse
                if focus_on && self.focus.iter().any(|(fc, fp)| *fc == c.id && (*fp == name || fp.is_empty())) {
                    let ph = ((t * 2.0) % 1.0) as f32;
                    clip.circle_stroke(sp, r + 4.0 + 10.0 * ph, Stroke::new(2.0, alpha(AMBER, 1.0 - ph)));
                }
            }
            if focus_on && c.ty != "rpi" && self.focus.iter().any(|(fc, fp)| *fc == c.id && fp.is_empty()) {
                let rr = Rect::from_min_size(xf.pt(c.x, c.y), comp_size(c) * self.zoom).expand(6.0);
                clip.rect_stroke(rr, 10.0, Stroke::new(2.0, alpha(AMBER, 0.8)), egui::StrokeKind::Outside);
            }
        }
        // labels
        let show_labels = self.zoom > 0.42;
        for c in sim.circuit.components.values() {
            if c.ty == "rpi" || !show_labels {
                continue;
            }
            let sz = comp_size(c) * self.zoom;
            let tl = xf.pt(c.x, c.y);
            let live = sim.eval.as_ref().and_then(|e| e.comps.get(&c.id));
            let mut sub = part_subtitle(c);
            if sub.is_empty() {
                sub = String::new();
            }
            let txt = if sub.is_empty() { c.name.clone() } else { format!("{} · {}", c.name, sub) };
            let sel = self.selected.as_deref() == Some(&c.id);
            clip.text(pos2(tl.x + sz.x / 2.0, tl.y + sz.y + 10.0 * self.zoom.max(0.7)), Align2::CENTER_CENTER, txt, FontId::proportional((11.5 * self.zoom).clamp(9.0, 15.0)), if sel { TEXT } else { MUTED });
            if let Some(l) = live {
                if !l.label.is_empty() {
                    let col = if l.burnt { red() } else if l.lit || l.flag("sounding") || l.flag("spinning") { accent() } else { Color32::from_rgb(0xc9, 0xd7, 0xea) };
                    chip(&clip, pos2(tl.x + sz.x / 2.0, tl.y - 12.0 * self.zoom.max(0.7)), &l.label, (11.5 * self.zoom).clamp(9.5, 14.0), col, Color32::from_rgb(0x12, 0x18, 0x22));
                }
            }
            if !is_simulated(catalog::part(&c.ty).unwrap_or(&Default::default())) && catalog::part(&c.ty).is_some() && sel {
                chip(&clip, pos2(tl.x + sz.x / 2.0, tl.y + sz.y + 28.0 * self.zoom.max(0.7)), "behaviour not simulated yet", 10.5, AMBER, Color32::from_rgb(0x2a, 0x21, 0x10));
            }
        }
        // wire in progress
        if let Drag::Wire { from } = &self.drag {
            let (cid, port) = split_ep(from);
            if let (Some(c), Some(p)) = (sim.circuit.components.get(cid), pointer) {
                if let Some(w) = port_world(c, port) {
                    let a = xf.p(w);
                    let target = match &hover_hit {
                        Hit::Port { comp, port } => sim.circuit.components.get(comp).and_then(|cc| port_world(cc, port)).map(|w| xf.p(w)),
                        _ => None,
                    };
                    let b = target.unwrap_or(p);
                    let col = if target.is_some() { accent() } else { Color32::WHITE };
                    clip.add(Shape::line(vec![a, pos2((a.x + b.x) / 2.0, a.y), pos2((a.x + b.x) / 2.0, b.y), b], Stroke::new(2.4, alpha(col, 0.85))));
                    clip.circle_filled(b, 4.5, col);
                }
            }
        }
        // drop ghost
        if let Some(payload) = resp.dnd_hover_payload::<String>() {
            if let (Some(def), Some(p)) = (catalog::part(&payload), pointer) {
                let w = xf.inv(p);
                let r = Rect::from_min_size(xf.pt(snap(w.x - def.size[0] / 2.0), snap(w.y - def.size[1] / 2.0)), vec2(def.size[0], def.size[1]) * self.zoom);
                clip.rect_filled(r, 8.0, alpha(accent(), 0.12));
                clip.rect_stroke(r, 8.0, Stroke::new(1.5, alpha(accent(), 0.7)), egui::StrokeKind::Inside);
            }
        }
        // hover tooltip for ports
        if let Hit::Port { comp, port } = &hover_hit {
            if let (Some(c), Some(p)) = (sim.circuit.components.get(comp), pointer) {
                let label = if c.ty == "rpi" {
                    crate::pins::port_info(port).map(|i| format!("pin {} · {}{}", i.phys, i.name, if i.alt.is_empty() { String::new() } else { format!(" · {}", i.alt) })).unwrap_or_default()
                } else {
                    catalog::part(&c.ty).and_then(|d| d.port(port)).map(|p| p.label.clone()).unwrap_or_default()
                };
                let v = sim.eval.as_ref().map(|e| e.sol.v(&e.nets.net(comp, port))).unwrap_or(0.0);
                chip(&clip, p + vec2(0.0, -22.0), &format!("{label}   {v:.2} V"), 12.0, TEXT, Color32::from_rgb(0x0f, 0x15, 0x1e));
            }
        } else if let (Hit::Wire(wid), Some(p)) = (&hover_hit, pointer) {
            if let Some(w) = sim.circuit.wires.get(wid) {
                let v = sim.eval.as_ref().map(|e| e.sol.v(&e.nets.of.get(&w.a).cloned().unwrap_or_default())).unwrap_or(0.0);
                let mut txt = format!("{v:.2} V");
                if let Some(i) = Self::wire_current(sim, &counts, &w.a, &w.b) {
                    if i.abs() * 1000.0 > 0.005 {
                        // conventional current: positive means it flows from end a to end b
                        let to = if i >= 0.0 { &w.b } else { &w.a };
                        let name = sim.circuit.components.get(split_ep(to).0).map(|c| c.name.clone()).unwrap_or_default();
                        txt.push_str(&format!("   {:.2} mA  →  {}", i.abs() * 1000.0, name));
                    }
                }
                chip(&clip, p + vec2(0.0, -22.0), &txt, 12.0, TEXT, Color32::from_rgb(0x0f, 0x15, 0x1e));
            }
        } else if let (Hit::Part(id), Some(p)) = (&hover_hit, pointer) {
            if let Some(c) = sim.circuit.components.get(id) {
                if let Some(d) = catalog::part(&c.ty) {
                    if matches!(self.drag, Drag::None) {
                        chip(&clip, p + vec2(0.0, -26.0), &d.title, 12.0, TEXT, Color32::from_rgb(0x0f, 0x15, 0x1e));
                    }
                }
            }
        }
        // empty-canvas hint
        if sim.circuit.components.is_empty() && !self.quest_mode {
            // wrapped, so it still fits a small window
            let wrap = (rect.width() - 60.0).max(120.0);
            let big = clip.layout("Drag a Raspberry Pi onto the canvas".to_string(), FontId::proportional((rect.width() / 16.0).clamp(15.0, 22.0)), alpha(TEXT, 0.85), wrap);
            let small = clip.layout("…then an LED and a resistor. Or open a guided project from  Projects ▾  (Ctrl+P).".to_string(), FontId::proportional(14.0), MUTED, wrap);
            let total = big.size().y + 8.0 + small.size().y;
            let top = rect.center().y - total / 2.0 - 30.0;
            clip.galley(pos2(rect.center().x - big.size().x / 2.0, top), big.clone(), TEXT);
            clip.galley(pos2(rect.center().x - small.size().x / 2.0, top + big.size().y + 8.0), small, MUTED);
        }
        if sim.circuit.components.is_empty() && self.quest_mode {
            clip.text(rect.center() + vec2(60.0, 0.0), Align2::CENTER_CENTER, "Build here: drag parts in from the Parts list", FontId::proportional(15.0), MUTED);
        }
        // context menu
        let target = self.ctx_target.clone();
        let sel_id = self.selected.clone();
        let mut act = 0u8;
        let can_paste = self.can_paste();
        let n_multi = self.multi.len();
        resp.context_menu(|ui| {
            ui.set_min_width(200.0);
            let item = |ui: &mut egui::Ui, label: &str, sc: &str, act_id: u8, act: &mut u8| {
                if ui.add(egui::Button::new(label).shortcut_text(sc)).clicked() {
                    *act = act_id;
                    ui.close();
                }
            };
            match &target {
                Hit::Part(id) => {
                    let name = sim.circuit.components.get(id).map(|c| c.name.clone()).unwrap_or_default();
                    ui.label(egui::RichText::new(if n_multi > 1 { format!("{n_multi} parts") } else { name }).strong());
                    ui.separator();
                    item(ui, "Cut", "Ctrl+X", 5, &mut act);
                    item(ui, "Copy", "Ctrl+C", 6, &mut act);
                    if can_paste {
                        item(ui, "Paste", "Ctrl+V", 7, &mut act);
                    }
                    item(ui, "Duplicate", "Ctrl+D", 2, &mut act);
                    ui.separator();
                    item(ui, "Mirror", "M", 1, &mut act);
                    item(ui, "Delete", "Del", 3, &mut act);
                }
                Hit::Wire(_) => {
                    item(ui, "Delete wire", "Del", 3, &mut act);
                }
                _ => {
                    if can_paste {
                        item(ui, "Paste", "Ctrl+V", 7, &mut act);
                    }
                    item(ui, "Select all parts", "Ctrl+A", 8, &mut act);
                    ui.separator();
                    item(ui, "Fit to window", "F", 4, &mut act);
                }
            }
        });
        match act {
            1 => {
                if let Some(id) = sel_id.clone() {
                    sim.edit(|c| {
                        if let Some(p) = c.components.get_mut(&id) {
                            p.flip = !p.flip;
                        }
                    });
                }
            }
            2 => {
                if self.multi.len() > 1 {
                    self.duplicate_selection(sim);
                } else if let Some(id) = sel_id {
                    self.duplicate(sim, &id);
                }
            }
            3 => self.delete_selection(sim),
            4 => self.fit_next = true,
            5 => {
                self.copy_selection(sim, ui.ctx());
                self.delete_selection(sim);
            }
            6 => self.copy_selection(sim, ui.ctx()),
            7 => self.paste(sim),
            8 => self.select_all(sim),
            _ => {}
        }
        // cursor
        if let Hit::Port { .. } = hover_hit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if let Hit::Part(_) = hover_hit {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else if matches!(self.drag, Drag::Pan) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    fn draw_grid(&self, p: &egui::Painter, rect: Rect, xf: &Xf) {
        if self.zoom < 0.3 {
            return;
        }
        let step = 20.0 * self.zoom;
        let (w0, w1) = (xf.inv(rect.min), xf.inv(rect.max));
        let x0 = (w0.x / 20.0).floor() as i32;
        let x1 = (w1.x / 20.0).ceil() as i32;
        let y0 = (w0.y / 20.0).floor() as i32;
        let y1 = (w1.y / 20.0).ceil() as i32;
        let r = (1.1 * self.zoom).clamp(0.6, 1.6);
        if step < 6.0 {
            return;
        }
        // zoomed far out the minor dots would be tens of thousands of shapes per frame: draw only the major ones
        let stride = if step < 12.0 { 5 } else { 1 };
        let (x0, y0) = if stride > 1 { (x0.div_euclid(5) * 5, y0.div_euclid(5) * 5) } else { (x0, y0) };
        for gx in (x0..=x1).step_by(stride) {
            for gy in (y0..=y1).step_by(stride) {
                let major = gx % 5 == 0 && gy % 5 == 0;
                let pt = xf.pt(gx as f32 * 20.0, gy as f32 * 20.0);
                p.circle_filled(pt, if major { r * 1.25 } else { r }, if major { Color32::from_rgb(0x2a, 0x35, 0x48) } else { Color32::from_rgb(0x19, 0x21, 0x2e) });
            }
        }
        // soft vignette
        let c = rect.center();
        let _ = c;
    }

    fn zoom_at(&mut self, p: Pos2, f: f32, rect: Rect) {
        let nz = (self.zoom * f).clamp(0.2, 3.0);
        let f = nz / self.zoom;
        let rel = p - rect.min;
        self.pan = rel - (rel - self.pan) * f;
        self.zoom = nz;
    }

    pub fn zoom_by(&mut self, f: f32) {
        let r = self.last_rect;
        self.zoom_at(r.center(), f, r);
    }

    pub fn selection_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.multi.iter().cloned().collect();
        if v.is_empty() {
            v.extend(self.selected.clone());
        }
        v
    }

    /// Copy the selected parts (and the wires between them). They also go on the system clipboard as text, so they
    /// can be pasted into another Circuitville window.
    pub fn copy_selection(&mut self, sim: &Sim, ctx: &egui::Context) {
        let ids: Vec<String> = self.selection_ids().into_iter().filter(|i| sim.circuit.components.get(i).map(|c| c.ty != "rpi").unwrap_or(false)).collect();
        if ids.is_empty() {
            return;
        }
        self.clip_parts = ids.iter().filter_map(|i| sim.circuit.components.get(i).cloned()).collect();
        let has = |ep: &str| ids.iter().any(|i| split_ep(ep).0 == i);
        self.clip_wires = sim.circuit.wires.values().filter(|w| has(&w.a) && has(&w.b)).map(|w| (w.a.clone(), w.b.clone())).collect();
        self.paste_n = 0.0;
        let clip = ClipText { circuitville_parts: CLIP_VERSION, parts: self.clip_parts.clone(), wires: self.clip_wires.clone() };
        if let Ok(t) = serde_json::to_string(&clip) {
            self.clip_text = t.clone();
            ctx.copy_text(t);
        }
    }

    /// Take parts from clipboard text written by `copy_selection` (this or another Circuitville). False for other text.
    pub fn load_clip_text(&mut self, text: &str) -> bool {
        if text == self.clip_text {
            return true; // our own copy: keep the paste offset growing
        }
        match serde_json::from_str::<ClipText>(text.trim()) {
            Ok(c) if c.circuitville_parts >= 1 && !c.parts.is_empty() => {
                self.clip_parts = c.parts.into_iter().filter(|p| p.ty != "rpi" && catalog::part(&p.ty).is_some()).collect();
                self.clip_wires = c.wires;
                self.clip_text = text.to_string();
                self.paste_n = 0.0;
                !self.clip_parts.is_empty()
            }
            _ => false,
        }
    }

    pub fn can_paste(&self) -> bool {
        !self.clip_parts.is_empty()
    }

    pub fn select_all(&mut self, sim: &Sim) {
        self.multi = sim.circuit.components.values().filter(|c| c.ty != "rpi").map(|c| c.id.clone()).collect();
        self.selected = self.multi.iter().next().cloned();
        self.selected_wire = None;
    }

    /// Copy and paste the selection in one step, without touching the clipboard.
    pub fn duplicate_selection(&mut self, sim: &mut Sim) {
        let (parts, wires, n, text) = (self.clip_parts.clone(), self.clip_wires.clone(), self.paste_n, self.clip_text.clone());
        let ids: Vec<String> = self.selection_ids().into_iter().filter(|i| sim.circuit.components.get(i).map(|c| c.ty != "rpi").unwrap_or(false)).collect();
        if ids.is_empty() {
            return;
        }
        self.clip_parts = ids.iter().filter_map(|i| sim.circuit.components.get(i).cloned()).collect();
        let has = |ep: &str| ids.iter().any(|i| split_ep(ep).0 == i);
        self.clip_wires = sim.circuit.wires.values().filter(|w| has(&w.a) && has(&w.b)).map(|w| (w.a.clone(), w.b.clone())).collect();
        self.paste_n = 0.0;
        self.paste(sim);
        // the clipboard keeps what the user copied before
        self.clip_parts = parts;
        self.clip_wires = wires;
        self.paste_n = n;
        self.clip_text = text;
    }

    /// Paste the copied group, offset a little more each time, wires between the copies included.
    pub fn paste(&mut self, sim: &mut Sim) {
        if self.clip_parts.is_empty() {
            return;
        }
        self.paste_n += 1.0;
        let off = 40.0 * self.paste_n;
        let parts = self.clip_parts.clone();
        let wires = self.clip_wires.clone();
        let mut map = std::collections::HashMap::new();
        sim.edit(|c| {
            for p in &parts {
                if let Some(n) = c.add_component(&p.ty, snap(p.x + off), snap(p.y + off), Some(&p.params), None, None) {
                    if let Some(nc) = c.components.get_mut(&n) {
                        nc.flip = p.flip;
                    }
                    map.insert(p.id.clone(), n);
                }
            }
            let re = |ep: &str, map: &std::collections::HashMap<String, String>| {
                let (cid, port) = split_ep(ep);
                map.get(cid).map(|n| format!("{n}.{port}"))
            };
            for (a, b) in &wires {
                if let (Some(a), Some(b)) = (re(a, &map), re(b, &map)) {
                    c.add_wire(&a, &b);
                }
            }
        });
        self.multi = map.values().cloned().collect();
        self.selected = self.multi.iter().next().cloned();
        self.selected_wire = None;
    }

    pub fn delete_selection(&mut self, sim: &mut Sim) {
        if self.multi.len() > 1 {
            let ids: Vec<String> = self.multi.iter().filter(|i| !sim.locked.contains(*i) && sim.circuit.components.get(*i).map(|c| c.ty != "rpi").unwrap_or(false)).cloned().collect();
            if !ids.is_empty() {
                sim.edit(|c| {
                    for i in &ids {
                        c.remove_component(i);
                    }
                });
            }
            self.multi.clear();
            self.selected = None;
            return;
        }
        self.multi.clear();
        if self.selected.as_ref().map(|i| sim.locked.contains(i)).unwrap_or(false) {
            return;
        }
        if let Some(id) = self.selected.take() {
            sim.edit(|c| c.remove_component(&id));
        } else if let Some(w) = self.selected_wire.take() {
            sim.edit(|c| {
                c.wires.remove(&w);
            });
        }
    }

    pub fn duplicate(&mut self, sim: &mut Sim, id: &str) {
        let Some(src) = sim.circuit.components.get(id).cloned() else { return };
        if src.ty == "rpi" {
            return;
        }
        let new = sim.edit(|c| c.add_component(&src.ty, src.x + 40.0, src.y + 60.0, Some(&src.params), None, None));
        if let Some(n) = new {
            sim.circuit.components.get_mut(&n).map(|c| c.flip = src.flip);
            self.selected = Some(n);
        }
    }
}
