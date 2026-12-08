//! Python syntax highlighting for the editor and for code blocks in lessons.

use super::theme::*;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Stroke};

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];
const BUILTINS: &[&str] = &[
    "print", "range", "len", "int", "float", "str", "bool", "list", "dict", "tuple", "set", "abs", "min", "max", "sum", "round", "sorted", "enumerate", "zip", "map", "filter", "any", "all", "isinstance", "input",
    "open", "type", "reversed", "pow", "divmod", "chr", "ord", "hex", "bin",
];
const LIBS: &[&str] = &[
    "LED", "PWMLED", "RGBLED", "Button", "Buzzer", "TonalBuzzer", "MotionSensor", "LightSensor", "LineSensor", "DistanceSensor", "Servo", "AngularServo", "Motor", "Robot", "OutputDevice", "InputDevice",
    "DigitalOutputDevice", "DigitalInputDevice", "PWMOutputDevice", "LEDBoard", "LEDBarGraph", "MCP3008", "GPIO", "Tone", "pause",
];

pub fn font() -> FontId {
    FontId::monospace(13.5)
}

fn fmt(color: Color32, italic: bool) -> TextFormat {
    TextFormat { font_id: font(), color, italics: italic, ..Default::default() }
}

pub fn highlight(text: &str, error_lines: &[u32], current_line: u32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.text.reserve(text.len());
    let c_kw = Color32::from_rgb(0xc7, 0x92, 0xea);
    let c_fn = Color32::from_rgb(0x82, 0xaa, 0xff);
    let c_str = Color32::from_rgb(0xc3, 0xe8, 0x8d);
    let c_num = Color32::from_rgb(0xf7, 0x8c, 0x6c);
    let c_com = Color32::from_rgb(0x5f, 0x6f, 0x88);
    let c_cls = Color32::from_rgb(0xff, 0xcb, 0x6b);
    let c_op = Color32::from_rgb(0x89, 0xdd, 0xff);
    let c_txt = Color32::from_rgb(0xd6, 0xde, 0xeb);
    let mut in_triple: Option<char> = None;
    for (ln, line) in text.split_inclusive('\n').enumerate() {
        let lineno = ln as u32 + 1;
        let bg = if lineno == current_line {
            Color32::from_rgba_unmultiplied(0x34, 0xd3, 0x99, 38)
        } else if error_lines.contains(&lineno) {
            Color32::from_rgba_unmultiplied(0xff, 0x5d, 0x6c, 40)
        } else {
            Color32::TRANSPARENT
        };
        let push = |job: &mut LayoutJob, s: &str, col: Color32, italic: bool| {
            if s.is_empty() {
                return;
            }
            let mut f = fmt(col, italic);
            f.background = bg;
            if error_lines.contains(&lineno) && !s.trim().is_empty() {
                f.underline = Stroke::new(1.0, Color32::from_rgb(0xff, 0x5d, 0x6c));
            }
            job.append(s, 0.0, f);
        };
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        // continuing a triple-quoted string
        if let Some(q) = in_triple {
            let mut j = 0;
            let mut closed = false;
            while j < chars.len() {
                if chars[j] == q && j + 2 < chars.len() + 0 && chars.get(j + 1) == Some(&q) && chars.get(j + 2) == Some(&q) {
                    j += 3;
                    closed = true;
                    break;
                }
                j += 1;
            }
            let s: String = chars[..j].iter().collect();
            push(&mut job, &s, c_str, false);
            i = j;
            if closed {
                in_triple = None;
            } else {
                continue;
            }
        }
        while i < chars.len() {
            let ch = chars[i];
            if ch == '#' {
                let s: String = chars[i..].iter().collect();
                push(&mut job, &s, c_com, true);
                i = chars.len();
            } else if ch == '"' || ch == '\'' {
                let triple = chars.get(i + 1) == Some(&ch) && chars.get(i + 2) == Some(&ch);
                if triple {
                    let mut j = i + 3;
                    let mut closed = false;
                    while j < chars.len() {
                        if chars[j] == ch && chars.get(j + 1) == Some(&ch) && chars.get(j + 2) == Some(&ch) {
                            j += 3;
                            closed = true;
                            break;
                        }
                        j += 1;
                    }
                    let s: String = chars[i..j.min(chars.len())].iter().collect();
                    push(&mut job, &s, c_str, false);
                    if !closed {
                        in_triple = Some(ch);
                    }
                    i = j.min(chars.len());
                } else {
                    let mut j = i + 1;
                    while j < chars.len() && chars[j] != ch && chars[j] != '\n' {
                        if chars[j] == '\\' {
                            j += 1;
                        }
                        j += 1;
                    }
                    let end = (j + 1).min(chars.len());
                    let s: String = chars[i..end].iter().collect();
                    push(&mut job, &s, c_str, false);
                    i = end;
                }
            } else if ch.is_ascii_digit() || (ch == '.' && chars.get(i + 1).map(|c| c.is_ascii_digit()).unwrap_or(false)) {
                let mut j = i;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_') {
                    j += 1;
                }
                let s: String = chars[i..j].iter().collect();
                push(&mut job, &s, c_num, false);
                i = j;
            } else if ch.is_alphabetic() || ch == '_' {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                let w: String = chars[i..j].iter().collect();
                let prev_word = {
                    let before: String = chars[..i].iter().collect();
                    before.trim_end().rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string()
                };
                let next_paren = chars[j..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
                let col = if KEYWORDS.contains(&w.as_str()) {
                    c_kw
                } else if prev_word == "def" || (next_paren && (BUILTINS.contains(&w.as_str()))) {
                    c_fn
                } else if prev_word == "class" || LIBS.contains(&w.as_str()) {
                    c_cls
                } else if next_paren {
                    c_fn
                } else {
                    c_txt
                };
                push(&mut job, &w, col, false);
                i = j;
            } else if "+-*/%=<>!&|^~:,.()[]{}".contains(ch) {
                push(&mut job, &ch.to_string(), c_op, false);
                i += 1;
            } else {
                let mut j = i;
                while j < chars.len() && !(chars[j].is_alphanumeric() || "_#\"'+-*/%=<>!&|^~:,.()[]{}".contains(chars[j])) {
                    j += 1;
                }
                if j == i {
                    j = i + 1;
                }
                let s: String = chars[i..j].iter().collect();
                push(&mut job, &s, c_txt, false);
                i = j;
            }
        }
    }
    if text.is_empty() {
        job.append("", 0.0, fmt(TEXT, false));
    }
    job
}

/// Tab inserts four spaces (never a tab character); with several lines selected it indents all of them. Shift+Tab
/// removes up to four leading spaces from the cursor's line, or from every selected line.
/// Deliberately nothing else: no auto-indent and no completion, only the live syntax check.
pub fn tab_key(ctx: &egui::Context, id: egui::Id, code: &mut String) {
    use egui::text::{CCursor, CCursorRange};
    if !ctx.memory(|m| m.has_focus(id)) {
        return;
    }
    // Shift+Tab must be tried first: a plain Tab match also accepts the Shift modifier
    let (shift_tab, tab) = ctx.input_mut(|i| {
        let s = i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
        (s, !s && i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
    });
    if !tab && !shift_tab {
        return;
    }
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else { return };
    let Some(range) = state.cursor.char_range() else { return };
    let (a, b) = (range.primary.index.0.min(range.secondary.index.0), range.primary.index.0.max(range.secondary.index.0));
    let (new_code, na, nb) = indent_lines(code, a, b, tab);
    *code = new_code;
    state.cursor.set_char_range(Some(if na == nb { CCursorRange::one(CCursor::new(na)) } else { CCursorRange::two(CCursor::new(na), CCursor::new(nb)) }));
    state.store(ctx, id);
}

/// Tab / Shift+Tab on the selection `a..b` (character indices): the new text and selection.
pub fn indent_lines(code: &str, a: usize, b: usize, indent: bool) -> (String, usize, usize) {
    let mut chars: Vec<char> = code.chars().collect();
    let a = a.min(chars.len());
    let b = b.min(chars.len());
    let multi = chars[a..b].contains(&'\n');
    if indent && !multi {
        chars.splice(a..b, "    ".chars());
        return (chars.into_iter().collect(), a + 4, a + 4);
    }
    // line starts touched by the selection (a selection ending at a line start leaves that line alone)
    let end = if multi && b > a && chars[b - 1] == '\n' { b - 1 } else { b };
    let first = chars[..a].iter().rposition(|c| *c == '\n').map(|p| p + 1).unwrap_or(0);
    let mut starts = vec![first];
    for (k, c) in chars.iter().enumerate().take(end).skip(first) {
        if *c == '\n' && k + 1 <= end {
            starts.push(k + 1);
        }
    }
    let (mut na, mut nb) = (a as isize, b as isize);
    for &st in starts.iter().rev() {
        if indent {
            if st < chars.len() && chars[st] != '\n' {
                chars.splice(st..st, "    ".chars());
                if st <= a {
                    na += 4;
                }
                nb += 4;
            }
        } else {
            let n = chars[st..].iter().take(4).take_while(|c| **c == ' ').count();
            chars.drain(st..st + n);
            if st < a {
                na -= (n as isize).min(a as isize - st as isize);
            }
            nb -= (n as isize).min((b as isize - st as isize).max(0));
        }
    }
    let na = na.max(first as isize) as usize;
    let nb = (nb.max(na as isize)) as usize;
    (chars.into_iter().collect(), na, nb.min(code.chars().count() + 4 * starts.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_indents_selected_lines() {
        let code = "a\nb\nc";
        let (s, a, b) = indent_lines(code, 0, 3, true);
        assert_eq!(s, "    a\n    b\nc");
        assert_eq!((a, b), (4, 11));
        let (s2, _, _) = indent_lines(&s, 4, 11, false);
        assert_eq!(s2, code);
        // a plain Tab replaces the selection inside one line
        assert_eq!(indent_lines("abc", 1, 2, true).0, "a    c");
    }

    #[test]
    fn comments_survive_unicode_indent() {
        let code = "\u{a0}x = 1\n  y = 2";
        let (s, _, _) = toggle_comment(code, 0, code.chars().count());
        assert!(s.contains("# "));
        let (back, _, _) = toggle_comment(&s, 0, s.chars().count());
        assert_eq!(back, code);
    }
}

/// 1-based line and column of a character index, for the status bar's "Ln 12, Col 5".
pub fn line_col(code: &str, char_index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for (k, c) in code.chars().enumerate() {
        if k >= char_index {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Ctrl+/ comments out the cursor's line or every line of the selection, or uncomments them when they all already
/// start with `#` (the convention of most code editors).
pub fn comment_key(ctx: &egui::Context, id: egui::Id, code: &mut String) {
    use egui::text::{CCursor, CCursorRange};
    if !ctx.memory(|m| m.has_focus(id)) {
        return;
    }
    let pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Slash));
    if !pressed {
        return;
    }
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else { return };
    let Some(range) = state.cursor.char_range() else { return };
    let (a, b) = (range.primary.index.0.min(range.secondary.index.0), range.primary.index.0.max(range.secondary.index.0));
    let (new_code, na, nb) = toggle_comment(code, a, b);
    *code = new_code;
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(na), CCursor::new(nb))));
    state.store(ctx, id);
}

/// The text with lines `a..=b` (character indices) commented or uncommented, and the selection moved to match.
pub fn toggle_comment(code: &str, a: usize, b: usize) -> (String, usize, usize) {
    let chars: Vec<char> = code.chars().collect();
    let a = a.min(chars.len());
    let mut b = b.min(chars.len());
    // a selection that ends at the very start of a line does not include that line
    if b > a && chars.get(b - 1) == Some(&'\n') {
        b -= 1;
    }
    let first = chars[..a].iter().rposition(|c| *c == '\n').map(|p| p + 1).unwrap_or(0);
    let last_end = chars[b..].iter().position(|c| *c == '\n').map(|p| p + b).unwrap_or(chars.len());
    let block: String = chars[first..last_end].iter().collect();
    let lines: Vec<&str> = block.split('\n').collect();
    let all_commented = lines.iter().filter(|l| !l.trim().is_empty()).all(|l| l.trim_start().starts_with('#'));
    // shared indent in ASCII spaces / tabs only, so slicing by it always lands on a character boundary (a line may
    // start with a no-break space pasted from the web)
    let ascii_indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    let indent = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| ascii_indent(l)).min().unwrap_or(0);
    let mut delta_first = 0isize;
    let mut delta_total = 0isize;
    let out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            if l.trim().is_empty() {
                return l.to_string();
            }
            let (new, d) = if all_commented {
                let pos = l.len() - l.trim_start().len();
                let rest = &l[pos + 1..];
                let rest = rest.strip_prefix(' ').unwrap_or(rest);
                let n = format!("{}{}", &l[..pos], rest);
                let d = n.chars().count() as isize - l.chars().count() as isize;
                (n, d)
            } else {
                let n = format!("{}# {}", &l[..indent], &l[indent..]);
                (n, 2)
            };
            if k == 0 {
                delta_first = d;
            }
            delta_total += d;
            new
        })
        .collect();
    let mut s: String = chars[..first].iter().collect();
    s.push_str(&out.join("\n"));
    s.extend(chars[last_end..].iter());
    let na = (a as isize + delta_first).max(first as isize) as usize;
    let nb = (b as isize + delta_total).max(na as isize) as usize;
    (s, na, nb)
}

/// Right-click Cut / Copy / Paste / Select all on any text box, like a native control.
pub trait EditMenu {
    fn edit_menu(self) -> Self;
}

impl EditMenu for egui::Response {
    fn edit_menu(self) -> Self {
        let id = self.id;
        let had_focus = self.has_focus();
        self.context_menu(|ui| {
            // the click on a menu item takes focus away, so hand it back before the command is sent
            let send = |cmd: egui::ViewportCommand, ui: &mut egui::Ui| {
                ui.ctx().memory_mut(|m| m.request_focus(id));
                ui.ctx().send_viewport_cmd(cmd);
                ui.close();
            };
            if ui.button("Cut").clicked() {
                send(egui::ViewportCommand::RequestCut, ui);
            }
            if ui.button("Copy").clicked() {
                send(egui::ViewportCommand::RequestCopy, ui);
            }
            if ui.button("Paste").clicked() {
                send(egui::ViewportCommand::RequestPaste, ui);
            }
            ui.separator();
            if ui.button("Select all").clicked() {
                if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0usize), egui::text::CCursor::new(usize::MAX / 2))));
                    st.store(ui.ctx(), id);
                }
                ui.ctx().memory_mut(|m| m.request_focus(id));
                ui.close();
            }
            let _ = had_focus;
        });
        self
    }
}
