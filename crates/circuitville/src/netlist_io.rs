//! Engineering file formats: SPICE netlists (export + import of the common parts) and KiCad netlists (export).
//!
//! SPICE (.cir) is understood by ngspice, LTspice and friends, so a Circuitville circuit can be checked or extended there.
//! Parts without a SPICE equivalent (sensors, ICs, the Raspberry Pi) are written as comments / sub-circuit calls so
//! nothing is silently lost; `import_spice` reads R, C, L, V, D (as LED/diode), Q (NPN/PNP) lines back.

use crate::catalog;
use crate::model::{param_f, param_s, Circuit};
use crate::netlist::Nets;
use crate::pins::{self, PinKind};
use std::collections::BTreeMap;

fn node_names(c: &Circuit, nets: &Nets) -> BTreeMap<String, String> {
    // ground ("0") = the Pi's GND net, else the first battery's minus, else the first net
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut ground: Option<String> = None;
    if let Some(pi) = c.pi() {
        if let Some(p) = pins::pins().iter().find(|p| p.kind == PinKind::Gnd) {
            ground = Some(nets.net(pi, &p.port));
        }
    }
    if ground.is_none() {
        if let Some(b) = c.components.values().find(|x| x.ty == "battery") {
            ground = Some(nets.net(&b.id, "minus"));
        }
    }
    let mut n = 0;
    for net in nets.members.keys() {
        if Some(net) == ground.as_ref() {
            names.insert(net.clone(), "0".into());
        } else {
            n += 1;
            // friendly names for the Pi rails and GPIO pins
            let mut label = format!("n{n}");
            if let Some(pi) = c.pi() {
                for m in &nets.members[net] {
                    let (cid, port) = crate::model::split_ep(m);
                    if cid == pi {
                        label = match pins::port_info(port).map(|i| i.kind) {
                            Some(PinKind::V3) => "V3V3".into(),
                            Some(PinKind::V5) => "V5V".into(),
                            Some(PinKind::Gpio) => port.to_string(),
                            _ => label,
                        };
                        break;
                    }
                }
            }
            names.insert(net.clone(), label);
        }
    }
    names
}

pub fn export_spice(c: &Circuit, title: &str) -> String {
    let nets = Nets::new(c);
    let nn = node_names(c, &nets);
    let n = |cid: &str, port: &str| nn.get(&nets.net(cid, port)).cloned().unwrap_or_else(|| "0".into());
    let mut out = format!("* {title}\n* Exported from Circuitville. Node 0 is ground.\n");
    let mut models = std::collections::BTreeSet::new();
    let mut has_sources = false;
    if c.pi().is_some() {
        out.push_str("* Raspberry Pi rails and pins (GPIO levels are program-driven; set them with PULSE/PWL sources as needed)\nVV3V3 V3V3 0 DC 3.3\nVV5V V5V 0 DC 5\n");
        has_sources = true;
    }
    for (cid, comp) in &c.components {
        let name = comp.name.replace(' ', "_");
        match comp.ty.as_str() {
            "resistor" => out.push_str(&format!("R{name} {} {} {}\n", n(cid, "a"), n(cid, "b"), param_f(&comp.params, "ohms"))),
            "capacitor" => out.push_str(&format!("C{name} {} {} {}u\n", n(cid, "a"), n(cid, "b"), param_f(&comp.params, "uf"))),
            "inductor" => out.push_str(&format!("L{name} {} {} {}\n", n(cid, "a"), n(cid, "b"), param_f(&comp.params, "henries"))),
            "battery" => {
                has_sources = true;
                out.push_str(&format!("V{name} {} {} DC {}\n", n(cid, "plus"), n(cid, "minus"), param_f(&comp.params, "volts")));
            }
            "led" | "led_ir" => {
                let m = format!("LED_{}", param_s(&comp.params, "color").to_uppercase());
                let (vf, _) = crate::parts::led_color(param_s(&comp.params, "color"));
                models.insert(format!(".model {m} D(IS=1e-20 N={:.2} RS=5 BV=5)", vf / 0.0517 / 2.0f64.max(1.0)).replace("N=", "N="));
                out.push_str(&format!("D{name} {} {} {m}\n", n(cid, "anode"), n(cid, "cathode")));
            }
            "diode" => {
                models.insert(".model D1N4007 D(IS=2.5e-9 N=1.8 RS=0.04 BV=1000)".into());
                out.push_str(&format!("D{name} {} {} D1N4007\n", n(cid, "anode"), n(cid, "cathode")));
            }
            "schottky_1n5819" => {
                models.insert(".model D1N5819 D(IS=1e-5 N=1.1 RS=0.05 BV=40)".into());
                out.push_str(&format!("D{name} {} {} D1N5819\n", n(cid, "anode"), n(cid, "cathode")));
            }
            "zener_diode" => {
                models.insert(format!(".model DZ{} D(IS=1e-12 BV={} IBV=5m)", param_f(&comp.params, "vz"), param_f(&comp.params, "vz")));
                out.push_str(&format!("D{name} {} {} DZ{}\n", n(cid, "anode"), n(cid, "cathode"), param_f(&comp.params, "vz")));
            }
            "npn_2n2222" | "npn_2n3904" | "npn_bc547" => {
                models.insert(".model QNPN NPN(BF=100 IS=1e-14)".into());
                out.push_str(&format!("Q{name} {} {} {} QNPN\n", n(cid, "c"), n(cid, "b"), n(cid, "e")));
            }
            "pnp_2n2907" | "pnp_bc557" => {
                models.insert(".model QPNP PNP(BF=100 IS=1e-14)".into());
                out.push_str(&format!("Q{name} {} {} {} QPNP\n", n(cid, "c"), n(cid, "b"), n(cid, "e")));
            }
            "button" | "pushbutton_6mm" | "toggle_switch" | "tilt_switch" | "reed_switch" => {
                out.push_str(&format!("R{name} {} {} 0.05 ; switch (closed = 0.05 ohm, open = no part)\n", n(cid, "a"), n(cid, "b")));
            }
            "voltmeter" => out.push_str(&format!("R{name} {} {} 10Meg ; voltmeter\n", n(cid, "plus"), n(cid, "minus"))),
            "ammeter" => out.push_str(&format!("V{name} {} {} DC 0 ; ammeter (a 0 V source: read its current)\n", n(cid, "in"), n(cid, "out"))),
            "rpi" => {}
            other => out.push_str(&format!("* {name} ({other}) has no SPICE model; pins: {}\n", catalog::part(other).map(|d| d.ports.iter().map(|p| format!("{}={}", p.name, n(cid, &p.name))).collect::<Vec<_>>().join(" ")).unwrap_or_default())),
        }
    }
    for m in models {
        out.push_str(&m);
        out.push('\n');
    }
    out.push_str(".op\n");
    if !has_sources {
        out.push_str("* note: this circuit has no voltage source\n");
    }
    out.push_str(".end\n");
    out
}

/// A SPICE number: `4.7k`, `10Meg`, `100n`, `2.2uF`, `5V`, `1e3`... Scale letters as in SPICE (t g meg k m u n p f, also
/// `mil`), any unit letters after them are ignored. None when it does not start with a number.
fn spice_value(s: &str) -> Option<f64> {
    let t = s.trim().to_lowercase();
    let t = t.strip_prefix("dc=").or_else(|| t.strip_prefix("value=")).unwrap_or(&t);
    // the longest prefix that parses as a number
    let numlen = t.char_indices().map(|(i, c)| i + c.len_utf8()).filter(|&end| t[..end].parse::<f64>().is_ok()).last()?;
    let x: f64 = t[..numlen].parse().ok()?;
    let rest = &t[numlen..];
    let mul = if rest.starts_with("meg") {
        1e6
    } else if rest.starts_with("mil") {
        25.4e-6
    } else {
        match rest.chars().next() {
            Some('t') => 1e12,
            Some('g') => 1e9,
            Some('k') => 1e3,
            Some('m') => 1e-3,
            Some('u') | Some('µ') | Some('μ') => 1e-6,
            Some('n') => 1e-9,
            Some('p') => 1e-12,
            Some('f') => 1e-15,
            _ => 1.0,
        }
    };
    let v = x * mul;
    v.is_finite().then_some(v)
}

fn value(s: &str) -> f64 {
    spice_value(s).unwrap_or(0.0)
}

/// Read R, C, L, V (battery), D (LED), Q (NPN/PNP) lines; node "0" becomes a shared ground wire target.
pub fn import_spice(text: &str) -> Result<Circuit, String> {
    let mut c = Circuit::default();
    let mut node_ports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut k = 0;
    // Windows (CRLF) and old Mac (CR) line ends, and a UTF-8 byte-order mark, are all fine
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for raw in text.split(['\n', '\r']).map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with('*') && !l.starts_with('.') && !l.starts_with('+')) {
        let (line, tag) = match raw.split_once(';') { Some((a, b)) => (a.trim(), b.trim().to_lowercase()), None => (raw, String::new()) };
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 4 {
            continue;
        }
        let Some(kind) = f[0].chars().next().map(|c| c.to_ascii_uppercase()) else { continue };
        // a value that is not a number means this is not an element line (e.g. the free-text title line of a deck)
        if matches!(kind, 'R' | 'C' | 'L') && !tag.starts_with("voltmeter") && !tag.starts_with("switch") && spice_value(f[3]).is_none() {
            continue;
        }
        let (ty, ports, params): (&str, Vec<&str>, serde_json::Map<String, serde_json::Value>) = match kind {
            'R' if tag.starts_with("voltmeter") => ("voltmeter", vec!["plus", "minus"], serde_json::Map::new()),
            'R' if tag.starts_with("switch") => ("toggle_switch", vec!["a", "b"], serde_json::Map::new()),
            'R' => ("resistor", vec!["a", "b"], [("ohms".to_string(), serde_json::json!(value(f[3])))].into_iter().collect()),
            'V' if tag.starts_with("ammeter") => ("ammeter", vec!["in", "out"], serde_json::Map::new()),
            'C' => ("capacitor", vec!["a", "b"], [("uf".to_string(), serde_json::json!(value(f[3]) * 1e6))].into_iter().collect()),
            'L' => ("inductor", vec!["a", "b"], [("henries".to_string(), serde_json::json!(value(f[3])))].into_iter().collect()),
            'V' => {
                // "V1 a 0 5", "V1 a 0 DC 5", "V1 a 0 DC=5"
                let v = f[3..].iter().filter(|t| !t.eq_ignore_ascii_case("dc")).find_map(|t| spice_value(t)).unwrap_or(0.0);
                ("battery", vec!["plus", "minus"], [("volts".to_string(), serde_json::json!(v))].into_iter().collect())
            }
            'D' => {
                let m = f.get(3).copied().unwrap_or("").to_uppercase();
                let color = ["RED", "YELLOW", "GREEN", "BLUE", "WHITE"].into_iter().find(|c| m.contains(&format!("LED_{c}")));
                match color {
                    Some(col) => ("led", vec!["anode", "cathode"], [("color".to_string(), serde_json::json!(col.to_lowercase()))].into_iter().collect()),
                    None => ("diode", vec!["anode", "cathode"], serde_json::Map::new()),
                }
            }
            'Q' if f.len() >= 5 => {
                let ty = if f[4].to_uppercase().contains("PNP") { "pnp_2n2907" } else { "npn_2n2222" };
                (ty, vec!["c", "b", "e"], serde_json::Map::new())
            }
            _ => continue,
        };
        let Some(id) = c.add_component(ty, 0.0, 0.0, Some(&params), None, None) else { continue };
        k += 1;
        for (i, port) in ports.iter().enumerate() {
            node_ports.entry(f[1 + i].to_string()).or_default().push(format!("{id}.{port}"));
        }
    }
    if k == 0 {
        return Err("No supported lines (R, C, L, V, D, Q) found in that SPICE file.".into());
    }
    for (_, eps) in node_ports {
        for w in eps.windows(2) {
            c.add_wire(&w[0], &w[1]);
        }
    }
    crate::layout::tidy(&mut c);
    Ok(c)
}

/// KiCad netlist (.net, S-expression) for the parts and nets.
pub fn export_kicad(c: &Circuit, title: &str) -> String {
    let nets = Nets::new(c);
    let mut s = format!("(export (version \"E\")\n  (design (source \"{title}\") (tool \"Circuitville\"))\n  (components\n");
    for (cid, comp) in &c.components {
        let val = match comp.ty.as_str() {
            "resistor" => format!("{}", param_f(&comp.params, "ohms")),
            _ => catalog::part(&comp.ty).map(|d| d.title.clone()).unwrap_or_else(|| comp.ty.clone()),
        };
        s.push_str(&format!("    (comp (ref \"{}\") (value \"{}\") (libsource (lib \"circuitville\") (part \"{}\")) (tstamp \"{cid}\"))\n", comp.name, val, comp.ty));
    }
    s.push_str("  )\n  (nets\n");
    for (i, (net, members)) in nets.members.iter().enumerate() {
        if members.len() < 2 {
            continue;
        }
        s.push_str(&format!("    (net (code \"{}\") (name \"{net}\")\n", i + 1));
        for m in members {
            let (cid, port) = crate::model::split_ep(m);
            if let Some(comp) = c.components.get(cid) {
                s.push_str(&format!("      (node (ref \"{}\") (pin \"{port}\"))\n", comp.name));
            }
        }
        s.push_str("    )\n");
    }
    s.push_str("  )\n)\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spice_values() {
        assert_eq!(spice_value("4.7k"), Some(4700.0));
        assert_eq!(spice_value("10Meg"), Some(10e6));
        assert!((spice_value("2.2uF").unwrap() - 2.2e-6).abs() < 1e-12);
        assert!((spice_value("100n").unwrap() - 1e-7).abs() < 1e-15);
        assert_eq!(spice_value("5V"), Some(5.0));
        assert_eq!(spice_value("1e3"), Some(1000.0));
        assert_eq!(spice_value("inf"), None);
        assert_eq!(spice_value("NaN"), None);
        assert_eq!(spice_value("test"), None);
    }

    #[test]
    fn import_crlf_bom_and_title() {
        let text = "\u{feff}Rectifier test deck words\r\nV1 vcc 0 DC 3.3V\r\nR1 vcc a 330\r\nD1 a 0 LED_RED\r\n.end\r\n";
        let c = import_spice(text).expect("imports");
        assert_eq!(c.components.len(), 3, "{:?}", c.components.keys().collect::<Vec<_>>());
        let bat = c.components.values().find(|x| x.ty == "battery").unwrap();
        assert!((param_f(&bat.params, "volts") - 3.3).abs() < 1e-9);
        let r = c.components.values().find(|x| x.ty == "resistor").unwrap();
        assert_eq!(param_f(&r.params, "ohms"), 330.0);
        // old Mac line ends too
        assert_eq!(import_spice("R1 a 0 1k\rR2 a 0 2k\r").unwrap().components.len(), 2);
    }
}
