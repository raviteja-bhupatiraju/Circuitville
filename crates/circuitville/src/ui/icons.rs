//! Painted icons (crisp at any size, no font coverage worries) and icon+label buttons.

use super::theme::*;
use egui::{pos2, vec2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Step,
    Fit,
    Plus,
    Minus,
    Search,
    Check,
    Back,
    Forward,
    Home,
}

pub fn paint(p: &egui::Painter, c: Pos2, s: f32, icon: Icon, col: Color32) {
    let h = s / 2.0;
    match icon {
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![pos2(c.x - h * 0.55, c.y - h), pos2(c.x - h * 0.55, c.y + h), pos2(c.x + h * 0.95, c.y)], col, Stroke::NONE));
        }
        Icon::Pause => {
            for dx in [-0.45, 0.45] {
                p.rect_filled(Rect::from_center_size(pos2(c.x + dx * h, c.y), vec2(h * 0.62, s * 0.92)), rad(1), col);
            }
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(s * 0.8, s * 0.8)), rad(2), col);
        }
        Icon::Step => {
            p.add(Shape::convex_polygon(vec![pos2(c.x - h * 0.9, c.y - h * 0.9), pos2(c.x - h * 0.9, c.y + h * 0.9), pos2(c.x + h * 0.35, c.y)], col, Stroke::NONE));
            p.rect_filled(Rect::from_center_size(pos2(c.x + h * 0.78, c.y), vec2(h * 0.34, s * 0.9)), rad(1), col);
        }
        Icon::Fit => {
            let k = h * 0.9;
            let l = h * 0.55;
            let st = Stroke::new(1.8, col);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = pos2(c.x + sx * k, c.y + sy * k);
                p.line_segment([corner, pos2(corner.x - sx * l, corner.y)], st);
                p.line_segment([corner, pos2(corner.x, corner.y - sy * l)], st);
            }
        }
        Icon::Plus => {
            let st = Stroke::new(2.0, col);
            p.line_segment([pos2(c.x - h * 0.7, c.y), pos2(c.x + h * 0.7, c.y)], st);
            p.line_segment([pos2(c.x, c.y - h * 0.7), pos2(c.x, c.y + h * 0.7)], st);
        }
        Icon::Minus => {
            p.line_segment([pos2(c.x - h * 0.7, c.y), pos2(c.x + h * 0.7, c.y)], Stroke::new(2.0, col));
        }
        Icon::Search => {
            p.circle_stroke(pos2(c.x - h * 0.15, c.y - h * 0.15), h * 0.62, Stroke::new(1.8, col));
            p.line_segment([pos2(c.x + h * 0.3, c.y + h * 0.3), pos2(c.x + h * 0.85, c.y + h * 0.85)], Stroke::new(2.0, col));
        }
        Icon::Back | Icon::Forward => {
            let d = if icon == Icon::Back { -1.0 } else { 1.0 };
            let st = Stroke::new(2.0, col);
            let tip = pos2(c.x + d * h * 0.8, c.y);
            p.line_segment([pos2(c.x - d * h * 0.8, c.y), tip], st);
            p.line_segment([tip, pos2(c.x + d * h * 0.1, c.y - h * 0.7)], st);
            p.line_segment([tip, pos2(c.x + d * h * 0.1, c.y + h * 0.7)], st);
        }
        Icon::Home => {
            let st = Stroke::new(1.8, col);
            let roof = pos2(c.x, c.y - h * 0.9);
            p.line_segment([pos2(c.x - h * 0.95, c.y - h * 0.05), roof], st);
            p.line_segment([roof, pos2(c.x + h * 0.95, c.y - h * 0.05)], st);
            p.rect_stroke(Rect::from_min_max(pos2(c.x - h * 0.6, c.y - h * 0.15), pos2(c.x + h * 0.6, c.y + h * 0.85)), rad(1), st, egui::StrokeKind::Inside);
        }
        Icon::Check => {
            let st = Stroke::new(2.2, col);
            p.line_segment([pos2(c.x - h * 0.7, c.y), pos2(c.x - h * 0.2, c.y + h * 0.55)], st);
            p.line_segment([pos2(c.x - h * 0.2, c.y + h * 0.55), pos2(c.x + h * 0.75, c.y - h * 0.6)], st);
        }
    }
}

/// Icon-only square button.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    let hov = resp.hovered() && enabled;
    ui.painter().rect_filled(rect, rad(10), if hov { pal().bg3 } else { pal().bg2 });
    ui.painter().rect_stroke(rect, rad(10), Stroke::new(1.0, pal().line), egui::StrokeKind::Inside);
    paint(ui.painter(), rect.center(), 12.0, icon, if enabled { if hov { pal().strong } else { pal().text } } else { pal().faint });
    resp.on_hover_text(tip)
}

/// Pill button with a painted icon and a label.
pub fn icon_label_button(ui: &mut Ui, icon: Icon, label: &str, fill: Color32, fg: Color32, stroke: Option<Color32>, enabled: bool) -> Response {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let size = vec2(14.0 + 12.0 + 8.0 + galley.size().x + 16.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let hov = resp.hovered() && enabled;
    let bg = if hov { mix(fill, Color32::WHITE, 0.12) } else { fill };
    let cr = rad(15);
    ui.painter().rect_filled(rect, cr, if enabled { bg } else { alpha(bg, 0.4) });
    if let Some(s) = stroke {
        ui.painter().rect_stroke(rect, cr, Stroke::new(1.0, s), egui::StrokeKind::Inside);
    }
    let col = if enabled { fg } else { alpha(fg, 0.4) };
    paint(ui.painter(), pos2(rect.min.x + 17.0, rect.center().y), 12.0, icon, col);
    ui.painter().galley(pos2(rect.min.x + 14.0 + 12.0 + 8.0, rect.center().y - galley.size().y / 2.0), galley, col);
    resp
}
