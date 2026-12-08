//! Vector export of the schematic (File > Export > Schematic as SVG): sharp at any size, for worksheets, reports and
//! printing. Part symbols are the same SVG files the canvas draws, placed and mirrored the same way; wires follow the
//! canvas's routes. The light style swaps the symbols' white strokes to black for paper.

use super::canvas::route;
use super::draw::{comp_rect_world, comp_size, part_subtitle, port_dir, port_world};
use crate::catalog;
use crate::model::{split_ep, Circuit};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The inside of a symbol file and its viewBox.
fn symbol(name: &str, light: bool) -> Option<(String, String)> {
    let bytes = catalog::svg_bytes(name)?;
    let text = std::str::from_utf8(bytes).ok()?;
    let open_end = text.find("<svg").and_then(|i| text[i..].find('>').map(|j| i + j))?;
    let tag = &text[..open_end];
    let view = tag.split("viewBox=\"").nth(1).and_then(|r| r.split('"').next()).map(|s| s.to_string());
    let close = text.rfind("</svg>")?;
    let mut inner = text[open_end + 1..close].to_string();
    if light {
        // white ink on the dark canvas becomes black ink on paper (and the black details inside become white)
        inner = inner.replace("#fff\"", "\u{1}").replace("#ffffff\"", "\u{1}").replace("#000\"", "#fff\"").replace("#000000\"", "#fff\"").replace('\u{1}', "#000\"");
    }
    let view = view.unwrap_or_else(|| {
        let num = |k: &str| tag.split(&format!("{k}=\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or("0").to_string();
        format!("0 0 {} {}", num("width"), num("height"))
    });
    Some((inner, view))
}

pub fn export_svg(c: &Circuit, title: &str, light: bool) -> String {
    let (bg, ink, wire, faint) = if light { ("#ffffff", "#111827", "#1f2937", "#6b7280") } else { ("#0b0f16", "#e7ecf3", "#5ea1ff", "#8c99ad") };
    // bounds of everything, with a margin
    let mut min = (f32::MAX, f32::MAX);
    let mut max = (f32::MIN, f32::MIN);
    for comp in c.components.values() {
        let r = comp_rect_world(comp);
        min = (min.0.min(r.min.x), min.1.min(r.min.y));
        max = (max.0.max(r.max.x), max.1.max(r.max.y + 30.0));
    }
    // wire routes can loop outside the parts
    let routes: Vec<Vec<egui::Pos2>> = c
        .wires
        .values()
        .filter_map(|wr| {
            let (ca, pa) = split_ep(&wr.a);
            let (cb, pb) = split_ep(&wr.b);
            let (c1, c2) = (c.components.get(ca)?, c.components.get(cb)?);
            let (a, b) = (port_world(c1, pa)?, port_world(c2, pb)?);
            Some(route(a, port_dir(c1, pa), b, port_dir(c2, pb)))
        })
        .collect();
    for p in routes.iter().flatten() {
        min = (min.0.min(p.x), min.1.min(p.y));
        max = (max.0.max(p.x), max.1.max(p.y));
    }
    if min.0 > max.0 {
        min = (0.0, 0.0);
        max = (400.0, 300.0);
    }
    let pad = 40.0;
    let (x0, y0) = (min.0 - pad, min.1 - pad - 30.0);
    let (w, h) = (max.0 - min.0 + 2.0 * pad, max.1 - min.1 + 2.0 * pad + 30.0);
    let mut out = String::new();
    out.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"{x0:.1} {y0:.1} {w:.1} {h:.1}\" font-family=\"Segoe UI, DejaVu Sans, Arial, sans-serif\">\n"
    ));
    out.push_str(&format!("<title>{}</title>\n", esc(title)));
    out.push_str(&format!("<rect x=\"{x0:.1}\" y=\"{y0:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"{bg}\"/>\n"));
    out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"16\" font-weight=\"bold\" fill=\"{ink}\">{}</text>\n", x0 + 16.0, y0 + 26.0, esc(title)));
    // wires underneath the parts
    out.push_str(&format!("<g fill=\"none\" stroke=\"{wire}\" stroke-width=\"2.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n"));
    for pts in &routes {
        let d: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        out.push_str(&format!("  <polyline points=\"{}\"/>\n", d.join(" ")));
    }
    out.push_str("</g>\n");
    for comp in c.components.values() {
        let size = comp_size(comp);
        let (x, y) = (comp.x, comp.y);
        if comp.ty == "rpi" {
            out.push_str(&format!("<g><rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"10\" fill=\"{}\" stroke=\"{ink}\" stroke-width=\"1.5\"/>\n", size.x, size.y, if light { "#ecfdf5" } else { "#0f5132" }));
            out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"{ink}\">Raspberry Pi</text>\n", x + size.x / 2.0, y + 26.0));
            for p in crate::pins::pins() {
                if let Some(pt) = port_world(comp, &p.port) {
                    let anchor = if p.right { "end" } else { "start" };
                    let tx = if p.right { pt.x - 10.0 } else { pt.x + 10.0 };
                    out.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{ink}\"/>", pt.x, pt.y));
                    out.push_str(&format!("<text x=\"{tx:.1}\" y=\"{:.1}\" font-size=\"10\" text-anchor=\"{anchor}\" fill=\"{ink}\">{} {}</text>\n", pt.y + 3.5, p.phys, esc(p.name)));
                }
            }
            out.push_str("</g>\n");
            continue;
        }
        match symbol(&comp.ty, light) {
            Some((inner, view)) => {
                let flip = if comp.flip { format!(" translate({:.1},0) scale(-1,1)", size.x) } else { String::new() };
                out.push_str(&format!("<g transform=\"translate({x:.1},{y:.1}){flip}\"><svg width=\"{:.1}\" height=\"{:.1}\" viewBox=\"{view}\" preserveAspectRatio=\"none\" overflow=\"visible\">{inner}</svg></g>\n", size.x, size.y));
            }
            None => {
                let label = catalog::part(&comp.ty).map(|d| d.title.clone()).unwrap_or_else(|| comp.ty.clone());
                out.push_str(&format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\" fill=\"none\" stroke=\"{ink}\"/>", size.x, size.y));
                out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>\n", x + size.x / 2.0, y + size.y / 2.0 + 4.0, esc(&label)));
            }
        }
        // name and value under the part, as on the canvas
        let sub = part_subtitle(comp);
        let label = if sub.is_empty() { comp.name.clone() } else { format!("{} · {}", comp.name, sub) };
        out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" text-anchor=\"middle\" fill=\"{faint}\" stroke=\"{bg}\" stroke-width=\"4\" paint-order=\"stroke\" stroke-linejoin=\"round\">{}</text>\n", x + size.x / 2.0, y + size.y + 16.0, esc(&label)));
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn exports_every_project_as_wellformed_svg() {
        for p in crate::project::all().iter().take(30) {
            let mut c = crate::model::Circuit::from_project(&p.circuit);
            if crate::layout::needs_layout(&c) {
                crate::layout::tidy(&mut c);
            }
            for light in [true, false] {
                let s = super::export_svg(&c, &p.title, light);
                assert!(s.starts_with("<?xml") && s.trim_end().ends_with("</svg>"));
                assert_eq!(s.matches("<svg").count(), s.matches("</svg>").count(), "{}", p.id);
                assert!(!s.contains("NaN") && !s.contains("inf"), "{}", p.id);
                // developer aid: CIRCUITVILLE_SVG_OUT=<folder> writes the drawings to look at
                if let Ok(dir) = std::env::var("CIRCUITVILLE_SVG_OUT") {
                    let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}-{}.svg", p.id, if light { "light" } else { "dark" })), &s);
                }
            }
        }
    }
}
