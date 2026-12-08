//! Problems panel data + the two static checkers: ERC (topological) and DC (worst-case GPIO scenarios).

use crate::catalog;
use crate::evaluate::{evaluate, Memo};
use crate::model::{split_ep, Circuit};
use crate::netlist::Nets;
use crate::pins::{self, PinKind};
use crate::sim::{PinState, Pull};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sev {
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FixKind {
    InsertSeriesResistor { led: String, ohms: u32 },
    FlipPart { comp: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub label: String,
    pub kind: FixKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub id: String,
    pub code: String,
    pub severity: Sev,
    pub message: String,
    pub why: String,
    pub doc: String,
    /// (component, port) pairs to highlight
    pub targets: Vec<(String, String)>,
    pub fix: Option<Fix>,
    pub runtime: bool,
}

pub fn problem(code: &str, severity: Sev, message: String, why: &str, doc: &str, targets: Vec<(String, String)>, fix: Option<Fix>) -> Problem {
    let mut t: Vec<String> = targets.iter().map(|(c, p)| format!("{c}.{p}")).collect();
    t.sort();
    Problem { id: format!("{code}:{}", t.join(",")), code: code.into(), severity, message, why: why.into(), doc: doc.into(), targets, fix, runtime: false }
}

fn pi_port(kind: PinKind) -> String {
    pins::pins().iter().find(|p| p.kind == kind).map(|p| p.port.clone()).unwrap_or_default()
}

pub fn run_erc(c: &Circuit) -> Vec<Problem> {
    let mut out = vec![];
    if c.components.is_empty() {
        return out;
    }
    let nets = Nets::new(c);
    let pi = c.pi().map(|s| s.to_string());
    let mut wired = std::collections::HashSet::new();
    for w in c.wires.values() {
        wired.insert(w.a.clone());
        wired.insert(w.b.clone());
    }
    // 1. unconnected required ports
    for (cid, comp) in &c.components {
        let Some(def) = catalog::part(&comp.ty) else { continue };
        for p in &def.ports {
            if p.required && !wired.contains(&format!("{cid}.{}", p.name)) {
                out.push(problem(
                    "unconnected_pin", Sev::Error,
                    format!("{}: “{}” isn't connected to anything.", comp.name, p.label),
                    "Electricity needs a complete loop. A loose end means no current can flow through this part.",
                    &format!("components/{}", comp.ty), vec![(cid.clone(), p.name.clone())], None,
                ));
            }
        }
    }
    // 2. per-net checks
    if let Some(pi) = &pi {
        for net in nets.members.keys() {
            let kinds = nets.pi_kinds(c, net);
            let gpios = nets.pi_gpios(c, net);
            let tg: Vec<(String, String)> = gpios.iter().map(|g| (pi.clone(), format!("GPIO{g}"))).collect();
            let rails: Vec<PinKind> = [PinKind::V3, PinKind::V5, PinKind::Gnd].into_iter().filter(|k| kinds.contains(k)).collect();
            if rails.len() > 1 {
                let name = |k: &PinKind| match k { PinKind::V3 => "3.3 V", PinKind::V5 => "5 V", _ => "GND (0 V)" };
                out.push(problem(
                    "power_short", Sev::Error,
                    format!("Short circuit: {} are connected together.", rails.iter().map(name).collect::<Vec<_>>().join(" and ")),
                    "Joining two different supply levels with a wire lets huge current flow. On real hardware this can crash or destroy the Pi.",
                    "concepts/short-circuit", rails.iter().map(|k| (pi.clone(), pi_port(*k))).collect(), None,
                ));
            }
            if kinds.contains(&PinKind::V5) && !gpios.is_empty() {
                let mut t = tg.clone();
                t.push((pi.clone(), pi_port(PinKind::V5)));
                out.push(problem(
                    "5v_to_gpio", Sev::Error,
                    format!("The 5 V rail is connected to GPIO{}. GPIO pins only tolerate 3.3 V.", gpios[0]),
                    "Pi pins are 3.3 V logic. 5 V into a GPIO pin can permanently damage the chip.", "concepts/3v3-vs-5v", t, None,
                ));
            }
            if gpios.len() > 1 && rails.is_empty() {
                let mut g = gpios.clone();
                g.sort();
                out.push(problem(
                    "gpio_gpio_short", Sev::Error,
                    format!("GPIO{} are wired directly together.", g.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" and GPIO")),
                    "If one pin is an output HIGH and the other an output LOW, they fight each other and one can be damaged.", "concepts/short-circuit", tg.clone(), None,
                ));
            }
            if kinds.contains(&PinKind::V3) && !gpios.is_empty() {
                out.push(problem(
                    "gpio_on_3v3", Sev::Warning, format!("GPIO{} is wired straight to the 3.3 V rail.", gpios[0]),
                    "The pin will always read HIGH. If your code ever drives it LOW it would fight the supply.", "concepts/3v3-vs-5v", tg.clone(), None,
                ));
            }
        }
    }
    // 2a. battery with + and - joined
    for (cid, comp) in &c.components {
        if comp.ty == "battery" && nets.net(cid, "plus") == nets.net(cid, "minus") {
            out.push(problem(
                "battery_short", Sev::Error, format!("Short circuit: the + and − of {} are connected together.", comp.name),
                "Nothing limits the current, so it is only held back by the battery's tiny internal resistance. A real battery would get very hot and could burst. Put a resistor or other load between + and −.",
                "concepts/short-circuit", vec![(cid.clone(), "plus".into()), (cid.clone(), "minus".into())], None,
            ));
        }
    }
    // 2b. I2C address collisions
    let mut by_addr: BTreeMap<(String, u32), Vec<String>> = BTreeMap::new();
    for (cid, comp) in &c.components {
        if let Some(def) = catalog::part(&comp.ty) {
            if let Some(a) = def.i2c_addr {
                let addr = match comp.params.get("address").and_then(|v| v.as_u64()) {
                    Some(x) if x != 0 => x as u32,
                    _ => a,
                };
                by_addr.entry((nets.net(cid, "sda"), addr)).or_default().push(cid.clone());
            }
        }
    }
    for ((_, addr), ids) in by_addr {
        if ids.len() > 1 {
            out.push(problem(
                "i2c_address_collision", Sev::Error,
                format!("{} both use I²C address 0x{addr:02x}.", ids.iter().map(|i| c.components[i].name.clone()).collect::<Vec<_>>().join(" and ")),
                "Every device on an I²C bus needs its own address, otherwise they answer at the same time and the Pi gets garbage. Change one device's address (many have a jumper or pin for it).",
                "concepts/i2c", ids.iter().map(|i| (i.clone(), "sda".into())).collect(), None,
            ));
        }
    }
    // 3. islands with no link to the Pi
    if let Some(pi) = &pi {
        for (cid, comp) in &c.components {
            if comp.ty == "rpi" {
                continue;
            }
            let Some(def) = catalog::part(&comp.ty) else { continue };
            let mine: Vec<String> = def.ports.iter().map(|p| nets.net(cid, &p.name)).collect();
            let mut seen_nets: std::collections::HashSet<String> = mine.iter().cloned().collect();
            let mut frontier = mine.clone();
            let mut comp_seen = std::collections::HashSet::from([cid.clone()]);
            let mut touched = false;
            while let Some(n) = frontier.pop() {
                if !nets.pi_kinds(c, &n).is_empty() {
                    touched = true;
                }
                for ep in nets.members.get(&n).into_iter().flatten() {
                    let (oc, _) = split_ep(ep);
                    if comp_seen.contains(oc) || oc == pi {
                        continue;
                    }
                    comp_seen.insert(oc.to_string());
                    if let Some(od) = c.components.get(oc).and_then(|x| catalog::part(&x.ty)) {
                        for p in &od.ports {
                            let nn = nets.net(oc, &p.name);
                            if seen_nets.insert(nn.clone()) {
                                frontier.push(nn);
                            }
                        }
                    }
                }
            }
            let all_wired = def.ports.iter().all(|p| wired.contains(&format!("{cid}.{}", p.name)));
            if !touched && all_wired {
                out.push(problem(
                    "not_connected_to_pi", Sev::Warning, format!("{} isn't connected to the Raspberry Pi.", comp.name),
                    "This part (and the parts it's wired to) forms an island: nothing powers it and your code can't see it.",
                    &format!("components/{}", comp.ty), vec![(cid.clone(), String::new())], None,
                ));
            }
        }
    }
    out
}

const E_SERIES: [u32; 8] = [100, 150, 220, 270, 330, 470, 680, 1000];

pub fn suggest_resistor(vf: f64, supply: f64) -> u32 {
    let need = (supply - vf).max(0.2) / 0.005;
    for r in E_SERIES {
        if r as f64 >= need {
            return r;
        }
    }
    ((need / 1000.0).ceil() as u32) * 1000
}

fn led_vf(color: &str) -> f64 {
    crate::parts::led_color(color).0
}

pub fn run_dc(c: &Circuit) -> Vec<Problem> {
    let Some(pi) = c.pi().map(|s| s.to_string()) else { return run_dc_basic(c) };
    if !c.components.values().any(|x| x.ty != "rpi") {
        return vec![];
    }
    let nets = Nets::new(c);
    let mut conn: Vec<(u8, bool)> = vec![];
    for p in pins::pins() {
        let Some(b) = p.bcm else { continue };
        let n = nets.net(&pi, &p.port);
        let others: Vec<&String> = nets.members[&n].iter().filter(|e| !e.starts_with(&format!("{pi}."))).collect();
        let input_only = |e: &str| {
            let (cid, port) = split_ep(e);
            c.components.get(cid).and_then(|x| catalog::part(&x.ty)).map(|d| d.interactive.is_some() || d.ports.iter().any(|q| q.name == port && q.kind == "output")).unwrap_or(false)
        };
        let has_btn = others.iter().any(|e| input_only(e));
        if !others.is_empty() {
            conn.push((b, has_btn));
        }
    }
    let mut scenarios: Vec<(String, BTreeMap<u8, PinState>)> = vec![("nothing driven".into(), BTreeMap::new())];
    for (b, has_btn) in &conn {
        if !has_btn {
            scenarios.push((format!("GPIO{b} HIGH"), BTreeMap::from([(*b, PinState { out: true, level: true, ..PinState::default_for(*b) })])));
            scenarios.push((format!("GPIO{b} LOW"), BTreeMap::from([(*b, PinState { out: true, level: false, ..PinState::default_for(*b) })])));
        }
    }
    let drivers: BTreeMap<u8, PinState> = conn.iter().filter(|(_, h)| !h).map(|(b, _)| (*b, PinState { out: true, level: true, ..PinState::default_for(*b) })).collect();
    if drivers.len() > 1 {
        scenarios.push(("all connected pins HIGH".into(), drivers));
    }
    let mut worst_led: BTreeMap<String, (f64, String)> = BTreeMap::new();
    let mut max_fwd: HashMap<String, f64> = HashMap::new();
    let mut max_rev: HashMap<String, f64> = HashMap::new();
    let mut rail_worst = (0.0f64, String::new());
    let mut total_worst = (0.0f64, String::new());
    let mut pin_worst: BTreeMap<u8, (f64, String)> = BTreeMap::new();
    let mut memo = Memo::default();
    for (label, ps) in &scenarios {
        let ev = evaluate(c, &mut HashMap::new(), ps, nets.clone(), true, 0.0, &mut memo);
        for (cid, comp) in &c.components {
            if comp.ty == "led" {
                let i = ev.sol.current(cid) * 1000.0;
                let vd = ev.sol.v(&ev.nets.net(cid, "anode")) - ev.sol.v(&ev.nets.net(cid, "cathode"));
                if i > worst_led.get(cid).map(|x| x.0).unwrap_or(0.0) {
                    worst_led.insert(cid.clone(), (i, label.clone()));
                }
                let e = max_fwd.entry(cid.clone()).or_insert(0.0);
                *e = e.max(i);
                let e = max_rev.entry(cid.clone()).or_insert(f64::MIN);
                *e = e.max(-vd);
            }
        }
        let mut tot = 0.0;
        for (b, info) in &ev.pins {
            if info.st.out && ps.contains_key(b) {
                tot += info.current_ma.max(0.0);
                if info.current_ma.abs() > pin_worst.get(b).map(|x| x.0).unwrap_or(0.0) {
                    pin_worst.insert(*b, (info.current_ma.abs(), label.clone()));
                }
            }
        }
        if tot > total_worst.0 {
            total_worst = (tot, label.clone());
        }
        for (k, v) in &ev.sol.currents {
            if k.starts_with("rail:3v3") && v.abs() * 1000.0 > rail_worst.0 {
                rail_worst = (v.abs() * 1000.0, label.clone());
            }
        }
    }
    let mut out = vec![];
    for (cid, (i, label)) in &worst_led {
        let comp = &c.components[cid];
        let rating = if comp.params.contains_key("max_ma") { crate::model::param_f(&comp.params, "max_ma") } else { 20.0 };
        if *i > rating * 1.05 {
            let sev = if *i > rating * 1.5 { Sev::Error } else { Sev::Warning };
            let r = suggest_resistor(led_vf(crate::model::param_s(&comp.params, "color")), 3.3);
            let consequence = if sev == Sev::Error { "It would burn out (the LED goes dark for good)." } else { "That is above its rating and shortens its life." };
            out.push(problem(
                "led_overcurrent", sev,
                format!("{} would draw about {i:.0} mA when {label}; it is rated for {rating:.0} mA and a Pi pin can safely supply about {:.0} mA. {consequence}", comp.name, pins::PIN_RATED_MA),
                "An LED has almost no resistance once it turns on, so something must limit the current. That job belongs to a resistor in series.",
                "concepts/current-limiting", vec![(cid.clone(), "anode".into())],
                Some(Fix { label: format!("Add a {r} Ω resistor in series"), kind: FixKind::InsertSeriesResistor { led: cid.clone(), ohms: r } }),
            ));
        }
    }
    for (cid, comp) in &c.components {
        if comp.ty == "led" && max_fwd.get(cid).copied().unwrap_or(0.0) < 0.05 && max_rev.get(cid).copied().unwrap_or(f64::MIN) > 1.0 {
            out.push(problem(
                "led_backwards", Sev::Warning, format!("{} is wired backwards and will never light.", comp.name),
                "An LED only conducts one way: current must enter the anode (+) and leave the cathode (−).", "components/led", vec![(cid.clone(), "anode".into())],
                Some(Fix { label: "Flip the LED".into(), kind: FixKind::FlipPart { comp: cid.clone() } }),
            ));
        }
    }
    for (b, (i, label)) in &pin_worst {
        if *i > pins::PIN_RATED_MA * 1.05 {
            out.push(problem(
                "pin_overcurrent", if *i > pins::PIN_DAMAGE_MA { Sev::Error } else { Sev::Warning },
                format!("GPIO{b} would have to supply about {i:.0} mA when {label}. A pin should stay under {:.0} mA.", pins::PIN_RATED_MA),
                "Each GPIO pin is a tiny driver. Too much current overheats it and can permanently damage the pin.", "concepts/current-limiting", vec![(pi.clone(), format!("GPIO{b}"))], None,
            ));
        }
    }
    if total_worst.0 > pins::GPIO_TOTAL_MA {
        out.push(problem("gpio_total_budget", Sev::Warning,
            format!("With {} the GPIO pins together supply about {:.0} mA; the Pi's recommended total is {:.0} mA.", total_worst.1, total_worst.0, pins::GPIO_TOTAL_MA),
            "All GPIO pins share one power budget inside the chip.", "concepts/current-limiting", vec![], None));
    }
    if rail_worst.0 > pins::RAIL_3V3_MA {
        out.push(problem("rail_budget", Sev::Error, format!("The 3.3 V rail would supply about {:.0} mA.", rail_worst.0),
            "The 3.3 V rail can only deliver a few hundred milliamps.", "concepts/3v3-vs-5v", vec![], None));
    }
    out
}

/// Circuits without a Raspberry Pi (Basic Electronics): check every LED with all switches closed as the worst case.
pub fn run_dc_basic(c: &Circuit) -> Vec<Problem> {
    if c.components.is_empty() {
        return vec![];
    }
    let mut state: HashMap<String, crate::parts::State> = HashMap::new();
    for (cid, comp) in &c.components {
        let Some(def) = catalog::part(&comp.ty) else { continue };
        match def.interactive.as_deref() {
            Some("momentary") => {
                state.entry(cid.clone()).or_default().insert("pressed".into(), 1.0);
            }
            Some("toggle") => {
                let k = if def.toggle_key.is_empty() { "closed" } else { def.toggle_key.as_str() };
                state.entry(cid.clone()).or_default().insert(k.into(), 1.0);
            }
            _ => {}
        }
    }
    let ev = evaluate(c, &mut state, &BTreeMap::new(), Nets::new(c), true, 0.0, &mut Memo::default());
    let supply = c.components.values().filter(|x| x.ty == "battery").map(|x| crate::model::param_f(&x.params, "volts")).fold(0.0, f64::max);
    let supply = if supply == 0.0 { 5.0 } else { supply };
    let mut out = vec![];
    for (cid, comp) in &c.components {
        if comp.ty != "led" {
            continue;
        }
        let i = ev.sol.current(cid) * 1000.0;
        let vd = ev.sol.v(&ev.nets.net(cid, "anode")) - ev.sol.v(&ev.nets.net(cid, "cathode"));
        let rating = if comp.params.contains_key("max_ma") { crate::model::param_f(&comp.params, "max_ma") } else { 20.0 };
        if i > rating * 1.05 {
            let sev = if i > rating * 1.5 { Sev::Error } else { Sev::Warning };
            let r = suggest_resistor(led_vf(crate::model::param_s(&comp.params, "color")), supply);
            out.push(problem(
                "led_overcurrent", sev,
                format!("{} would carry about {i:.0} mA with everything switched on; it is rated for {rating:.0} mA. {}", comp.name,
                    if sev == Sev::Error { "It would burn out (the LED goes dark for good)." } else { "That is above its rating and shortens its life." }),
                "An LED has almost no resistance once it turns on, so something must limit the current. That job belongs to a resistor in series.",
                "concepts/current-limiting", vec![(cid.clone(), "anode".into())],
                Some(Fix { label: format!("Add a {r} Ω resistor in series"), kind: FixKind::InsertSeriesResistor { led: cid.clone(), ohms: r } }),
            ));
        } else if i < 0.05 && vd < -1.0 {
            out.push(problem(
                "led_backwards", Sev::Warning, format!("{} is wired backwards and will never light.", comp.name),
                "An LED only conducts one way: current must enter the anode (+) and leave the cathode (−).", "components/led", vec![(cid.clone(), "anode".into())],
                Some(Fix { label: "Flip the LED".into(), kind: FixKind::FlipPart { comp: cid.clone() } }),
            ));
        }
    }
    out
}

pub fn _unused(_: Pull) {}
