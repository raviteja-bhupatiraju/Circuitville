//! Part artwork: hand-drawn symbols (resistor, LED, Pi board) plus the bundled SVG symbols, and shared painting helpers.

use super::theme::*;
use crate::catalog::{self, PartDef};
use crate::model::{param_f, param_s, Comp};
use crate::parts::{self, Live, Shape as LiveShape};
use crate::pins::{self, PinKind};
use crate::sim::Sim;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// World -> screen transform.
#[derive(Clone, Copy)]
pub struct Xf {
    pub origin: Pos2,
    pub pan: Vec2,
    pub zoom: f32,
}

impl Xf {
    pub fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x * self.zoom + self.pan.x, y * self.zoom + self.pan.y)
    }
    pub fn p(&self, p: Pos2) -> Pos2 {
        self.pt(p.x, p.y)
    }
    pub fn inv(&self, s: Pos2) -> Pos2 {
        let v = s - self.origin - self.pan;
        pos2(v.x / self.zoom, v.y / self.zoom)
    }
}

pub fn comp_size(c: &Comp) -> Vec2 {
    if c.ty == "rpi" {
        return vec2(300.0, 460.0);
    }
    catalog::part(&c.ty).map(|d| vec2(d.size[0], d.size[1])).unwrap_or(vec2(80.0, 40.0))
}

/// Port position relative to the part's top-left corner (mirrored when flipped).
pub fn port_local(c: &Comp, port: &str) -> Option<Vec2> {
    let size = comp_size(c);
    let (x, y) = if c.ty == "rpi" {
        let i = pins::port_info(port)?;
        (if i.right { 300.0 } else { 0.0 }, 56.0 + i.row as f32 * 20.0)
    } else {
        let p = catalog::part(&c.ty)?.port(port)?;
        (p.x, p.y)
    };
    Some(vec2(if c.flip { size.x - x } else { x }, y))
}

pub fn port_world(c: &Comp, port: &str) -> Option<Pos2> {
    port_local(c, port).map(|l| pos2(c.x + l.x, c.y + l.y))
}

pub fn comp_rect_world(c: &Comp) -> Rect {
    Rect::from_min_size(pos2(c.x, c.y), comp_size(c))
}

/// Exit direction of a port (unit vector), used to route wires.
pub fn port_dir(c: &Comp, port: &str) -> Vec2 {
    let size = comp_size(c);
    let Some(l) = port_local(c, port) else { return vec2(1.0, 0.0) };
    if l.y <= 1.0 && l.x > 4.0 && l.x < size.x - 4.0 {
        vec2(0.0, -1.0)
    } else if l.y >= size.y - 1.0 && l.x > 4.0 && l.x < size.x - 4.0 {
        vec2(0.0, 1.0)
    } else if l.x < size.x / 2.0 {
        vec2(-1.0, 0.0)
    } else {
        vec2(1.0, 0.0)
    }
}

pub fn svg_image(name: &str) -> Option<egui::Image<'static>> {
    let bytes = catalog::svg_bytes(name)?;
    Some(egui::Image::from_bytes(format!("bytes://sym/{name}.svg"), egui::load::Bytes::Static(bytes)))
}

pub fn has_svg(name: &str) -> bool {
    catalog::svg_bytes(name).is_some()
}

/// Colour of a net by its voltage: 0 V steel-blue, 3.3 V amber, 5 V and above hot coral, negative violet.
pub fn volt_color(v: f64) -> Color32 {
    let cold = Color32::from_rgb(0x4a, 0x6f, 0xa5);
    let v3 = Color32::from_rgb(0xff, 0xb8, 0x4d);
    let v5 = Color32::from_rgb(0xff, 0x6b, 0x5e);
    let v12 = Color32::from_rgb(0xff, 0x4d, 0xa6);
    if v < -0.05 {
        mix(cold, Color32::from_rgb(0xb0, 0x7c, 0xff), (-v / 5.0).min(1.0) as f32)
    } else if v <= 3.3 {
        mix(cold, v3, (v / 3.3) as f32)
    } else if v <= 5.0 {
        mix(v3, v5, ((v - 3.3) / 1.7) as f32)
    } else {
        mix(v5, v12, ((v - 5.0) / 7.0).min(1.0) as f32)
    }
}

/// Glow made of stacked translucent discs.
pub fn glow(p: &Painter, c: Pos2, r: f32, color: Color32, strength: f32) {
    if strength <= 0.01 {
        return;
    }
    for i in 0..7 {
        let t = i as f32 / 6.0;
        let rr = r * (1.0 - t * 0.75);
        p.circle_filled(c, rr, alpha(color, strength * (0.05 + 0.06 * t)));
    }
    p.circle_filled(c, r * 0.2, alpha(Color32::WHITE, strength * 0.55));
}

pub fn resistor_bands(ohms: f64) -> [Color32; 4] {
    const COL: [Color32; 10] = [
        Color32::from_rgb(20, 20, 20), Color32::from_rgb(120, 70, 30), Color32::from_rgb(220, 50, 40), Color32::from_rgb(250, 140, 40), Color32::from_rgb(245, 210, 40),
        Color32::from_rgb(60, 170, 70), Color32::from_rgb(50, 110, 230), Color32::from_rgb(150, 80, 200), Color32::from_rgb(140, 140, 150), Color32::from_rgb(245, 245, 245),
    ];
    let gold = Color32::from_rgb(210, 170, 70);
    if ohms < 1.0 {
        return [COL[0], COL[0], COL[0], gold];
    }
    let mut mult = 0i32;
    let mut v = ohms;
    while v >= 100.0 {
        v /= 10.0;
        mult += 1;
    }
    while v < 10.0 && mult > -2 {
        v *= 10.0;
        mult -= 1;
    }
    let v = v.round() as usize;
    let (d1, d2) = ((v / 10).min(9), (v % 10).min(9));
    let m = if mult < 0 { if mult == -1 { gold } else { Color32::from_rgb(200, 200, 210) } } else { COL[(mult as usize).min(9)] };
    [COL[d1], COL[d2], m, gold]
}

pub fn fmt_ohms(o: f64) -> String {
    if o >= 1e6 { format!("{} MΩ", trim(o / 1e6)) } else if o >= 1e3 { format!("{} kΩ", trim(o / 1e3)) } else { format!("{} Ω", trim(o)) }
}

fn trim(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Local (unflipped) -> screen helper for one part.
struct Local<'a> {
    xf: &'a Xf,
    c: &'a Comp,
    w: f32,
}

impl Local<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        let x = if self.c.flip { self.w - x } else { x };
        self.xf.pt(self.c.x + x, self.c.y + y)
    }
    fn z(&self, v: f32) -> f32 {
        v * self.xf.zoom
    }
}

fn lead(p: &Painter, l: &Local, x1: f32, x2: f32, y: f32, col: Color32) {
    p.line_segment([l.p(x1, y), l.p(x2, y)], Stroke::new(l.z(2.6), col));
}

pub fn draw_resistor(p: &Painter, xf: &Xf, c: &Comp, selected: bool) {
    let l = Local { xf, c, w: 80.0 };
    let metal = Color32::from_rgb(0xb8, 0xc2, 0xd0);
    lead(p, &l, 0.0, 24.0, 20.0, metal);
    lead(p, &l, 56.0, 80.0, 20.0, metal);
    let body = Rect::from_two_pos(l.p(22.0, 11.0), l.p(58.0, 29.0));
    p.rect_filled(body.translate(vec2(0.0, l.z(1.5))), CornerRadius::same((l.z(8.0)) as u8), Color32::from_black_alpha(70));
    p.rect_filled(body, CornerRadius::same((l.z(8.0)) as u8), Color32::from_rgb(0xd9, 0xc4, 0x9a));
    p.rect_filled(Rect::from_two_pos(body.min + vec2(l.z(2.0), l.z(2.0)), pos2(body.max.x - l.z(2.0), body.min.y + l.z(6.0))), CornerRadius::same(l.z(3.0) as u8), Color32::from_white_alpha(40));
    let bands = resistor_bands(param_f(&c.params, "ohms"));
    for (i, col) in bands.iter().enumerate() {
        let x = if i == 3 { 51.0 } else { 29.0 + i as f32 * 6.5 };
        p.rect_filled(Rect::from_two_pos(l.p(x, 11.5), l.p(x + 3.2, 28.5)), 0.0, *col);
    }
    p.rect_stroke(body, CornerRadius::same(l.z(8.0) as u8), Stroke::new(1.0, Color32::from_black_alpha(90)), StrokeKind::Inside);
    if selected {
        p.rect_stroke(body.expand(l.z(4.0)), CornerRadius::same(l.z(10.0) as u8), Stroke::new(1.5, accent()), StrokeKind::Outside);
    }
}

pub fn draw_led(p: &Painter, xf: &Xf, c: &Comp, live: Option<&Live>) {
    let l = Local { xf, c, w: 80.0 };
    let base = parts::led_color(param_s(&c.params, "color")).1;
    let color = if c.ty == "led_ir" { Color32::from_rgb(0xb0, 0x30, 0x5a) } else { rgb3(base) };
    let b = live.map(|l| l.brightness as f32).unwrap_or(0.0);
    let burnt = live.map(|l| l.burnt).unwrap_or(false);
    let metal = Color32::from_rgb(0xb8, 0xc2, 0xd0);
    lead(p, &l, 0.0, 30.0, 20.0, metal);
    lead(p, &l, 50.0, 80.0, 20.0, metal);
    if b > 0.02 {
        glow(p, l.p(40.0, 20.0), l.z(46.0 + 18.0 * b), color, b);
    }
    let tri = vec![l.p(28.0, 7.0), l.p(28.0, 33.0), l.p(52.0, 20.0)];
    let fill = if burnt { Color32::from_rgb(0x30, 0x20, 0x22) } else { mix(alpha(color, 1.0), Color32::from_rgb(0x1d, 0x24, 0x30), 0.72 * (1.0 - b)) };
    p.add(Shape::convex_polygon(tri.clone(), fill, Stroke::new(l.z(2.2), if burnt { red() } else { mix(Color32::from_rgb(0xc9, 0xd2, 0xe0), color, 0.4 + 0.6 * b) })));
    p.line_segment([l.p(52.0, 7.0), l.p(52.0, 33.0)], Stroke::new(l.z(2.6), metal));
    for (x, y) in [(51.0, 5.0), (57.0, 9.0)] {
        let (a, bb) = (l.p(x, y + 3.0), l.p(x + 8.0, y - 5.0));
        let col = alpha(mix(Color32::from_rgb(0x9a, 0xa7, 0xbb), color, b), 0.9);
        p.line_segment([a, bb], Stroke::new(l.z(1.6), col));
        p.add(Shape::convex_polygon(vec![bb, bb + vec2(-l.z(4.0), l.z(0.5)), bb + vec2(-l.z(1.2), l.z(4.0))], col, Stroke::NONE));
    }
    if burnt {
        p.text(l.p(40.0, 20.0), Align2::CENTER_CENTER, "✕", FontId::proportional(l.z(18.0)), red());
    }
}

/// The Raspberry Pi board with its labelled 40-pin header and live pin state.
pub fn draw_pi(p: &Painter, xf: &Xf, c: &Comp, sim: &Sim, selected: bool) {
    let tl = xf.pt(c.x, c.y);
    let br = xf.pt(c.x + 300.0, c.y + 460.0);
    let r = Rect::from_min_max(tl, br);
    let z = xf.zoom;
    let cr = CornerRadius::same((14.0 * z).min(40.0) as u8);
    p.rect_filled(r.translate(vec2(0.0, 6.0 * z)), cr, Color32::from_black_alpha(90));
    // PCB with a soft vertical gradient (two stacked fills)
    p.rect_filled(r, cr, Color32::from_rgb(0x0e, 0x5e, 0x45));
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + r.height() * 0.5)), cr, alpha(Color32::from_rgb(0x1a, 0x7d, 0x5c), 0.55));
    p.rect_stroke(r, cr, Stroke::new(1.5 * z.max(0.6), if selected { accent() } else { Color32::from_rgb(0x08, 0x3a, 0x2b) }), StrokeKind::Inside);
    // mounting holes
    for (hx, hy) in [(14.0, 14.0), (286.0, 14.0), (14.0, 446.0), (286.0, 446.0)] {
        let hc = xf.pt(c.x + hx, c.y + hy);
        p.circle_filled(hc, 5.0 * z, Color32::from_rgb(0x0a, 0x1a, 0x16));
        p.circle_stroke(hc, 5.0 * z, Stroke::new(1.5 * z, Color32::from_rgb(0xc8, 0xb4, 0x6a)));
    }
    p.text(xf.pt(c.x + 150.0, c.y + 20.0), Align2::CENTER_CENTER, "Raspberry Pi 4 / 5", FontId::proportional(15.0 * z), Color32::from_rgb(0xf2, 0xf7, 0xf4));
    p.text(xf.pt(c.x + 150.0, c.y + 38.0), Align2::CENTER_CENTER, "GPIO header · 3.3 V logic · not 5 V tolerant", FontId::proportional(9.5 * z), alpha(Color32::WHITE, 0.55));
    // header block
    let hdr = Rect::from_min_max(xf.pt(c.x + 125.0, c.y + 47.0), xf.pt(c.x + 175.0, c.y + 455.0));
    p.rect_filled(hdr, CornerRadius::same((3.0 * z) as u8), Color32::from_rgb(0x14, 0x16, 0x1b));
    p.rect_stroke(hdr, CornerRadius::same((3.0 * z) as u8), Stroke::new(1.0, Color32::from_black_alpha(160)), StrokeKind::Inside);
    let small = FontId::proportional(10.0 * z);
    let tiny = FontId::proportional(8.5 * z);
    let ev = sim.eval.as_ref();
    for info in pins::pins() {
        let y = 56.0 + info.row as f32 * 20.0;
        let px = if info.right { 300.0 } else { 0.0 };
        // gold header pin
        let pin_x = if info.right { 162.0 } else { 138.0 };
        p.rect_filled(Rect::from_center_size(xf.pt(c.x + pin_x, c.y + y), vec2(9.0 * z, 9.0 * z)), CornerRadius::same((1.5 * z) as u8), Color32::from_rgb(0xd8, 0xb8, 0x4a));
        let num_x = if info.right { 180.0 } else { 120.0 };
        p.text(xf.pt(c.x + num_x, c.y + y), if info.right { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, info.phys.to_string(), tiny.clone(), alpha(Color32::WHITE, 0.5));
        // coloured badge with the name
        let (bg, fg) = match info.kind {
            PinKind::V3 => (Color32::from_rgb(0xf0, 0x8a, 0x24), Color32::BLACK),
            PinKind::V5 => (Color32::from_rgb(0xe0, 0x3a, 0x3e), Color32::WHITE),
            PinKind::Gnd => (Color32::from_rgb(0x20, 0x24, 0x2c), Color32::from_rgb(0xdd, 0xe3, 0xec)),
            PinKind::Gpio => {
                if info.alt.is_empty() { (Color32::from_rgb(0x1c, 0xa7, 0x7a), Color32::WHITE) } else { (Color32::from_rgb(0x6a, 0x5a, 0xc8), Color32::WHITE) }
            }
        };
        let w = 74.0;
        let bx = if info.right { px - 8.0 - w } else { px + 8.0 };
        let badge = Rect::from_min_size(xf.pt(c.x + bx, c.y + y - 7.0), vec2(w * z, 14.0 * z));
        p.rect_filled(badge, CornerRadius::same((7.0 * z) as u8), bg);
        let mut label = info.name.to_string();
        if info.kind == PinKind::Gpio && !info.alt.is_empty() {
            label = format!("{} {}", info.name, info.alt.split_whitespace().last().unwrap_or(""));
            if label.len() > 12 {
                label = info.name.to_string();
            }
        }
        p.text(badge.center(), Align2::CENTER_CENTER, label, small.clone(), fg);
        // live state
        if let (Some(b), Some(ev)) = (info.bcm, ev) {
            if let Some(pe) = ev.pins.get(&b) {
                let cx = xf.pt(c.x + if info.right { px - 8.0 - w - 10.0 } else { px + 8.0 + w + 10.0 }, c.y + y);
                let claimed = sim.claimed.contains(&b);
                if pe.st.damaged {
                    p.text(cx, Align2::CENTER_CENTER, "✕", FontId::proportional(11.0 * z), red());
                } else if pe.st.out {
                    let hi = pe.v > 1.65;
                    let col = if pe.st.duty.map(|d| d > 0.0 && d < 1.0).unwrap_or(false) { AMBER } else if hi { Color32::from_rgb(0xff, 0xe0, 0x4d) } else { Color32::from_rgb(0x5c, 0x6a, 0x80) };
                    if hi || pe.st.duty.is_some() {
                        glow(p, cx, 9.0 * z, col, 0.7);
                    }
                    p.circle_filled(cx, 3.6 * z, col);
                    p.circle_stroke(cx, 3.6 * z, Stroke::new(1.0, Color32::from_black_alpha(120)));
                } else if claimed {
                    let hi = pe.read;
                    p.circle_stroke(cx, 3.6 * z, Stroke::new(1.4 * z.max(0.7), if hi { Color32::from_rgb(0xff, 0xe0, 0x4d) } else { Color32::from_rgb(0x8c, 0x99, 0xad) }));
                    if hi {
                        p.circle_filled(cx, 1.8 * z, Color32::from_rgb(0xff, 0xe0, 0x4d));
                    }
                }
            }
        }
    }
    // small SoC and ports for flavour
    let soc = Rect::from_min_size(xf.pt(c.x + 120.0, c.y + 462.0 - 2.0), vec2(0.0, 0.0));
    let _ = soc;
}

pub fn part_subtitle(c: &Comp) -> String {
    match c.ty.as_str() {
        "resistor" | "ldr_fixed" => fmt_ohms(param_f(&c.params, "ohms")),
        "battery" => format!("{} V", trim(param_f(&c.params, "volts"))),
        "capacitor" => format!("{} µF", trim(param_f(&c.params, "uf"))),
        "inductor" => format!("{} H", trim(param_f(&c.params, "henries"))),
        "potentiometer" | "slide_potentiometer" => fmt_ohms(param_f(&c.params, "ohms")),
        "led" => param_s(&c.params, "color").to_string(),
        "zener_diode" => format!("{} V", trim(param_f(&c.params, "vz"))),
        _ => String::new(),
    }
}

/// Draw one part (symbol, live overlays, ports, labels).  Returns nothing; hit-testing is done by the canvas.
#[allow(clippy::too_many_arguments)]
pub fn draw_part(ui: &egui::Ui, painter: &Painter, xf: &Xf, c: &Comp, def: Option<&PartDef>, sim: &Sim, selected: bool, hovered: bool, t: f64) {
    let live = sim.eval.as_ref().and_then(|e| e.comps.get(&c.id));
    let size = comp_size(c);
    let z = xf.zoom;
    let rect = Rect::from_min_size(xf.pt(c.x, c.y), size * z);
    match c.ty.as_str() {
        "rpi" => draw_pi(painter, xf, c, sim, selected),
        "resistor" => draw_resistor(painter, xf, c, selected),
        "led" | "led_ir" => draw_led(painter, xf, c, live),
        _ => {
            let active = live.map(|l| l.flag("closed") || l.flag("pressed") || l.flag("motion") || l.flag("tilted") || l.flag("magnet")).unwrap_or(false);
            let closed = format!("{}_closed", c.ty);
            let name = if active && has_svg(&closed) { closed } else { c.ty.clone() };
            if let Some(img) = svg_image(&name) {
                let img = if c.flip { img.uv(Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0))) } else { img };
                img.paint_at(ui, rect);
            } else {
                painter.rect_filled(rect, CornerRadius::same(6), BG3);
                painter.text(rect.center(), Align2::CENTER_CENTER, def.map(|d| d.title.as_str()).unwrap_or(&c.ty), FontId::proportional(11.0 * z), TEXT);
            }
            if selected {
                painter.rect_stroke(rect.expand(3.0 * z), CornerRadius::same((6.0 * z) as u8), Stroke::new(1.5, accent()), StrokeKind::Outside);
            } else if hovered {
                painter.rect_stroke(rect.expand(2.0 * z), CornerRadius::same((6.0 * z) as u8), Stroke::new(1.0, alpha(accent(), 0.5)), StrokeKind::Outside);
            }
        }
    }
    if c.ty == "rpi" {
        return;
    }
    if matches!(c.ty.as_str(), "lcd1602_i2c" | "lcd2004_i2c" | "lcd1602_parallel" | "lcd2004_parallel") {
        draw_lcd(painter, xf, c, size, sim);
    }
    // live shapes
    if let Some(l) = live {
        let lp = |x: f32, y: f32| {
            let x = if c.flip { size.x - x } else { x };
            xf.pt(c.x + x, c.y + y)
        };
        for s in &l.shapes {
            match s {
                LiveShape::Rect { x, y, w, h, color, alpha: a } => {
                    let (x1, x2) = if c.flip { (size.x - x - w, size.x - x) } else { (*x, x + w) };
                    let r = Rect::from_min_max(xf.pt(c.x + x1, c.y + *y), xf.pt(c.x + x2, c.y + y + h));
                    painter.rect_filled(r, CornerRadius::same((2.0 * z) as u8), alpha_c(*color, *a));
                    if *a > 0.5 {
                        painter.rect_filled(r.expand(2.0 * z), CornerRadius::same((3.0 * z) as u8), alpha_c(*color, a * 0.18));
                    }
                }
                LiveShape::Circle { x, y, r, color, alpha: a } => {
                    painter.circle_filled(lp(*x, *y), r * z, alpha_c(*color, *a));
                }
                LiveShape::Line { x1, y1, x2, y2, width, color, alpha: a } => {
                    painter.line_segment([lp(*x1, *y1), lp(*x2, *y2)], Stroke::new(width * z, alpha_c(*color, *a)));
                }
                LiveShape::Spin { cx, cy, r, rps, color, width } => {
                    let ang = (t as f32 * rps * std::f32::consts::TAU) as f32;
                    let ctr = lp(*cx, *cy);
                    for k in 0..3 {
                        let a = ang + k as f32 * std::f32::consts::TAU / 3.0;
                        painter.line_segment([ctr, ctr + vec2(a.cos(), a.sin()) * *r * z], Stroke::new(width * z, alpha_c(*color, 0.95)));
                    }
                    painter.circle_filled(ctr, 2.5 * z, Color32::from_rgb(0xd7, 0xdd, 0xe8));
                }
            }
        }
        // a lit coloured part gets a halo (RGB LED etc.)
        if c.ty == "rgb_led" && l.lit {
            if let Some(col) = l.color {
                glow(painter, xf.pt(c.x + if c.flip { size.x - 52.0 } else { 52.0 }, c.y + 40.0), 44.0 * z, rgb3(col), 0.8);
            }
        }
        // a laser or a buzzer: soft emphasis
        if l.flag("sounding") {
            let cx = rect.center();
            for k in 0..3 {
                let ph = ((t * 1.6 + k as f64 * 0.33) % 1.0) as f32;
                painter.circle_stroke(cx, (14.0 + 26.0 * ph) * z, Stroke::new(1.6 * z.max(0.6), alpha(AMBER, 0.55 * (1.0 - ph))));
            }
        }
    }
}

pub fn alpha_c(c: [u8; 3], a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Pill-shaped text chip (live readouts above parts, tooltips on the canvas).
pub fn chip(p: &Painter, center: Pos2, text: &str, size: f32, fg: Color32, bg: Color32) -> Rect {
    let galley = p.layout_no_wrap(text.to_string(), FontId::proportional(size), fg);
    let r = Rect::from_center_size(center, galley.size() + vec2(size * 0.9, size * 0.5));
    p.rect_filled(r.translate(vec2(0.0, 1.5)), CornerRadius::same((r.height() / 2.0) as u8), Color32::from_black_alpha(90));
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0) as u8), bg);
    p.rect_stroke(r, CornerRadius::same((r.height() / 2.0) as u8), Stroke::new(1.0, alpha(fg, 0.25)), StrokeKind::Inside);
    p.galley(r.center() - galley.size() / 2.0, galley, fg);
    r
}

/// Character LCD glass with the text the program wrote to it.
fn draw_lcd(p: &Painter, xf: &Xf, c: &Comp, size: Vec2, sim: &Sim) {
    let (cols, rows) = if c.ty.starts_with("lcd2004") { (20usize, 4usize) } else { (16, 2) };
    let lcd = sim.i2c.lcds.get(&c.id);
    let vport = if c.ty.ends_with("parallel") { "vdd" } else { "vcc" };
    let powered = sim.eval.as_ref().map(|e| e.sol.v(&e.nets.net(&c.id, vport)) > 2.5).unwrap_or(false);
    let on = lcd.map(|l| l.on).unwrap_or(false) && powered;
    let bl = lcd.map(|l| l.backlight).unwrap_or(false) && powered;
    let (gx, gy, gw, gh) = (if c.flip { 8.0 } else { 24.0 }, 8.0, size.x - 32.0, size.y - 16.0);
    let r = Rect::from_min_size(xf.pt(c.x + gx, c.y + gy), vec2(gw, gh) * xf.zoom);
    let glass = if bl { Color32::from_rgb(0x9f, 0xd6, 0x6a) } else if powered { Color32::from_rgb(0x2a, 0x3a, 0x2a) } else { Color32::from_rgb(0x1a, 0x22, 0x1c) };
    if bl {
        p.rect_filled(r.expand(6.0 * xf.zoom), CornerRadius::same((8.0 * xf.zoom) as u8), alpha(Color32::from_rgb(0x9f, 0xd6, 0x6a), 0.10));
    }
    p.rect_filled(r, CornerRadius::same((4.0 * xf.zoom) as u8), glass);
    p.rect_stroke(r, CornerRadius::same((4.0 * xf.zoom) as u8), Stroke::new(1.0, Color32::from_black_alpha(120)), StrokeKind::Inside);
    let cell_w = r.width() / (cols as f32 + 0.6);
    let cell_h = r.height() / rows as f32;
    let fs = (cell_h * 0.62).min(cell_w * 1.5);
    let fg = if bl { Color32::from_rgb(0x10, 0x2a, 0x12) } else { Color32::from_rgb(0x7f, 0x9a, 0x80) };
    for row in 0..rows {
        let row_chars: Vec<char> = if on { lcd.map(|l| l.row_text(row).chars().collect()).unwrap_or_default() } else { vec![] };
        for col in 0..cols {
            let cc = pos2(r.min.x + cell_w * (col as f32 + 0.8), r.min.y + cell_h * (row as f32 + 0.5));
            let cell = Rect::from_center_size(cc, vec2(cell_w * 0.86, cell_h * 0.8));
            p.rect_filled(cell, CornerRadius::same(1), alpha(Color32::BLACK, if on { 0.06 } else { 0.0 }));
            if on {
                if let Some(&ch) = row_chars.get(col) {
                    if ch != ' ' {
                        p.text(cc, Align2::CENTER_CENTER, ch.to_string(), FontId::monospace(fs), fg);
                    }
                }
            }
        }
    }
}
