//! The breadboard view: board, rails, inserted parts, modules and jumpers, with a numbered build guide and a live check.

use super::app::CircuitvilleApp;
use super::draw::{chip, glow, resistor_bands};
use super::theme::*;
use crate::breadboard::{self, BbLayout};
use crate::model::param_s;
use crate::sim::Sim;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind};
use std::collections::HashMap;

const P: f32 = 20.0;
const BX: f32 = 310.0;
const BY: f32 = 70.0;

pub struct BbState {
    pub pan: egui::Vec2,
    pub zoom: f32,
    pub hi_part: Option<String>,
    pub hi_wire: Option<usize>,
    pub rev: u64,
    pub lay: Option<Result<std::sync::Arc<BbLayout>, String>>,
    /// whether the part being dragged may move to the offset under the pointer (part, columns, rows, revision)
    pub ghost_ok: Option<((String, i32, i32, u64), bool)>,
    pub problems: Vec<String>,
    pub fit: bool,
    pub done: Vec<bool>,
    pub drag: Option<BbDrag>,
    pub sel_part: Option<String>,
    pub sel_wire: Option<usize>,
    pub guide_open: bool,
}

#[derive(Clone, Debug)]
pub enum BbDrag {
    Part { id: String, start: Pos2 },
    Wire { from: String },
    Pan,
}

impl Default for BbState {
    fn default() -> Self {
        BbState { pan: vec2(10.0, 10.0), zoom: 0.8, hi_part: None, hi_wire: None, rev: u64::MAX, lay: None, ghost_ok: None, problems: vec![], fit: true, done: vec![], drag: None, sel_part: None, sel_wire: None, guide_open: true }
    }
}

fn hexc(s: &str) -> Color32 {
    let h = s.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255);
    Color32::from_rgb(p(0), p(2), p(4))
}

fn row_y(r: char) -> f32 {
    let i = "abcdefghij".find(r).unwrap_or(0) as f32;
    if i < 5.0 { BY + 3.0 * P + i * P } else { BY + 3.0 * P + 5.0 * P + 30.0 + (i - 5.0) * P }
}
fn col_x(c: usize) -> f32 {
    BX + 24.0 + (c as f32 - 1.0) * P
}
fn rail_y(r: &str) -> f32 {
    match r {
        "T+" => BY,
        "T-" => BY + P,
        "B+" => BY + 3.0 * P + 5.0 * P + 30.0 + 5.0 * P + P * 0.6,
        _ => BY + 3.0 * P + 5.0 * P + 30.0 + 5.0 * P + P * 1.6,
    }
}

struct Geo {
    nc: usize,
    pos: HashMap<String, Pos2>,
    mods: Vec<(String, Rect)>,
}

fn geo(lay: &BbLayout, c: &crate::model::Circuit) -> Geo {
    let nc = (((lay.columns_used + 3) as f32 / 5.0).ceil() as usize * 5).clamp(15, 30);
    let mut pos = HashMap::new();
    if lay.has_pi {
        for q in crate::pins::pins() {
            pos.insert(format!("pi:{}", q.port), pos2(66.0 + if q.right { 128.0 } else { 0.0 }, BY + q.row as f32 * 16.0 + 22.0));
        }
    }
    let mx = BX + nc as f32 * P + 90.0;
    let mut my = BY;
    let mut mods = vec![];
    for m in lay.parts.iter().filter(|p| !p.inserted) {
        let h = 30.0 + m.pins.len() as f32 * 16.0;
        mods.push((m.id.clone(), Rect::from_min_size(pos2(mx, my), vec2(150.0, h))));
        for (i, v) in m.pins.iter().enumerate() {
            pos.insert(v.hole.clone(), pos2(mx, my + 34.0 + i as f32 * 16.0));
        }
        my += h + 18.0;
    }
    let _ = c;
    Geo { nc, pos, mods }
}

fn hole_pos(g: &Geo, h: &str) -> Pos2 {
    if h.starts_with("pi:") || h.starts_with("m:") {
        return g.pos.get(h).copied().unwrap_or(pos2(0.0, 0.0));
    }
    if let Some((r, i)) = h.split_once(':') {
        let n = i.parse::<f32>().unwrap_or(1.0) - 1.0;
        return pos2(BX + 18.0 + (n + (n / 5.0).floor()) * P * 0.9, rail_y(r));
    }
    let (col, row) = h.split_at(h.len() - 1);
    pos2(col_x(col.parse().unwrap_or(1)), row_y(row.chars().next().unwrap_or('a')))
}

impl CircuitvilleApp {
    pub fn breadboard_view(&mut self, ui: &mut egui::Ui, sim: &mut Sim, t: f64) {
        // (re)compute the layout when the circuit changed
        if self.bb.rev != sim.revision {
            self.bb.rev = sim.revision;
            let lay = breadboard::layout(&sim.circuit);
            self.bb.problems = lay.as_ref().ok().map(|l| breadboard::verify(l, &sim.circuit)).unwrap_or_default();
            if let Ok(l) = &lay {
                self.bb.done.resize(l.steps.len(), false);
                self.bb.done.truncate(l.steps.len());
            }
            self.bb.lay = Some(lay.map(std::sync::Arc::new));
            self.bb.fit = true;
            // jumper selections are indices into the old layout: they would point at a different wire now
            self.bb.sel_wire = None;
            self.bb.hi_wire = None;
            if self.bb.sel_part.as_ref().map(|p| !sim.circuit.components.contains_key(p)).unwrap_or(false) {
                self.bb.sel_part = None;
            }
        }
        let avail = ui.available_rect_before_wrap();
        let (resp, painter) = ui.allocate_painter(avail.size(), Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, Color32::from_rgb(0x12, 0x16, 0x1e));
        let panel_w = if self.bb.guide_open { 330.0f32.min(rect.width() * 0.4) } else { 0.0 };
        let view = Rect::from_min_max(rect.min, pos2(rect.max.x - panel_w, rect.max.y));
        let clip = painter.with_clip_rect(view);
        let Some(Ok(lay)) = self.bb.lay.clone() else {
            let msg = match &self.bb.lay { Some(Err(e)) => e.clone(), _ => "Add some parts on the Circuit view, then come back here.".into() };
            painter.text(view.center(), Align2::CENTER_CENTER, msg, FontId::proportional(16.0), MUTED);
            return;
        };
        if lay.parts.is_empty() {
            painter.text(view.center(), Align2::CENTER_CENTER, "Add some parts on the Circuit view, then come back here.", FontId::proportional(16.0), MUTED);
            return;
        }
        let g = geo(&lay, &sim.circuit);
        if self.bb.fit {
            let (w, h) = (BX + g.nc as f32 * P + 90.0 + 170.0 + 20.0, 420.0);
            let z = (view.width() / w).min(view.height() / h).clamp(0.3, 1.4);
            self.bb.zoom = z;
            self.bb.pan = vec2((view.width() - w * z) / 2.0, (view.height() - h * z) / 2.0 - 20.0 * z);
            self.bb.fit = false;
        }
        let z0 = self.bb.zoom;
        let o0 = view.min + self.bb.pan;
        let to_world = |sp: Pos2| -> Pos2 { pos2((sp.x - o0.x) / z0, (sp.y - o0.y) / z0) };
        let pointer = ui.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));
        let (pressed, released, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.primary_down()));
        // what is under the pointer?
        let part_centre = |part: &breadboard::BbPart| -> Pos2 {
            let pts: Vec<Pos2> = part.pins.iter().map(|v| hole_pos(&g, &v.hole)).collect();
            let n = pts.len() as f32;
            pos2(pts.iter().map(|p| p.x).sum::<f32>() / n, pts.iter().map(|p| p.y).sum::<f32>() / n - if pts.len() == 2 { 0.0 } else { 8.0 })
        };
        let mut hover_part_id: Option<String> = None;
        let mut hover_node: Option<String> = None;
        let mut hover_wire_idx: Option<usize> = None;
        if let Some(sp) = pointer.filter(|p| view.contains(*p) && resp.hovered()) {
            let w = to_world(sp);
            // nodes (pi pins, module pins, rails, strip holes)
            let mut best = (f32::MAX, String::new());
            let mut consider = |name: String, p: Pos2| {
                let d = (p - w).length();
                if d < best.0 {
                    best = (d, name);
                }
            };
            for q in crate::pins::pins().iter().filter(|_| lay.has_pi) {
                consider(format!("pi:{}", q.port), hole_pos(&g, &format!("pi:{}", q.port)));
            }
            for m in lay.parts.iter().filter(|p| !p.inserted) {
                for v in &m.pins {
                    consider(v.hole.clone(), hole_pos(&g, &v.hole));
                }
            }
            for r in ["T+", "T-", "B+", "B-"] {
                for i in 1..=(g.nc * 5 / 6) {
                    let nm = format!("{r}:{i}");
                    consider(nm.clone(), hole_pos(&g, &nm));
                }
            }
            for col in 1..=g.nc {
                for r in "abcdefghij".chars() {
                    consider(format!("{col}{r}"), pos2(col_x(col), row_y(r)));
                }
            }
            if best.0 < 9.0 {
                hover_node = Some(best.1);
            }
            for part in lay.parts.iter().filter(|p| p.inserted) {
                if (part_centre(part) - w).length() < 13.0 {
                    hover_part_id = Some(part.id.clone());
                }
            }
            if hover_part_id.is_none() && hover_node.is_none() {
                // wires: distance to the sampled curve
                let mut best_w = (7.0 / z0, None);
                for (i, wr) in lay.wires.iter().enumerate() {
                    let (a, b) = (hole_pos(&g, &wr.a), hole_pos(&g, &wr.b));
                    let sag = (24.0 + (a.x - b.x).abs() * 0.15).min(70.0);
                    let dir = if a.x < b.x { 1.0 } else { -1.0 };
                    let (c1, c2) = (a + vec2(dir * sag, 0.0), b + vec2(-dir * sag, 0.0));
                    for k in 0..=24 {
                        let t = k as f32 / 24.0;
                        let u = 1.0 - t;
                        let pt = (a.to_vec2() * u * u * u + c1.to_vec2() * 3.0 * u * u * t + c2.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2();
                        let d = (pt - w).length();
                        if d < best_w.0 {
                            best_w = (d, Some(i));
                        }
                    }
                }
                hover_wire_idx = best_w.1;
            }
        }
        if pressed && resp.hovered() && pointer.map(|p| view.contains(p)).unwrap_or(false) {
            let sp = pointer.unwrap();
            if let Some(id) = hover_part_id.clone() {
                self.bb.sel_part = Some(id.clone());
                self.bb.sel_wire = None;
                self.bb.drag = Some(BbDrag::Part { id, start: to_world(sp) });
            } else if let Some(n) = hover_node.clone() {
                self.bb.sel_part = None;
                self.bb.sel_wire = None;
                self.bb.drag = Some(BbDrag::Wire { from: n });
            } else {
                self.bb.sel_part = None;
                self.bb.sel_wire = hover_wire_idx;
                self.bb.drag = Some(BbDrag::Pan);
            }
        }
        if let Some(BbDrag::Pan) = self.bb.drag {
            if down {
                self.bb.pan += ui.input(|i| i.pointer.delta());
            }
        }
        let mut ghost: Option<(String, i32, i32, bool)> = None;
        if let (Some(BbDrag::Part { id, start }), Some(sp)) = (self.bb.drag.clone(), pointer) {
            let w = to_world(sp);
            let (dc, dr) = (((w.x - start.x) / P).round() as i32, ((w.y - start.y) / P).round() as i32);
            // trying the move clones the circuit: do it once per new grid offset, not every frame of the drag
            let key = (id.clone(), dc, dr, sim.revision);
            let ok = match &self.bb.ghost_ok {
                Some((k, ok)) if *k == key => *ok,
                _ => {
                    let mut tmp = sim.circuit.clone();
                    let ok = breadboard::move_part(&mut tmp, &lay, &id, dc, dr).is_ok();
                    self.bb.ghost_ok = Some((key, ok));
                    ok
                }
            };
            ghost = Some((id, dc, dr, ok));
        }
        if released {
            let drag = self.bb.drag.take();
            match drag {
                Some(BbDrag::Part { id, .. }) => {
                    if let Some((_, dc, dr, _)) = ghost.clone() {
                        if dc != 0 || dr != 0 {
                            let r = sim.edit(|c| breadboard::move_part(c, &lay, &id, dc, dr));
                            match r {
                                Ok(m) => self.toast(t, m),
                                Err(e) => self.toast(t, e),
                            }
                        }
                    }
                }
                Some(BbDrag::Wire { from }) => {
                    if let Some(to) = hover_node.clone() {
                        if to != from {
                            let r = sim.edit(|c| breadboard::connect_nodes(c, &lay, &from, &to));
                            match r {
                                Ok(m) => self.toast(t, m),
                                Err(e) => self.toast(t, e),
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // delete
        if !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            if let Some(id) = self.bb.sel_part.take() {
                if sim.locked.contains(&id) {
                    self.toast(t, "This part belongs to the level and cannot be removed");
                } else {
                    sim.edit(|c| c.remove_component(&id));
                }
            } else if let Some(wi) = self.bb.sel_wire.take() {
                match sim.edit(|c| breadboard::remove_jumper(c, &lay, wi)) {
                    Ok(m) => self.toast(t, m),
                    Err(e) => self.toast(t, e),
                }
            }
        }
        // parts dropped from the palette
        if let Some(payload) = resp.dnd_release_payload::<String>() {
            if let Some(n) = hover_node.clone().filter(|n| !n.contains(':')) {
                let ty = (*payload).clone();
                match sim.edit(|c| breadboard::place_part(c, &lay, &ty, &n)) {
                    Ok(m) => self.toast(t, m),
                    Err(e) => self.toast(t, e),
                }
            } else {
                self.toast(t, "Drop the part onto the board's holes.");
            }
        }
        if resp.hovered() {
            let sc = ui.input(|i| i.smooth_scroll_delta.y);
            if sc.abs() > 0.0 {
                let f = (sc * 0.0018).exp();
                let nz = (self.bb.zoom * f).clamp(0.3, 2.5);
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                    let rel = p - view.min;
                    self.bb.pan = rel - (rel - self.bb.pan) * (nz / self.bb.zoom);
                }
                self.bb.zoom = nz;
            }
        }
        let z = self.bb.zoom;
        let o = view.min + self.bb.pan;
        let s = |p: Pos2| o + vec2(p.x * z, p.y * z);
        let hi_part = self.bb.hi_part.clone().or(self.bb.sel_part.clone()).or(hover_part_id.clone());
        let hi_wire = self.bb.hi_wire.or(self.bb.sel_wire);
        let dim = hi_part.is_some() || hi_wire.is_some();
        // board
        let bw = g.nc as f32 * P + 48.0;
        let bh = 3.0 * P + 5.0 * P + 30.0 + 5.0 * P + 3.4 * P + 12.0;
        let board = Rect::from_min_size(s(pos2(BX, BY - 18.0)), vec2(bw, bh) * z);
        clip.rect_filled(board.translate(vec2(0.0, 5.0)), CornerRadius::same((10.0 * z) as u8), Color32::from_black_alpha(100));
        clip.rect_filled(board, CornerRadius::same((10.0 * z) as u8), Color32::from_rgb(0xe8, 0xe2, 0xd0));
        clip.rect_stroke(board, CornerRadius::same((10.0 * z) as u8), Stroke::new(1.5, Color32::from_rgb(0xb8, 0xb0, 0x9a)), StrokeKind::Inside);
        clip.rect_filled(Rect::from_min_size(s(pos2(BX + 6.0, BY + 3.0 * P + 5.0 * P - 6.0)), vec2(bw - 12.0, 22.0) * z), 2.0, Color32::from_rgb(0xd6, 0xcf, 0xba));
        let hole = |p: Pos2, col: Color32| clip.circle_filled(s(p), 2.4 * z, col);
        for (r, col) in [("T+", Color32::from_rgb(0xef, 0x44, 0x44)), ("T-", Color32::from_rgb(0x3b, 0x82, 0xf6)), ("B+", Color32::from_rgb(0xef, 0x44, 0x44)), ("B-", Color32::from_rgb(0x3b, 0x82, 0xf6))] {
            clip.rect_filled(Rect::from_min_size(s(pos2(BX + 8.0, rail_y(r) - 8.0)), vec2(bw - 16.0, 2.0) * z), 0.0, col);
            clip.text(s(pos2(BX + 14.0, rail_y(r) - 1.0)), Align2::CENTER_CENTER, if r.ends_with('+') { "+" } else { "−" }, FontId::proportional(11.0 * z), col);
            for i in 1..=((g.nc * 5 / 6) as usize) {
                hole(hole_pos(&g, &format!("{r}:{i}")), Color32::from_rgb(0x55, 0x50, 0x44));
            }
        }
        for c in 1..=g.nc {
            if c == 1 || c % 5 == 0 {
                clip.text(s(pos2(col_x(c), row_y('a') - 12.0)), Align2::CENTER_CENTER, c.to_string(), FontId::proportional(9.0 * z), Color32::from_rgb(0x7a, 0x73, 0x5f));
            }
            for r in "abcdefghij".chars() {
                hole(pos2(col_x(c), row_y(r)), Color32::from_rgb(0x55, 0x50, 0x44));
            }
        }
        for r in "abcdefghij".chars() {
            clip.text(s(pos2(BX + 10.0, row_y(r))), Align2::CENTER_CENTER, r.to_string(), FontId::proportional(9.0 * z), Color32::from_rgb(0x7a, 0x73, 0x5f));
        }
        // Raspberry Pi header
        if lay.has_pi {
            let r = Rect::from_min_size(s(pos2(36.0, BY - 18.0)), vec2(250.0, 18.0 + 20.0 * 16.0 + 14.0) * z);
            clip.rect_filled(r, CornerRadius::same((8.0 * z) as u8), Color32::from_rgb(0x0f, 0x5e, 0x45));
            clip.text(s(pos2(161.0, BY - 8.0)), Align2::CENTER_CENTER, "Raspberry Pi header", FontId::proportional(11.0 * z), Color32::WHITE);
            let used: std::collections::HashSet<&str> = lay.wires.iter().flat_map(|w| [w.a.as_str(), w.b.as_str()]).filter(|h| h.starts_with("pi:")).collect();
            for q in crate::pins::pins() {
                let key = format!("pi:{}", q.port);
                let p = hole_pos(&g, &key);
                let col = match q.kind { crate::pins::PinKind::Gpio => Color32::from_rgb(0x60, 0xa5, 0xfa), crate::pins::PinKind::V3 => Color32::from_rgb(0xfb, 0x92, 0x3c), crate::pins::PinKind::V5 => Color32::from_rgb(0xf8, 0x71, 0x71), _ => Color32::from_rgb(0x9c, 0xa3, 0xaf) };
                clip.circle_filled(s(p), 3.4 * z, col);
                let on = used.contains(key.as_str());
                clip.text(s(p + vec2(if q.right { -8.0 } else { 8.0 }, 0.0)), if q.right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, format!("{} {}", q.phys, q.name), FontId::proportional(9.0 * z), if on { Color32::WHITE } else { Color32::from_rgb(0x9f, 0xc8, 0xb4) });
            }
        }
        // modules
        for (id, r0) in &g.mods {
            let Some(m) = lay.parts.iter().find(|p| &p.id == id) else { continue };
            let on = hi_part.as_deref() == Some(id.as_str());
            let r = Rect::from_min_size(s(r0.min), r0.size() * z);
            clip.rect_filled(r, CornerRadius::same((8.0 * z) as u8), if on { Color32::from_rgb(0x1e, 0x3a, 0x8a) } else { Color32::from_rgb(0x1f, 0x29, 0x37) });
            clip.rect_stroke(r, CornerRadius::same((8.0 * z) as u8), Stroke::new(if on { 2.5 } else { 1.2 }, if on { AMBER } else { Color32::from_rgb(0x4b, 0x55, 0x63) }), StrokeKind::Inside);
            clip.text(r.min + vec2(12.0, 14.0) * z, Align2::LEFT_CENTER, &m.name, FontId::proportional(12.0 * z), Color32::WHITE);
            clip.text(r.min + vec2(12.0, 28.0) * z, Align2::LEFT_CENTER, &m.title, FontId::proportional(9.5 * z), Color32::from_rgb(0xcb, 0xd5, 0xe1));
            for v in &m.pins {
                let p = s(hole_pos(&g, &v.hole));
                clip.circle_filled(p, 3.5 * z, Color32::from_rgb(0xfb, 0xbf, 0x24));
                clip.text(p + vec2(10.0 * z, 0.0), Align2::LEFT_CENTER, &v.label, FontId::proportional(9.5 * z), Color32::from_rgb(0xe5, 0xe7, 0xeb));
            }
        }
        // parts on the board
        for part in lay.parts.iter().filter(|p| p.inserted) {
            let on = hi_part.as_deref() == Some(part.id.as_str());
            let a = if dim && !on { 0.35 } else { 1.0 };
            let pts: Vec<Pos2> = part.pins.iter().map(|v| s(hole_pos(&g, &v.hole))).collect();
            let n = pts.len() as f32;
            let c = pos2(pts.iter().map(|p| p.x).sum::<f32>() / n, pts.iter().map(|p| p.y).sum::<f32>() / n - if pts.len() == 2 { 0.0 } else { 8.0 * z });
            let lead = alpha(Color32::from_rgb(0x9c, 0xa3, 0xaf), a);
            for p in &pts {
                clip.line_segment([*p, c], Stroke::new(2.0 * z.max(0.6), lead));
            }
            // the layout was computed before this frame's edits: a part deleted just now is simply skipped
            let Some(comp) = sim.circuit.components.get(&part.id) else { continue };
            let live = sim.eval.as_ref().and_then(|e| e.comps.get(&part.id));
            match part.ty.as_str() {
                "resistor" => {
                    let body = Rect::from_center_size(c, vec2(30.0, 11.0) * z);
                    clip.rect_filled(body, CornerRadius::same((5.0 * z) as u8), alpha(Color32::from_rgb(0xd9, 0xc4, 0x9a), a));
                    for (i, col) in resistor_bands(crate::model::param_f(&comp.params, "ohms")).iter().enumerate() {
                        let x = body.min.x + (5.0 + i as f32 * 5.5) * z;
                        clip.rect_filled(Rect::from_min_size(pos2(x, body.min.y), vec2(2.6 * z, body.height())), 0.0, alpha(*col, a));
                    }
                }
                "led" | "diode" | "schottky_1n5819" | "zener_diode" => {
                    let col = if part.ty == "led" { rgb3(crate::parts::led_color(param_s(&comp.params, "color")).1) } else { Color32::from_rgb(0x44, 0x44, 0x4c) };
                    let b = live.map(|l| l.brightness as f32).unwrap_or(0.0);
                    if b > 0.02 {
                        glow(&clip, c, 26.0 * z, col, b);
                    }
                    clip.circle_filled(c, 8.5 * z, alpha(mix(Color32::from_rgb(0x2a, 0x30, 0x3c), col, 0.35 + 0.65 * b), a));
                    clip.circle_stroke(c, 8.5 * z, Stroke::new(1.5, alpha(col, a)));
                    if part.ty == "led" {
                        let plus = s(hole_pos(&g, &part.pins[0].hole));
                        clip.text(plus + (c - plus) * 0.0 + vec2(0.0, -12.0 * z), Align2::CENTER_CENTER, "+", FontId::proportional(10.0 * z), alpha(Color32::from_rgb(0x44, 0x44, 0x44), a));
                    }
                }
                _ => {
                    let w = 44.0 * z;
                    let r = Rect::from_center_size(c, vec2(w, 16.0 * z));
                    clip.rect_filled(r, CornerRadius::same((4.0 * z) as u8), alpha(Color32::from_rgb(0x2a, 0x33, 0x44), a));
                    clip.rect_stroke(r, CornerRadius::same((4.0 * z) as u8), Stroke::new(1.0, alpha(Color32::from_rgb(0x9c, 0xa3, 0xaf), a)), StrokeKind::Inside);
                    clip.text(r.center(), Align2::CENTER_CENTER, &part.name, FontId::proportional(9.5 * z), alpha(Color32::WHITE, a));
                }
            }
            if on {
                clip.circle_stroke(c, 24.0 * z, Stroke::new(2.5, AMBER));
            }
            if part.ty != "resistor" && part.ty != "led" && !part.name.is_empty() && !matches!(part.ty.as_str(), "diode" | "schottky_1n5819" | "zener_diode") {
                // name already drawn inside the box
            } else {
                clip.text(c + vec2(0.0, 16.0 * z), Align2::CENTER_CENTER, &part.name, FontId::proportional(9.5 * z), alpha(Color32::from_rgb(0x4a, 0x44, 0x35), a));
            }
        }
        // jumper wires on top
        for (i, w) in lay.wires.iter().enumerate() {
            let (a, b) = (s(hole_pos(&g, &w.a)), s(hole_pos(&g, &w.b)));
            let on = hi_wire == Some(i);
            let fade = if dim && !on { 0.25 } else { 1.0 };
            let col = alpha(hexc(&w.color), fade);
            let sag = (24.0 + (a.x - b.x).abs() / z * 0.15).min(70.0) * z;
            let dir = if a.x < b.x { 1.0 } else { -1.0 };
            let (c1, c2) = (a + vec2(dir * sag, 0.0), b + vec2(-dir * sag, 0.0));
            let pts: Vec<Pos2> = (0..=24).map(|k| {
                let t = k as f32 / 24.0;
                let u = 1.0 - t;
                (a.to_vec2() * u * u * u + c1.to_vec2() * 3.0 * u * u * t + c2.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2()
            }).collect();
            clip.add(Shape::line(pts.clone(), Stroke::new(if on { 6.0 } else { 4.0 } * z.max(0.7) + 2.0, Color32::from_black_alpha((90.0 * fade) as u8))));
            clip.add(Shape::line(pts, Stroke::new(if on { 5.0 } else { 3.0 } * z.max(0.7), col)));
            for e in [a, b] {
                clip.circle_filled(e, 3.4 * z.max(0.7), col);
            }
        }
        if let Some((id, dc, dr, ok)) = &ghost {
            if let Some(part) = lay.parts.iter().find(|p| &p.id == id) {
                for v in &part.pins {
                    if let Some((col, row)) = v.hole.len().checked_sub(1).and_then(|n| v.hole[..n].parse::<usize>().ok().map(|c| (c, v.hole.chars().last().unwrap()))) {
                        let nc = col as i32 + dc;
                        let nr = "abcdefghij".find(row).unwrap() as i32 + dr;
                        if (1..=30).contains(&nc) && (0..10).contains(&nr) {
                            let p = s(pos2(col_x(nc as usize), row_y("abcdefghij".chars().nth(nr as usize).unwrap())));
                            clip.circle_stroke(p, 6.0 * z, Stroke::new(2.5, if *ok { accent() } else { red() }));
                        }
                    }
                }
            }
        }
        if let (Some(BbDrag::Wire { from }), Some(sp)) = (&self.bb.drag, pointer) {
            let a = s(hole_pos(&g, from));
            let tgt = hover_node.as_ref().map(|n| s(hole_pos(&g, n))).unwrap_or(sp);
            clip.line_segment([a, tgt], Stroke::new(3.0, alpha(if hover_node.is_some() { accent() } else { Color32::WHITE }, 0.9)));
            clip.circle_filled(tgt, 4.5, if hover_node.is_some() { accent() } else { Color32::WHITE });
        } else if let (Some(n), None) = (&hover_node, &self.bb.drag) {
            clip.circle_stroke(s(hole_pos(&g, n)), 6.0 * z, Stroke::new(2.0, alpha(accent(), 0.9)));
        }
        let _ = (t, chip);
        // guide toggle
        egui::Area::new(egui::Id::unique("bb_toggle")).fixed_pos(pos2(rect.max.x - panel_w - 96.0, rect.min.y + 10.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
            if ui.add(egui::Button::new(RichText::new(if self.bb.guide_open { "Hide guide ▸" } else { "◂ Build guide" }).size(12.5)).corner_radius(CornerRadius::same(12))).clicked() {
                self.bb.guide_open = !self.bb.guide_open;
                self.bb.fit = true;
            }
        });
        if !self.bb.guide_open {
            return;
        }
        // side panel
        egui::Area::new(egui::Id::unique("bb_side")).fixed_pos(pos2(rect.max.x - panel_w, rect.min.y)).order(egui::Order::Middle).show(ui.ctx(), |ui| {
            let area_rect = Rect::from_min_size(pos2(rect.max.x - panel_w, rect.min.y), vec2(panel_w, rect.height()));
            ui.set_clip_rect(area_rect);
            ui.allocate_ui_with_layout(area_rect.size(), egui::Layout::top_down(egui::Align::Min), |ui| {
              egui::Frame::new().fill(BG1).stroke(Stroke::new(1.0, LINE)).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
                ui.set_width((panel_w - 26.0).max(0.0));
                ui.set_height((rect.height() - 22.0).max(0.0));
                ui.label(RichText::new("Build guide").size(17.0).strong().color(Color32::WHITE));
                if self.bb.problems.is_empty() {
                    ui.label(RichText::new("✓ This layout matches your circuit").color(accent()).size(12.5));
                } else {
                    for p in &self.bb.problems {
                        ui.label(RichText::new(format!("⚠ {p}")).color(AMBER).size(12.0));
                    }
                }
                ui.add_space(4.0);
                ui.label(RichText::new("YOU NEED").size(10.5).strong().color(FAINT));
                for (k, n) in &lay.bom {
                    ui.label(RichText::new(format!("{n} ×  {k}")).size(13.0).color(TEXT));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("STEPS").size(10.5).strong().color(FAINT));
                    let done = self.bb.done.iter().filter(|d| **d).count();
                    ui.label(RichText::new(format!("{done}/{}", lay.steps.len())).size(11.5).color(MUTED));
                    if ui.small_button("Export…").on_hover_text("Save this guide as a Markdown file").clicked() {
                        if super::shell::native_dialogs() {
                            self.queue(super::shell::Cmd::ExportGuide);
                        } else {
                            let title = sim.project.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| "My circuit".into());
                            let md = breadboard::guide_markdown(&title, &lay, &self.bb.problems);
                            let dir = crate::profile::default_root().join("guides");
                            let safe: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
                            let path = dir.join(format!("{safe}.md"));
                            match super::prefs::write_atomic(&path, md.as_bytes()) {
                                Ok(_) => self.toast(t, format!("Saved {}", path.display())),
                                Err(e) => self.toast(t, format!("Could not save: {e}")),
                            }
                        }
                    }
                });
                let mut hover_part = None;
                let mut hover_wire = None;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, st) in lay.steps.iter().enumerate() {
                        let done = self.bb.done.get(i).copied().unwrap_or(false);
                        let r = egui::Frame::new().fill(if done { Color32::TRANSPARENT } else { BG2 }).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_top(|ui| {
                                let (c, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                                ui.painter().circle_stroke(c.center(), 8.0, Stroke::new(1.5, if done { accent() } else { FAINT }));
                                if done {
                                    super::icons::paint(ui.painter(), c.center(), 10.0, super::icons::Icon::Check, accent());
                                }
                                if resp.clicked() {
                                    if let Some(d) = self.bb.done.get_mut(i) {
                                        *d = !*d;
                                    }
                                }
                                ui.add(egui::Label::new(RichText::new(format!("{}. {}", i + 1, st.text)).size(12.5).color(if done { FAINT } else { TEXT })).wrap());
                            });
                        });
                        if r.response.hovered() {
                            hover_part = st.part.clone();
                            hover_wire = st.wire;
                        }
                    }
                });
                self.bb.hi_part = hover_part;
                self.bb.hi_wire = hover_wire;
              });
            });
        });
    }
}
