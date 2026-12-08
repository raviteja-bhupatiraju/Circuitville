//! The offline helper: answers without any AI key, from what Circuitville already knows. It explains the problems it finds in the
//! circuit (in plain words), looks up electronics ideas and parts, and says clearly what it cannot do.

use crate::catalog;
use crate::sim::Sim;

const STOP: &[&str] = &[
    "the", "and", "what", "why", "how", "does", "doesn", "that", "this", "with", "from", "for", "are", "can", "you", "tell", "explain", "about", "mean", "means", "work", "works", "when", "who", "which", "have", "has", "into", "its", "not", "isn", "don", "should", "would", "could", "please",
];

fn tokens(q: &str) -> Vec<String> {
    q.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2 && !STOP.contains(w)).map(|w| w.to_string()).collect()
}

fn first_paragraphs(md: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for para in md.split("\n\n") {
        let p = para.trim();
        if p.is_empty() || p.starts_with("# ") {
            continue;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(p);
        if out.chars().count() > max_chars {
            break;
        }
    }
    out
}

/// Best matching concept page: (path, title, score).
fn best_concept(toks: &[String]) -> Option<(String, String, usize)> {
    let dir = catalog::ASSETS.get_dir("docs/concepts")?;
    let mut best: Option<(String, String, usize)> = None;
    for f in dir.files() {
        let name = f.path().file_stem()?.to_string_lossy().to_string();
        let body = f.contents_utf8().unwrap_or("").to_lowercase();
        let title = f.contents_utf8().unwrap_or("").lines().next().unwrap_or("").trim_start_matches('#').trim().to_string();
        let name_l = name.replace('-', " ");
        let mut score = 0;
        for t in toks {
            if name_l.contains(t.as_str()) || title.to_lowercase().contains(t.as_str()) {
                score += 4;
            }
            score += body.matches(t.as_str()).count().min(3);
        }
        if best.as_ref().map(|b| score > b.2).unwrap_or(score > 0) {
            best = Some((name, title, score));
        }
    }
    best
}

fn best_part(toks: &[String]) -> Option<&'static catalog::PartDef> {
    let mut best: Option<(&'static catalog::PartDef, usize)> = None;
    for d in catalog::catalog().parts.values() {
        let hay = format!("{} {} {}", d.title, d.keywords.join(" "), d.ty).to_lowercase();
        let score: usize = toks.iter().filter(|t| hay.contains(t.as_str())).count();
        if score > 0 && best.map(|b| score > b.1).unwrap_or(true) {
            best = Some((d, score));
        }
    }
    best.map(|b| b.0)
}

pub fn answer(sim: &Sim, q: &str) -> String {
    let ql = q.to_lowercase();
    let toks = tokens(q);
    let probs = sim.problems();
    let problemish = ["problem", "wrong", "error", "broken", "doesn't work", "doesnt work", "not work", "won't", "fix", "warning", "why is", "help"].iter().any(|k| ql.contains(k));
    let footer = "\n\n_I am the offline helper. For building circuits by chat, add an AI key under ⚙ in this panel._";

    if ql.trim().len() < 3 || ["hello", "hi ", "hey"].iter().any(|g| ql.starts_with(g)) {
        return format!("Hi! I can explain what Circuitville finds wrong with your circuit, and look up parts and ideas (try **what is a resistor**, **explain PWM**, **why does an LED need a resistor**).{footer}");
    }
    if problemish {
        if probs.is_empty() {
            let mut s = String::from("Circuitville does not see any problem with your circuit right now. ");
            if sim.circuit.components.is_empty() {
                s.push_str("It is empty: drag a Raspberry Pi (or a battery) onto the canvas, or open a project from **Projects**.");
            } else if sim.circuit.pi().is_some() && sim.run_state != crate::sim::RunState::Running {
                s.push_str("If nothing happens, press **Run** so the program starts.");
            } else {
                s.push_str("If it still does not behave, check the wiring against the lesson or the Docs tab.");
            }
            return format!("{s}{footer}");
        }
        let mut s = format!("Circuitville found {} thing{} to look at:\n\n", probs.len(), if probs.len() == 1 { "" } else { "s" });
        for p in probs.iter().take(6) {
            s.push_str(&format!("- **{}**  {}", p.message, p.why));
            if let Some(f) = &p.fix {
                s.push_str(&format!("  _Fix: {}_", f.label));
            }
            s.push('\n');
        }
        s.push_str("\nOpen the **Problems** tab to jump to each one; many have a one-click fix.");
        return format!("{s}{footer}");
    }
    if let Some((name, title, score)) = best_concept(&toks) {
        if score >= 4 {
            if let Some(md) = catalog::doc(&format!("concepts/{name}")) {
                return format!("**{title}**\n\n{}\n\n_More in the Docs tab: {title}._{footer}", first_paragraphs(md, 700));
            }
        }
    }
    if let Some(d) = best_part(&toks) {
        let mut s = format!("**{}**\n\n{}", d.title, d.summary);
        if let Some(md) = catalog::doc(&format!("components/{}", d.ty)) {
            let extra = first_paragraphs(md, 300);
            // the first 40 *characters* (byte-slicing would panic inside "Ω", "°", "—"...)
            let head: String = extra.chars().take(40).collect();
            if !extra.is_empty() && !d.summary.contains(&head) {
                s.push_str(&format!("\n\n{extra}"));
            }
        }
        return format!("{s}{footer}");
    }
    format!("I could not find that. I can explain problems in your circuit (**what is wrong?**), electronics ideas (**what is voltage?**) and parts (**what does a buzzer do?**).{footer}")
}

#[cfg(test)]
mod tests {
    /// Every part's doc page can be summarised without panicking (they contain multi-byte text such as "Ω").
    #[test]
    fn every_part_answer_is_safe() {
        let sim = crate::sim::Sim::new();
        for ty in crate::catalog::catalog().parts.keys() {
            let a = super::answer(&sim, &format!("what does a {} do", ty.replace('_', " ")));
            assert!(!a.is_empty());
        }
    }
}
