//! A small Markdown renderer for lessons and docs (headings, lists, quotes, code blocks, inline bold/italic/code).

use super::code;
use super::theme::*;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, RichText, Stroke, Ui};

pub enum MdAction {
    /// a `concepts/...` or `components/...` reference was clicked
    Link(String),
    /// "Use this code" was clicked on a code block
    UseCode(String),
}

fn inline_job(text: &str, size: f32, base: Color32, wrap: f32, italic_all: bool) -> (LayoutJob, Vec<(String, std::ops::Range<usize>)>) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let mut links = vec![];
    let chars: Vec<char> = text.chars().collect();
    let (mut bold, mut italic) = (false, italic_all);
    let mut em_open = false;
    let mut buf = String::new();
    let flush = |job: &mut LayoutJob, buf: &mut String, bold: bool, italic: bool| {
        if buf.is_empty() {
            return;
        }
        let col = if bold { pal().strong } else { base };
        job.append(buf, 0.0, TextFormat { font_id: FontId::new(size, FontFamily::Proportional), color: col, italics: italic, extra_letter_spacing: if bold { 0.15 } else { 0.0 }, ..Default::default() });
        buf.clear();
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            flush(&mut job, &mut buf, bold, italic);
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '`' {
                j += 1;
            }
            let s: String = chars[i + 1..j.min(chars.len())].iter().collect();
            let is_link = s.starts_with("concepts/") || s.starts_with("components/");
            let start = job.text.len();
            job.append(&s, 0.0, TextFormat {
                font_id: FontId::new(size - 0.5, FontFamily::Monospace),
                color: if is_link { pal().blue } else { Color32::from_rgb(0xff, 0xcb, 0x6b) },
                background: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                underline: if is_link { Stroke::new(1.0, pal().blue) } else { Stroke::NONE },
                ..Default::default()
            });
            if is_link {
                links.push((s, start..job.text.len()));
            }
            i = j + 1;
        } else if c == '*' && chars.get(i + 1) == Some(&'*') {
            flush(&mut job, &mut buf, bold, italic);
            bold = !bold;
            i += 2;
        } else if (c == '*' || c == '_') && (em_open || !chars.get(i + 1).map(|x| x.is_whitespace()).unwrap_or(true)) && (c == '*' || i == 0 || !chars[i - 1].is_alphanumeric()) {
            flush(&mut job, &mut buf, bold, italic);
            em_open = !em_open;
            italic = italic_all || em_open;
            i += 1;
        } else if c == '[' {
            // [text](url) -> text
            if let Some(close) = chars[i..].iter().position(|&x| x == ']') {
                if chars.get(i + close + 1) == Some(&'(') {
                    if let Some(end) = chars[i + close..].iter().position(|&x| x == ')') {
                        buf.extend(&chars[i + 1..i + close]);
                        i += close + end + 1;
                        continue;
                    }
                }
            }
            buf.push(c);
            i += 1;
        } else {
            buf.push(c);
            i += 1;
        }
    }
    flush(&mut job, &mut buf, bold, italic);
    (job, links)
}

fn paragraph(ui: &mut Ui, text: &str, size: f32, color: Color32, italic: bool, act: &mut Option<MdAction>) {
    let (job, links) = inline_job(text, size, color, ui.available_width(), italic);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter().galley(rect.min, galley.clone(), color);
    }
    if !links.is_empty() {
        if let Some(p) = resp.hover_pos().or(resp.interact_pointer_pos()) {
            let cur = galley.cursor_from_pos(p - rect.min);
            let off = cur.index.0;
            if let Some((target, _)) = links.iter().find(|(_, r)| {
                // map char offset in galley text to byte range (ASCII-safe enough for link text)
                let chars_before = galley.job.text[..r.start.min(galley.job.text.len())].chars().count();
                let chars_end = galley.job.text[..r.end.min(galley.job.text.len())].chars().count();
                off >= chars_before && off < chars_end
            }) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    *act = Some(MdAction::Link(target.clone()));
                }
            }
        }
    }
}

/// Highlighted code blocks, cached: lessons, docs and the assistant transcript are re-drawn every frame, and tokenising
/// every code block each time was most of their cost.
fn highlighted(body: &str) -> egui::text::LayoutJob {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<u64, egui::text::LayoutJob>> = RefCell::new(HashMap::new());
    }
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        body.hash(&mut h);
        h.finish()
    };
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 512 {
            c.clear();
        }
        c.entry(key)
            .or_insert_with(|| {
                let mut job = code::highlight(body, &[], 0);
                job.wrap.max_width = f32::INFINITY;
                job
            })
            .clone()
    })
}

pub fn render(ui: &mut Ui, md: &str) -> Option<MdAction> {
    let mut act: Option<MdAction> = None;
    let mut lines = md.lines().peekable();
    let mut idx = 0;
    while let Some(line) = lines.next() {
        idx += 1;
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            let mut body = String::new();
            for l in lines.by_ref() {
                if l.trim_start().starts_with("```") {
                    break;
                }
                body.push_str(l);
                body.push('\n');
            }
            let first = ui.available_width();
            let show_use = body.contains("import") || body.contains("gpiozero");
            egui::Frame::new().fill(Color32::from_rgb(0x0b, 0x10, 0x17)).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(8)).inner_margin(10).show(ui, |ui| {
                ui.set_width((first - 22.0).max(0.0));
                let job = highlighted(&body);
                ui.add(egui::Label::new(job).selectable(true));
                if show_use {
                    ui.add_space(4.0);
                    if ui.small_button("⤓  Use this code in the editor").clicked() {
                        act = Some(MdAction::UseCode(body.clone()));
                    }
                }
            });
            ui.add_space(6.0);
            continue;
        }
        if t.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if let Some(h) = t.strip_prefix("### ") {
            ui.add_space(4.0);
            ui.label(RichText::new(h).size(15.0).strong().color(pal().strong));
        } else if let Some(h) = t.strip_prefix("## ") {
            ui.add_space(10.0);
            ui.label(RichText::new(h).size(17.5).strong().color(accent()));
            ui.add_space(2.0);
        } else if let Some(h) = t.strip_prefix("# ") {
            if idx > 1 {
                ui.add_space(10.0);
            }
            ui.label(RichText::new(h).size(23.0).strong().color(pal().strong));
            ui.add_space(4.0);
        } else if let Some(q) = t.strip_prefix("> ") {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(3.0, 16.0), egui::Sense::hover());
                ui.painter().rect_filled(r.expand2(egui::vec2(0.0, 2.0)), 2.0, accent());
                ui.vertical(|ui| paragraph(ui, q, 14.0, pal().muted, true, &mut act));
            });
        } else if t.trim_start().starts_with("- ") || t.trim_start().starts_with("* ") {
            let indent = t.len() - t.trim_start().len();
            let body = &t.trim_start()[2..];
            ui.horizontal_top(|ui| {
                ui.add_space(6.0 + indent as f32 * 4.0);
                ui.label(RichText::new("•").color(accent()));
                ui.vertical(|ui| paragraph(ui, body, 14.0, pal().text, false, &mut act));
            });
        } else if t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && t.contains(". ") && t.find(". ").map(|p| p <= 2).unwrap_or(false) {
            let p = t.find(". ").unwrap();
            let (num, body) = (&t[..p + 1], &t[p + 2..]);
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(num).color(accent()).monospace());
                ui.vertical(|ui| paragraph(ui, body, 14.0, pal().text, false, &mut act));
            });
        } else if t.starts_with('|') {
            if t.contains("---") {
                continue;
            }
            ui.label(RichText::new(t.trim_matches('|').replace('|', "  │  ")).monospace().size(12.5).color(Color32::from_rgb(0xc9, 0xd7, 0xea)));
        } else {
            paragraph(ui, t, 14.0, pal().text, false, &mut act);
        }
    }
    act
}
