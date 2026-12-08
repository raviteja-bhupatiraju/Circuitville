//! "Did you mean ...?" suggestions, modelled on CPython's traceback module.

fn distance(a: &str, b: &str, max: usize) -> usize {
    const MOVE: usize = 2;
    const CASE: usize = 1;
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) * MOVE > max {
        return max + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).map(|j| j * MOVE).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![(i + 1) * MOVE];
        let mut row_min = cur[0];
        for (j, cb) in b.iter().enumerate() {
            let sub = if ca == cb {
                0
            } else if ca.to_lowercase().eq(cb.to_lowercase()) {
                CASE
            } else {
                MOVE
            };
            let v = (prev[j] + sub).min(prev[j + 1] + MOVE).min(cur[j] + MOVE);
            row_min = row_min.min(v);
            cur.push(v);
        }
        if row_min > max {
            return max + 1;
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn suggest(wrong: &str, candidates: &[String]) -> Option<String> {
    if wrong.chars().count() > 40 {
        return None;
    }
    let mut best: Option<(usize, &String)> = None;
    for c in candidates.iter().take(750) {
        if c == wrong || c.starts_with("__") || c.chars().count() > 40 {
            continue;
        }
        let max = (c.chars().count() + wrong.chars().count() + 3) * 2 / 6;
        let d = distance(wrong, c, max);
        if d <= max && best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c.clone())
}
