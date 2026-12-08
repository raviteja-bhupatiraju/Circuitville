//! Find / Replace / Go to line for the code editor (Ctrl+F, Ctrl+H, Ctrl+G, F3 / Shift+F3).

use egui::text::{ByteIndex, LayoutJob};
use egui::Color32;

#[derive(Default, Clone)]
pub struct FindState {
    pub open: bool,
    pub replace_open: bool,
    /// the bar is in "Go to line" mode
    pub goto: bool,
    pub query: String,
    pub replacement: String,
    pub line_text: String,
    pub match_case: bool,
    pub whole_word: bool,
    /// index into the current matches of the highlighted one
    pub current: usize,
    /// focus the query field on the next frame
    pub focus_query: bool,
    /// scroll the editor to this character index on the next frame
    pub scroll_to: Option<usize>,
}

fn eq(a: char, b: char, case: bool) -> bool {
    if case {
        a == b
    } else {
        a == b || a.to_lowercase().eq(b.to_lowercase())
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Every match of `query` in `text`, as character ranges (non-overlapping, left to right).
pub fn find_matches(text: &str, query: &str, case: bool, whole_word: bool) -> Vec<(usize, usize)> {
    let q: Vec<char> = query.chars().collect();
    if q.is_empty() {
        return vec![];
    }
    let t: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i + q.len() <= t.len() {
        if t[i..i + q.len()].iter().zip(&q).all(|(a, b)| eq(*a, *b, case)) {
            let before_ok = i == 0 || !is_word(t[i - 1]);
            let after_ok = i + q.len() == t.len() || !is_word(t[i + q.len()]);
            if !whole_word || (before_ok && after_ok) {
                out.push((i, i + q.len()));
                i += q.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Replace the given character ranges (sorted, non-overlapping) with `with`.
pub fn replace_ranges(text: &str, ranges: &[(usize, usize)], with: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for &(a, b) in ranges {
        if a < at || b > t.len() {
            continue;
        }
        out.extend(t[at..a].iter());
        out.push_str(with);
        at = b;
    }
    out.extend(t[at.min(t.len())..].iter());
    out
}

/// Character index of the start of 1-based `line` (clamped to the text).
pub fn line_start(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut n = 1;
    for (k, c) in text.chars().enumerate() {
        if c == '\n' {
            n += 1;
            if n == line {
                return k + 1;
            }
        }
    }
    text.chars().count()
}

/// Paint match backgrounds into a highlighted job (`ranges` in characters of `job.text`); the current match is brighter.
pub fn mark(job: &mut LayoutJob, ranges: &[(usize, usize)], current: Option<usize>) {
    if ranges.is_empty() {
        return;
    }
    // character -> byte offsets
    let mut cb: Vec<usize> = job.text.char_indices().map(|(b, _)| b).collect();
    cb.push(job.text.len());
    let to_b = |c: usize| cb[c.min(cb.len() - 1)];
    let bytes: Vec<(usize, usize, bool)> = ranges.iter().enumerate().map(|(k, &(a, b))| (to_b(a), to_b(b), Some(k) == current)).collect();
    let mut sections = Vec::with_capacity(job.sections.len() + bytes.len() * 2);
    for s in std::mem::take(&mut job.sections) {
        let (mut start, end) = (s.byte_range.start.0, s.byte_range.end.0);
        let mut first = true;
        let s0 = start;
        for &(a, b, cur) in bytes.iter().filter(|(a, b, _)| *a < end && *b > s0) {
            let (a, b) = (a.max(start), b.min(end));
            if a > start {
                let mut p = s.clone();
                p.byte_range = ByteIndex(start)..ByteIndex(a);
                p.leading_space = if first { s.leading_space } else { 0.0 };
                sections.push(p);
                first = false;
            }
            let mut m = s.clone();
            m.byte_range = ByteIndex(a)..ByteIndex(b);
            m.leading_space = if first { s.leading_space } else { 0.0 };
            m.format.background = if cur { Color32::from_rgba_unmultiplied(0xff, 0xb8, 0x4d, 150) } else { Color32::from_rgba_unmultiplied(0xff, 0xb8, 0x4d, 60) };
            if cur {
                m.format.color = Color32::from_rgb(0x10, 0x10, 0x10);
            }
            sections.push(m);
            first = false;
            start = b;
        }
        if start < end || (first && start == end) {
            let mut p = s.clone();
            p.byte_range = ByteIndex(start)..ByteIndex(end);
            p.leading_space = if first { s.leading_space } else { 0.0 };
            sections.push(p);
        }
    }
    job.sections = sections;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_case_insensitive_and_whole_words() {
        let t = "led = LED(17)\nled.on()  # Led";
        assert_eq!(find_matches(t, "led", false, false).len(), 4);
        assert_eq!(find_matches(t, "led", true, false), vec![(0, 3), (14, 17)]);
        assert_eq!(find_matches("ledx led", "led", false, true), vec![(5, 8)]);
        assert!(find_matches(t, "", false, false).is_empty());
    }

    #[test]
    fn replaces_and_finds_lines() {
        let t = "a b a";
        let m = find_matches(t, "a", true, false);
        assert_eq!(replace_ranges(t, &m, "xy"), "xy b xy");
        assert_eq!(line_start("one\ntwo\nthree", 3), 8);
        assert_eq!(line_start("one", 9), 3);
        // non-ASCII text keeps character positions straight
        let u = "π = 3.14 # π";
        assert_eq!(find_matches(u, "π", true, false), vec![(0, 1), (11, 12)]);
    }

    #[test]
    fn marking_keeps_the_text() {
        let mut job = LayoutJob::default();
        job.append("hello world", 0.0, Default::default());
        mark(&mut job, &[(6, 11)], Some(0));
        assert_eq!(job.sections.len(), 2);
        assert_eq!(job.sections[1].byte_range, ByteIndex(6)..ByteIndex(11));
    }
}
