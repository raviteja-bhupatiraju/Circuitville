//! Electrical behaviour of every simulated part: what it contributes to the solver (`elements`) and what it reports
//! about the solved circuit (`live`).  Parts that have no model here are drawn and wired but electrically inert.

use crate::catalog::PartDef;
use crate::model::{param_f, param_s, Circuit, Comp};
use crate::netlist::Nets;
use crate::pins::{self, V_IH};
use crate::sim::Pull;
use crate::solver::*;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};

pub type State = HashMap<String, f64>;

#[derive(Clone, Debug, Default)]
pub struct PinView {
    pub bcm: u8,
    pub out: bool,
    pub pull: Option<Pull>,
    pub level: bool,
    pub duty: Option<f64>,
    pub freq: f64,
    pub damaged: bool,
}

impl PinView {
    /// Is this output currently driven high (steady)?
    pub fn high(&self) -> bool {
        self.out && (self.duty == Some(1.0) || (self.duty.is_none() && self.level))
    }
}

/// Read-only description of the whole circuit during one evaluation.
pub struct World<'a> {
    pub circuit: &'a Circuit,
    pub nets: &'a Nets,
    /// net -> volts for nets wired straight to a Pi 3V3/5V/GND pin
    pub rails: HashMap<String, f64>,
    pub pins: BTreeMap<u8, PinView>,
    pub pin_net: BTreeMap<u8, String>,
}

impl<'a> World<'a> {
    /// GPIO pins wired to `net`, looking through series resistors (pin -> 150 ohm -> buzzer still drives the buzzer).
    pub fn pins_on(&self, net: &str) -> Vec<PinView> {
        let mut seen = vec![net.to_string()];
        let mut todo = vec![net.to_string()];
        let mut out = vec![];
        while let Some(n) = todo.pop() {
            for (b, pn) in &self.pin_net {
                if *pn == n {
                    if let Some(p) = self.pins.get(b) {
                        out.push(p.clone());
                    }
                }
            }
            for ep in self.nets.members.get(&n).into_iter().flatten() {
                let (cid, port) = crate::model::split_ep(ep);
                if self.circuit.components.get(cid).map(|c| c.ty == "resistor").unwrap_or(false) {
                    let other = self.nets.net(cid, if port == "a" { "b" } else { "a" });
                    if !seen.contains(&other) {
                        seen.push(other.clone());
                        todo.push(other);
                    }
                }
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub why: String,
    pub doc: &'static str,
    /// disappears from Problems when the condition is gone
    pub clear: bool,
}

pub fn ev(code: &'static str, severity: Severity, message: String, why: &str, doc: &'static str, clear: bool) -> Event {
    Event { code, severity, message, why: why.to_string(), doc, clear }
}

#[derive(Clone, Debug)]
pub enum Shape {
    Rect { x: f32, y: f32, w: f32, h: f32, color: [u8; 3], alpha: f32 },
    Circle { x: f32, y: f32, r: f32, color: [u8; 3], alpha: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: [u8; 3], alpha: f32 },
    /// A bar spinning at `rps` revolutions per second.
    Spin { cx: f32, cy: f32, r: f32, rps: f32, color: [u8; 3], width: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    F(f64),
    B(bool),
    S(String),
}

impl From<f64> for V {
    fn from(x: f64) -> V {
        V::F(x)
    }
}
impl From<bool> for V {
    fn from(x: bool) -> V {
        V::B(x)
    }
}
impl From<&str> for V {
    fn from(x: &str) -> V {
        V::S(x.to_string())
    }
}
impl From<String> for V {
    fn from(x: String) -> V {
        V::S(x)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Live {
    pub label: String,
    pub current_ma: f64,
    pub lit: bool,
    pub brightness: f64,
    pub burnt: bool,
    pub color: Option<[u8; 3]>,
    pub shapes: Vec<Shape>,
    pub events: Vec<Event>,
    /// named values used by guide checks and the inspector ("volts", "angle", "sounding", ...)
    pub vals: BTreeMap<&'static str, V>,
}

impl Live {
    pub fn val(mut self, k: &'static str, v: impl Into<V>) -> Live {
        self.vals.insert(k, v.into());
        self
    }
    pub fn f(&self, k: &str) -> Option<f64> {
        match self.vals.get(k) {
            Some(V::F(x)) => Some(*x),
            Some(V::B(b)) => Some(*b as u8 as f64),
            _ => None,
        }
    }
    pub fn flag(&self, k: &str) -> bool {
        matches!(self.vals.get(k), Some(V::B(true))) || matches!(self.vals.get(k), Some(V::F(x)) if *x != 0.0)
    }
}

pub fn rgb(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255);
    [p(0), p(2), p(4)]
}

pub const LED_COLORS: &[(&str, f64, &str)] = &[
    ("red", 2.0, "#ff2a2a"), ("yellow", 2.1, "#ffd21f"), ("green", 2.2, "#2aff5a"), ("blue", 3.0, "#2a6bff"), ("white", 3.1, "#f4f4ff"),
];

pub fn led_color(name: &str) -> (f64, [u8; 3]) {
    let e = LED_COLORS.iter().find(|c| c.0 == name).unwrap_or(&LED_COLORS[0]);
    (e.1, rgb(e.2))
}

/// Perceived LED brightness 0..1 from current (eyes are roughly logarithmic).
pub fn bright(i_ma: f64, max_ma: f64) -> f64 {
    if i_ma < 0.05 { 0.0 } else { (i_ma / (max_ma * 0.3)).powf(0.6).clamp(0.0, 1.0) }
}

pub struct Ctx<'a> {
    pub id: &'a str,
    pub comp: &'a Comp,
    pub def: &'a PartDef,
    pub w: &'a World<'a>,
    pub state: &'a mut State,
    pub prev: Option<&'a Solution>,
    pub static_: bool,
    pub dt: f64,
    pub usage: &'a Cell<bool>,
}

impl<'a> Ctx<'a> {
    pub fn net(&self, port: &str) -> String {
        self.w.nets.net(self.id, port)
    }
    /// Voltage of a port in the previous settle pass (0 on the first pass).
    pub fn v(&self, port: &str) -> f64 {
        self.usage.set(true);
        self.prev.map(|s| s.v(&self.net(port))).unwrap_or(0.0)
    }
    pub fn i(&self, key: &str) -> f64 {
        self.usage.set(true);
        self.prev.map(|s| s.current(key)).unwrap_or(0.0)
    }
    /// 3.3 / 5.0 / 0.0 if the port is wired straight to a Pi power/ground pin.
    pub fn rail(&self, port: &str) -> Option<f64> {
        self.w.rails.get(&self.net(port)).copied()
    }
    pub fn p(&self, key: &str) -> f64 {
        param_f(&self.comp.params, key)
    }
    pub fn ps(&self, key: &str) -> &str {
        param_s(&self.comp.params, key)
    }
    pub fn st(&self, key: &str) -> f64 {
        self.state.get(key).copied().unwrap_or(0.0)
    }
    pub fn flag(&self, key: &str) -> bool {
        self.st(key) != 0.0
    }
    pub fn ctl(&self, key: &str) -> f64 {
        self.state.get(key).copied().unwrap_or_else(|| self.def.control(key).map(|c| c.default).unwrap_or(0.0))
    }
    pub fn members(&self, port: &str) -> Vec<(String, String, String)> {
        let net = self.net(port);
        self.w
            .nets
            .members
            .get(&net)
            .into_iter()
            .flatten()
            .filter_map(|ep| {
                let (cid, p) = crate::model::split_ep(ep);
                if cid == self.id {
                    return None;
                }
                self.w.circuit.components.get(cid).map(|c| (c.ty.clone(), cid.to_string(), p.to_string()))
            })
            .collect()
    }
    pub fn pins(&self, port: &str) -> Vec<PinView> {
        self.w.pins_on(&self.net(port))
    }
    pub fn key(&self, suffix: &str) -> String {
        format!("{}:{}", self.id, suffix)
    }
    /// Powered from a supply rail with GND on its gnd port: returns the supply voltage.
    pub fn powered(&self, vcc: &str, gnd: &str, min: f64) -> Option<f64> {
        match (self.rail(vcc), self.rail(gnd)) {
            (Some(v), Some(g)) if g == 0.0 && v >= min => Some(v),
            _ => None,
        }
    }
}

fn q(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}

fn log_interp(table: &[(f64, f64)], x: f64) -> f64 {
    if x <= table[0].0 {
        return table[0].1;
    }
    for w in table.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            let t = (x - x0) / (x1 - x0);
            return (y0.ln() * (1.0 - t) + y1.ln() * t).exp();
        }
    }
    table[table.len() - 1].1
}

struct MosSpec {
    pmos: bool,
    table: &'static [(f64, f64)],
    vth: f64,
    vfull: f64,
    rds_full: f64,
    id_max_ma: f64,
    short: &'static str,
}

fn mos_spec(ty: &str) -> Option<MosSpec> {
    Some(match ty {
        "nmos_irlz44n" => MosSpec { pmos: false, table: &[(1.0, 1e8), (1.5, 1e5), (2.0, 100.0), (2.5, 0.5), (3.0, 0.12), (3.3, 0.07), (4.0, 0.045), (4.5, 0.035), (5.0, 0.03), (10.0, 0.022)], vth: 2.0, vfull: 4.5, rds_full: 0.035, id_max_ma: 47000.0, short: "IRLZ44N" },
        "nmos_irf520" => MosSpec { pmos: false, table: &[(2.0, 1e9), (2.5, 1e5), (3.0, 3e3), (3.5, 100.0), (4.0, 12.0), (5.0, 1.5), (6.0, 0.7), (8.0, 0.35), (10.0, 0.27), (20.0, 0.2)], vth: 3.0, vfull: 10.0, rds_full: 0.27, id_max_ma: 9200.0, short: "IRF520" },
        "nmos_2n7000" => MosSpec { pmos: false, table: &[(1.0, 1e8), (1.6, 1e4), (2.0, 300.0), (2.5, 20.0), (3.3, 8.0), (4.5, 5.3), (10.0, 3.5)], vth: 2.0, vfull: 4.5, rds_full: 5.3, id_max_ma: 200.0, short: "2N7000" },
        "pmos_irf9540" => MosSpec { pmos: true, table: &[(2.0, 1e8), (3.0, 1e5), (4.0, 2e3), (5.0, 10.0), (6.0, 1.0), (8.0, 0.2), (10.0, 0.117), (20.0, 0.1)], vth: 4.0, vfull: 10.0, rds_full: 0.117, id_max_ma: 19000.0, short: "IRF9540" },
        _ => return None,
    })
}

struct BjtSpec {
    pnp: bool,
    vbe: f64,
    n_be: f64,
    vce_sat: f64,
    ic_max_ma: f64,
    i_on: f64,
    short: &'static str,
}

fn bjt_spec(ty: &str) -> Option<BjtSpec> {
    let b = |pnp, ic, short| BjtSpec { pnp, vbe: 0.7, n_be: 1.8, vce_sat: 0.0, ic_max_ma: ic, i_on: 0.0002, short };
    Some(match ty {
        "npn_2n2222" => b(false, 600.0, "2N2222"),
        "npn_2n3904" => b(false, 200.0, "2N3904"),
        "npn_bc547" => b(false, 100.0, "BC547"),
        "pnp_2n2907" => b(true, 600.0, "2N2907"),
        "pnp_bc557" => b(true, 100.0, "BC557"),
        "npn_tip120" => BjtSpec { pnp: false, vbe: 1.4, n_be: 3.6, vce_sat: 1.0, ic_max_ma: 5000.0, i_on: 0.0001, short: "TIP120" },
        _ => return None,
    })
}

/// Load kinds: (rated volts, bipolar, thing name)
fn load_spec(ty: &str) -> Option<(f64, bool, &'static str)> {
    Some(match ty {
        "dc_motor" => (6.0, true, "motor"),
        "vibration_motor" => (3.0, true, "vibration motor"),
        "solenoid" => (12.0, true, "solenoid"),
        "water_pump" => (5.0, true, "pump motor"),
        "dc_fan" => (5.0, false, "fan motor"),
        _ => return None,
    })
}

const FLYBACK: &[&str] = &["diode", "schottky_1n5819"];

/// The state key a part's interactive control flips ("pressed" for momentary parts, `toggle_key` for latching ones).
pub fn on_key(def: &PartDef) -> String {
    match def.interactive.as_deref() {
        Some("momentary") => "pressed".into(),
        _ if def.toggle_key.is_empty() => "closed".into(),
        _ => def.toggle_key.clone(),
    }
}

pub fn is_digital_sensor(def: &PartDef) -> bool {
    def.ports.len() == 3 && def.has_port("vcc") && def.has_port("out") && def.has_port("gnd") && def.interactive.is_some()
}

pub fn is_ao_do_module(def: &PartDef) -> bool {
    def.has_port("ao") && def.has_port("do") && def.has_port("vcc") && def.has_port("gnd") && !def.controls.is_empty()
}

// ============================================================================================ electrical model
pub fn elements(c: &mut Ctx) -> Vec<Elem> {
    let ty = c.comp.ty.as_str();
    let id = c.id.to_string();
    if let Some(sp) = bjt_spec(ty) {
        let (be, ce) = (c.key("be"), c.key("ce"));
        let (b, cn, e) = (c.net("b"), c.net("c"), c.net("e"));
        let (hi, lo) = if sp.pnp { (e.clone(), cn.clone()) } else { (cn.clone(), e.clone()) };
        let junction = if sp.pnp { diode(&be, &e, &b, sp.vbe, 2.0, sp.n_be, 0.005) } else { diode(&be, &b, &e, sp.vbe, 2.0, sp.n_be, 0.005) };
        let on = c.i(&be) > sp.i_on;
        let path = if on && sp.vce_sat > 0.0 { diode(&ce, &hi, &lo, sp.vce_sat, 0.5, 1.0, 0.05) } else { sw(&ce, &hi, &lo, on) };
        return vec![junction, path];
    }
    if let Some(sp) = mos_spec(ty) {
        let vgs = if sp.pmos { c.v("s") - c.v("g") } else { c.v("g") - c.v("s") };
        let rds = log_interp(sp.table, q(vgs, 0.02).max(0.0));
        let rds = format!("{rds:.3e}").parse::<f64>().unwrap_or(rds);
        let (d, s) = (c.net("d"), c.net("s"));
        let (a, b) = if sp.pmos { (s, d) } else { (d, s) };
        return vec![r(c.key("ch"), &a, &b, rds), diode(c.key("body"), &b, &a, 0.7, 0.1, 1.8, 0.02)];
    }
    if let Some((_, bipolar, _)) = load_spec(ty) {
        let _ = bipolar;
        return vec![r(&id, c.net("a"), c.net("b"), c.p("ohms").max(0.01))];
    }
    if is_digital_sensor(c.def) {
        let Some(v) = c.powered("vcc", "gnd", 3.0) else { return vec![] };
        let on = c.flag(&on_key(c.def));
        let active_low = ty == "ir_obstacle";
        let out_v = if ty == "pir" { 3.3 } else { v };
        let high = on != active_low;
        return vec![drive(c.key("out"), c.net("out"), if high { out_v } else { 0.0 }, 100.0)];
    }
    if is_ao_do_module(c.def) {
        let Some(v) = c.powered("vcc", "gnd", 3.0) else { return vec![] };
        let ctl = &c.def.controls[0];
        let frac = ((c.ctl(&ctl.key) - ctl.min) / (ctl.max - ctl.min).max(1e-9)).clamp(0.0, 1.0);
        let thr = if c.comp.params.contains_key("threshold") { c.p("threshold") } else { 50.0 };
        let hit = frac * 100.0 >= thr;
        return vec![drive(c.key("ao"), c.net("ao"), v * frac, 1000.0), drive(c.key("do"), c.net("do"), if !hit { v } else { 0.0 }, 100.0)];
    }
    match ty {
        "resistor" => vec![r(&id, c.net("a"), c.net("b"), c.p("ohms").max(0.001))],
        "battery" => vec![Elem::VSrc { key: id, n1: c.net("plus"), n2: c.net("minus"), volts: c.p("volts"), ohms: c.p("ohms").max(0.001) }],
        "capacitor" => vec![Elem::Cap { key: id, n1: c.net("a"), n2: c.net("b"), farads: c.p("uf") * 1e-6, v0: c.st("v"), dt: c.dt }],
        "inductor" => vec![Elem::Ind { key: id, n1: c.net("a"), n2: c.net("b"), henries: c.p("henries").max(1e-6), i0: c.st("i"), dt: c.dt }],
        "voltmeter" => vec![r(&id, c.net("plus"), c.net("minus"), 10e6)],
        "ammeter" => vec![r(&id, c.net("in"), c.net("out"), 0.01)],
        "led" => {
            if c.flag("burnt") {
                return vec![];
            }
            vec![led(&id, c.net("anode"), c.net("cathode"), led_color(c.ps("color")).0)]
        }
        "led_ir" => {
            if c.flag("burnt") {
                return vec![];
            }
            vec![diode(&id, c.net("anode"), c.net("cathode"), 1.2, 3.0, 1.8, 0.02)]
        }
        "diode" => vec![diode(&id, c.net("anode"), c.net("cathode"), 0.7, 0.5, 1.8, 0.02)],
        "schottky_1n5819" => vec![diode(&id, c.net("anode"), c.net("cathode"), 0.3, 0.05, 1.2, 0.02)],
        "zener_diode" => {
            let vz = c.p("vz").clamp(2.0, 24.0);
            let (a, k) = (c.net("anode"), c.net("cathode"));
            vec![diode(c.key("fwd"), &a, &k, 0.7, 0.5, 1.8, 0.02), diode(c.key("zen"), &k, &a, vz, 8.0, 1.8, 0.005)]
        }
        "rgb_led" => {
            let mut out = vec![];
            for (ch, vf) in [("r", 2.0), ("g", 3.0), ("b", 3.0)] {
                if c.flag(&format!("burnt_{ch}")) {
                    continue;
                }
                let (a, k) = if c.ps("common") == "anode" { (c.net("common"), c.net(ch)) } else { (c.net(ch), c.net("common")) };
                out.push(led(c.key(ch), a, k, vf));
            }
            out
        }
        "led_bar" => {
            let vf = led_color(c.ps("color")).0;
            (0..10).filter(|i| !c.flag(&format!("burnt_{i}"))).map(|i| led(c.key(&i.to_string()), c.net(&format!("a{}", i + 1)), c.net(&format!("k{}", i + 1)), vf)).collect()
        }
        "seven_seg" => {
            let anode = c.ps("common") == "anode";
            let mut out = vec![];
            for s in ["a", "b", "c", "d", "e", "f", "g", "dp"] {
                if c.flag(&format!("burnt_{s}")) {
                    continue;
                }
                let (a, k) = if anode { (c.net("com"), c.net(s)) } else { (c.net(s), c.net("com")) };
                out.push(led(c.key(s), a, k, 2.0));
            }
            out
        }
        "fsr_402" => vec![r(&id, c.net("a"), c.net("b"), fsr_ohms(c.ctl("force")))],
        "flex_sensor" => vec![r(&id, c.net("a"), c.net("b"), c.p("flat_ohms").max(1.0) * (1.0 + 1.8 * c.ctl("bend") / 100.0))],
        "analog_joystick" => {
            let rr = c.p("ohms").max(100.0);
            let (x, y) = ((c.ctl("x") / 100.0).clamp(0.001, 0.999), (c.ctl("y") / 100.0).clamp(0.001, 0.999));
            vec![
                r(c.key("v1"), c.net("vcc"), c.net("vert"), rr * (1.0 - y)),
                r(c.key("v2"), c.net("vert"), c.net("gnd"), rr * y),
                r(c.key("h1"), c.net("vcc"), c.net("horz"), rr * (1.0 - x)),
                r(c.key("h2"), c.net("horz"), c.net("gnd"), rr * x),
                sw(c.key("sel"), c.net("sel"), c.net("gnd"), c.flag("closed") || c.flag("pressed")),
            ]
        }
        "lm35_temperature" | "tmp36_temperature" => {
            let Some(_) = c.powered("vcc", "gnd", if ty == "lm35_temperature" { 4.0 } else { 2.7 }) else { return vec![] };
            let tc = c.ctl("temperature");
            let v = if ty == "lm35_temperature" { 0.01 * tc } else { 0.5 + 0.01 * tc };
            vec![drive(c.key("out"), c.net("out"), v.max(0.0), 100.0)]
        }
        "ic_74hc00" | "ic_74hc02" | "ic_74hc08" | "ic_74hc32" | "ic_74hc86" | "ic_74hc04" | "ic_74hc14" => {
            let Some(v) = c.powered("vcc", "gnd", 2.0) else { return vec![] };
            let inverter = matches!(ty, "ic_74hc04" | "ic_74hc14");
            (1..=if inverter { 6 } else { 4 })
                .map(|k| {
                    let a = c.v(&format!("a{k}")) > V_IH;
                    let out = if inverter {
                        !a
                    } else {
                        let b = c.v(&format!("b{k}")) > V_IH;
                        match ty {
                            "ic_74hc00" => !(a && b),
                            "ic_74hc02" => !(a || b),
                            "ic_74hc08" => a && b,
                            "ic_74hc32" => a || b,
                            _ => a ^ b,
                        }
                    };
                    drive(c.key(&format!("y{k}")), c.net(&format!("y{k}")), if out { v } else { 0.0 }, 50.0)
                })
                .collect()
        }
        "uln2003_array" => {
            // open-collector sinks: each output pulls to ground when its input is high
            if c.rail("gnd") != Some(0.0) {
                return vec![];
            }
            (1..=7).map(|k| sw(c.key(&format!("o{k}")), c.net(&format!("out{k}")), c.net("gnd"), c.v(&format!("in{k}")) > 2.5)).collect()
        }
        "ams1117_3v3" | "lm7805" => {
            let (vreg, drop): (f64, f64) = if ty == "lm7805" { (5.0, 2.0) } else { (3.3, 1.1) };
            if c.rail("gnd") != Some(0.0) {
                return vec![];
            }
            let vin = c.v("in");
            let out = vreg.min((vin - drop).max(0.0));
            if vin < 1.0 {
                return vec![];
            }
            vec![drive(c.key("out"), c.net("out"), out, 0.5)]
        }
        "buck_converter" => {
            let vin = c.v("in_plus") - c.v("in_minus");
            let vset = c.p("volts").clamp(0.5, 30.0);
            if vin < vset + 1.0 || c.v("in_minus").abs() > 0.05 {
                return vec![];
            }
            vec![drive(c.key("out"), c.net("out_plus"), vset, 0.15), sw(c.key("gndlink"), c.net("in_minus"), c.net("out_minus"), true)]
        }
        "acs712_current_sensor" => {
            if c.powered("vcc", "gnd", 4.5).is_none() {
                return vec![];
            }
            let sens = match c.ps("variant") {
                "20A" => 0.100,
                "30A" => 0.066,
                _ => 0.185,
            };
            let i = c.i(&c.key("ip"));
            let vout = (c.v("vcc") / 2.0 + sens * i).clamp(0.0, c.v("vcc"));
            vec![r(c.key("ip"), c.net("ip_p"), c.net("ip_n"), 0.002), drive(c.key("out"), c.net("out"), vout, 1000.0)]
        }
        "voltage_sensor_25v" => vec![r(c.key("r1"), c.net("vin_p"), c.net("s"), 30_000.0), r(c.key("r2"), c.net("s"), c.net("vin_n"), 7_500.0)],
        "uv_sensor_guva" | "water_level_sensor" | "mic_max9814" | "heart_beat_sensor" | "vibration_sensor_sw420" => {
            let (vcc, out) = match ty {
                "water_level_sensor" => ("vcc", "s"),
                "heart_beat_sensor" => ("vcc", "sig"),
                _ => ("vcc", "out"),
            };
            let Some(v) = c.powered(vcc, "gnd", 2.7) else { return vec![] };
            let level = match ty {
                "uv_sensor_guva" => 0.1 * c.ctl("uv_index"),
                "water_level_sensor" => v * 0.5 * c.ctl("depth") / 40.0,
                "mic_max9814" => 1.25 + 1.25 * c.ctl("sound") / 100.0,
                "heart_beat_sensor" => v * c.ctl("signal") / 100.0,
                _ => if c.ctl("intensity") > c.p("threshold") { v } else { 0.0 },
            };
            vec![drive(c.key("out"), c.net(out), level.min(v), 1000.0)]
        }
        "ks2e_relay" => {
            let on = c.v("coil_p") - c.v("coil_n") > 3.5;
            vec![
                r(c.key("coil"), c.net("coil_p"), c.net("coil_n"), 70.0),
                sw(c.key("no1"), c.net("com1"), c.net("no1"), on),
                sw(c.key("nc1"), c.net("com1"), c.net("nc1"), !on),
                sw(c.key("no2"), c.net("com2"), c.net("no2"), on),
                sw(c.key("nc2"), c.net("com2"), c.net("nc2"), !on),
            ]
        }
        "ne555_timer" => {
            let cmos = c.ps("variant") == "TLC555";
            let Some(v) = c.powered("vcc", "gnd", if cmos { 2.0 } else { 4.5 }) else { return vec![] };
            let q = c.flag("q");
            let high = if cmos { v } else { (v - 1.7).max(0.0) };
            vec![drive(c.key("out"), c.net("out"), if q { high } else { 0.1 }, if q { 50.0 } else { 10.0 }), sw(c.key("dis"), c.net("disch"), c.net("gnd"), !q)]
        }
        "ic_74hc138" => {
            let Some(v) = c.powered("vcc", "gnd", 2.0) else { return vec![] };
            let hi = |p: &str| c.v(p) > V_IH;
            let en = hi("g1") && !hi("g2a") && !hi("g2b");
            let sel = hi("a") as usize | (hi("b") as usize) << 1 | (hi("c") as usize) << 2;
            (0..8).map(|i| drive(c.key(&format!("y{i}")), c.net(&format!("y{i}")), if en && i == sel { 0.0 } else { v }, 50.0)).collect()
        }
        "ic_cd4017" => {
            let Some(v) = c.powered("vcc", "gnd", 3.0) else { return vec![] };
            let n = c.st("n") as usize % 10;
            let mut out: Vec<Elem> = (0..10).map(|i| drive(c.key(&format!("q{i}")), c.net(&format!("q{i}")), if i == n { v } else { 0.0 }, 100.0)).collect();
            out.push(drive(c.key("co"), c.net("co"), if n < 5 { v } else { 0.0 }, 100.0));
            out
        }
        "ic_74hc165" => {
            let Some(v) = c.powered("vcc", "gnd", 2.0) else { return vec![] };
            let b0 = c.flag("b0");
            vec![drive(c.key("qh"), c.net("qh"), if b0 { v } else { 0.0 }, 50.0), drive(c.key("qhn"), c.net("qh_n"), if b0 { 0.0 } else { v }, 50.0)]
        }
        "ic_74hc4051" => {
            if c.powered("vcc", "gnd", 2.0).is_none() || c.v("inh") > V_IH {
                return vec![];
            }
            let hi = |p: &str| c.v(p) > V_IH;
            let sel = hi("s0") as usize | (hi("s1") as usize) << 1 | (hi("s2") as usize) << 2;
            vec![r(c.key("sw"), c.net("com"), c.net(&format!("y{sel}")), 70.0)]
        }
        "l293d" | "l298n_module" | "tb6612_module" | "drv8833_module" => {
            let mut out = vec![];
            // (enabled, in_a, in_b, out_a, out_b, supply)
            let hi = |p: &str| c.v(p) > V_IH;
            let mut chans: Vec<(bool, bool, bool, &str, &str, f64)> = vec![];
            match ty {
                "l293d" => {
                    if c.powered("vcc1", "gnd", 4.5).is_some() {
                        let vs = c.v("vcc2");
                        chans.push((hi("en12"), hi("in1"), hi("in2"), "out1", "out2", vs));
                        chans.push((hi("en34"), hi("in3"), hi("in4"), "out3", "out4", vs));
                    }
                }
                "l298n_module" => {
                    if c.rail("gnd") == Some(0.0) {
                        let vs = c.v("vs");
                        chans.push((c.ps("ena_jumper") == "fitted" || hi("ena"), hi("in1"), hi("in2"), "out1", "out2", vs));
                        chans.push((c.ps("enb_jumper") == "fitted" || hi("enb"), hi("in3"), hi("in4"), "out3", "out4", vs));
                    }
                }
                "tb6612_module" => {
                    if c.powered("vcc", "gnd", 2.7).is_some() && hi("stby") {
                        let vs = c.v("vm");
                        chans.push((hi("pwma"), hi("ain1"), hi("ain2"), "ao1", "ao2", vs));
                        chans.push((hi("pwmb"), hi("bin1"), hi("bin2"), "bo1", "bo2", vs));
                    }
                }
                _ => {
                    if c.rail("gnd") == Some(0.0) && hi("nsleep") {
                        let vs = c.v("vm");
                        chans.push((true, hi("in1"), hi("in2"), "out1", "out2", vs));
                        chans.push((true, hi("in3"), hi("in4"), "out3", "out4", vs));
                    }
                }
            }
            for (en, ia, ib, oa, ob, vs) in chans {
                if !en || vs < 2.0 {
                    continue;
                }
                // L293D / L298N: each output follows its own input. TB6612 / DRV8833: H-bridge truth table (H,H = brake, L,L = coast).
                let independent = matches!(ty, "l293d" | "l298n_module");
                let (la, lb): (Option<bool>, Option<bool>) = if independent {
                    (Some(ia), Some(ib))
                } else {
                    match (ia, ib) {
                        (true, false) => (Some(true), Some(false)),
                        (false, true) => (Some(false), Some(true)),
                        (true, true) => (Some(false), Some(false)),
                        _ => (None, None),
                    }
                };
                for (lvl, port) in [(la, oa), (lb, ob)] {
                    if let Some(h) = lvl {
                        out.push(drive(c.key(port), c.net(port), if h { (vs - 1.4).max(0.0) } else { 0.2 }, 3.0));
                    }
                }
            }
            out
        }
        "mcp4725_dac" => {
            let Some(v) = c.powered("vcc", "gnd", 2.7) else { return vec![] };
            vec![drive(c.key("vout"), c.net("vout"), c.st("dac") / 4095.0 * v, 100.0)]
        }
        "pcf8574_expander" | "pcf8574a_expander" => {
            let Some(v) = c.powered("vcc", "gnd", 2.5) else { return vec![] };
            let low = c.st("low") as u8;
            (0..8)
                .map(|i| if low >> i & 1 == 1 { drive(c.key(&format!("p{i}")), c.net(&format!("p{i}")), 0.0, 50.0) } else { drive(c.key(&format!("p{i}")), c.net(&format!("p{i}")), v, 40_000.0) })
                .collect()
        }
        "button" | "pushbutton_6mm" => vec![sw(&id, c.net("a"), c.net("b"), c.flag("pressed"))],
        "toggle_switch" => vec![sw(&id, c.net("a"), c.net("b"), c.flag("closed"))],
        "tilt_switch" => vec![sw(&id, c.net("a"), c.net("b"), c.flag("tilted"))],
        "reed_switch" => vec![sw(&id, c.net("a"), c.net("b"), c.flag("magnet"))],
        "slide_switch" => {
            let right = c.flag("right");
            vec![sw(c.key("p1"), c.net("com"), c.net("p1"), !right), sw(c.key("p2"), c.net("com"), c.net("p2"), right)]
        }
        "potentiometer" | "slide_potentiometer" => {
            let pos = (c.ctl("position") / 100.0).clamp(0.001, 0.999);
            let rr = c.p("ohms");
            vec![r(c.key("1"), c.net("a"), c.net("w"), rr * pos), r(c.key("2"), c.net("w"), c.net("b"), rr * (1.0 - pos))]
        }
        "ldr" => vec![r(&id, c.net("a"), c.net("b"), ldr_ohms(c.ctl("light")))],
        "thermistor" => vec![r(&id, c.net("a"), c.net("b"), therm_ohms(c.ctl("temperature"), c.p("r25"), c.p("beta")))],
        "buzzer_active" => vec![r(&id, c.net("plus"), c.net("minus"), c.p("ohms").max(1.0))],
        "passive_buzzer" => vec![r(&id, c.net("plus"), c.net("minus"), c.p("ohms").max(1.0))],
        "speaker_8ohm" => vec![r(&id, c.net("plus"), c.net("minus"), 8.0)],
        "laser_module" => {
            let mid = format!("int:{id}:laser");
            vec![r(c.key("r"), c.net("s"), &mid, 100.0), diode(&id, &mid, c.net("gnd"), 2.0, 2.0, 1.8, 0.02)]
        }
        "sg90_servo" | "servo_mg996r" | "servo_continuous" => {
            if c.rail("vcc").is_some() && c.rail("gnd") == Some(0.0) || ty != "sg90_servo" {
                vec![r(c.key("load"), c.net("vcc"), c.net("gnd"), 500.0)]
            } else {
                vec![]
            }
        }
        "optocoupler_pc817" => {
            let l = c.key("led");
            let on = c.i(&l) > 0.0005;
            vec![diode(&l, c.net("anode"), c.net("cathode"), 1.2, 5.0, 1.8, 0.02), sw(c.key("ce"), c.net("collector"), c.net("emitter"), on)]
        }
        "relay_1ch" => {
            let on = relay_on(c);
            let mut els = vec![sw(c.key("no"), c.net("com"), c.net("no"), on), sw(c.key("nc"), c.net("com"), c.net("nc"), !on)];
            if c.rail("vcc").is_some() && c.rail("gnd") == Some(0.0) {
                els.push(r(c.key("coil"), c.net("vcc"), c.net("gnd"), if on { 70.0 } else { 5000.0 }));
            }
            els
        }
        "shift_register_74hc595" => {
            let Some(v) = c.powered("vcc", "gnd", 2.0) else { return vec![] };
            if c.v("oe") > V_IH {
                return vec![];
            }
            let latch = c.st("latch") as u32;
            (0..8).map(|i| drive(c.key(&format!("q{i}")), c.net(&format!("q{i}")), if latch >> i & 1 == 1 { v } else { 0.0 }, 25.0)).collect()
        }
        "stepper_28byj48" => {
            if c.powered("vcc", "gnd", 4.0).is_none() {
                return vec![];
            }
            let mut out = vec![];
            for i in 0..4 {
                let mid = format!("int:{id}:{i}");
                out.push(r(c.key(&format!("c{i}")), c.net("vcc"), &mid, 50.0));
                out.push(sw(c.key(&format!("s{i}")), &mid, c.net("gnd"), c.v(&format!("in{}", i + 1)) > V_IH));
            }
            out
        }
        "hcsr04" => {
            if c.powered("vcc", "gnd", 4.5).is_some() && c.flag("echo_high") {
                vec![drive(c.key("echo"), c.net("echo"), 5.0, 100.0)]
            } else {
                vec![]
            }
        }
        "keypad_4x4" => {
            let k = if c.state.contains_key("pressed") { c.st("pressed") as i32 } else { -1 };
            let mut v = vec![];
            for i in 0..4 {
                for j in 0..4 {
                    v.push(sw(c.key(&format!("{i}{j}")), c.net(&format!("r{}", i + 1)), c.net(&format!("c{}", j + 1)), k == (i * 4 + j) as i32));
                }
            }
            v
        }
        "rotary_encoder" => {
            if c.rail("vcc").is_none() || c.rail("gnd") != Some(0.0) {
                return vec![];
            }
            let mut els = vec![];
            for (pin, key) in [("clk", "a"), ("dt", "b"), ("sw", "pressed")] {
                els.push(r(c.key(&format!("pu{pin}")), c.net("vcc"), c.net(pin), 10_000.0));
                els.push(sw(c.key(pin), c.net(pin), c.net("gnd"), c.flag(key)));
            }
            els
        }
        _ => vec![],
    }
}

/// Force-sensitive resistor: about 10 MΩ unloaded, 3 kΩ at 1 N, 300 Ω at 10 N.
pub fn fsr_ohms(force_n: f64) -> f64 {
    if force_n < 0.05 {
        10_000_000.0
    } else {
        3000.0 * force_n.powf(-1.0)
    }
    .clamp(250.0, 10_000_000.0)
}

pub fn ldr_ohms(light: f64) -> f64 {
    200_000.0 * (1000.0f64 / 200_000.0).powf(light / 100.0)
}

pub fn therm_ohms(t_c: f64, r25: f64, beta: f64) -> f64 {
    let t = t_c + 273.15;
    r25 * (beta * (1.0 / t - 1.0 / 298.15)).exp()
}

fn relay_on(c: &Ctx) -> bool {
    let Some(v) = c.rail("vcc") else { return false };
    if c.rail("gnd") != Some(0.0) || v < 4.0 {
        return false;
    }
    (c.v("in") > V_IH) == (c.ps("trigger") != "low")
}

// ============================================================================================ live state
pub fn live(c: &mut Ctx, sol: &Solution) -> Live {
    let ty = c.comp.ty.clone();
    let ty = ty.as_str();
    let id = c.id.to_string();
    let mut l = Live::default();
    if let Some(sp) = bjt_spec(ty) {
        let ib = sol.current(&c.key("be")) * 1000.0;
        let ic = sol.current(&c.key("ce")) * 1000.0;
        let beta = c.p("beta").max(1.0);
        if ib > 0.2 && ic > beta * ib * 1.3 {
            l.events.push(ev("bjt_not_saturated", Severity::Warning,
                format!("{id}: the transistor wants {ic:.0} mA but its base only supplies {ib:.1} mA (×{beta:.0} = {:.0} mA).", ib * beta),
                "The load will not get full power and the transistor gets hot. Use a smaller base resistor so more base current flows.", "concepts/transistor-switch", true));
        }
        if ic > sp.ic_max_ma {
            l.events.push(ev("bjt_overcurrent", Severity::Warning,
                format!("{id} carries {ic:.0} mA but a {} is only rated for {:.0} mA.", sp.short, sp.ic_max_ma),
                "Over its rating a transistor overheats and fails. Pick a bigger transistor (TIP120, a MOSFET) for this load.", "concepts/transistor-switch", true));
        }
        l.label = format!("Ib {ib:.1} mA");
        return l.val("closed", ib > 0.2).val("ib_ma", ib).val("ic_ma", ic);
    }
    if let Some(sp) = mos_spec(ty) {
        let g = sol.v(&c.net("g"));
        let (s, d) = (sol.v(&c.net("s")), sol.v(&c.net("d")));
        let vgs = if sp.pmos { s - g } else { g - s };
        let rds = log_interp(sp.table, vgs.max(0.0));
        let vds = (d - s).abs();
        let idm = sol.current(&c.key("ch")).abs() * 1000.0;
        if sp.vth <= vgs && vgs < sp.vfull && vds > 0.5 && idm > 2.0 && rds > 3.0 * sp.rds_full {
            l.events.push(ev("mosfet_gate_drive_low", Severity::Warning,
                format!("{id}: only {vgs:.1} V on the gate, so the {} is just partly on (Rds ≈ {rds:.3} Ω) and {vds:.1} V is lost across it at {idm:.0} mA.", sp.short),
                "A MOSFET needs its full gate voltage for the datasheet Rds(on). Too little drive leaves it half-open: the load is weak and the MOSFET gets hot. Use a logic-level MOSFET or a gate driver.", "concepts/transistor-switch", true));
        }
        if idm > sp.id_max_ma {
            l.events.push(ev("mosfet_overcurrent", Severity::Warning, format!("{id} carries {idm:.0} mA but a {} is only rated for {:.0} mA.", sp.short, sp.id_max_ma), "Over its rating a MOSFET overheats and fails.", "concepts/transistor-switch", true));
        }
        l.label = format!("Vgs {vgs:.1} V");
        return l.val("closed", rds < 50.0).val("vgs", vgs).val("rds_ohms", rds).val("id_ma", idm);
    }
    if let Some((rated_default, bipolar, thing)) = load_spec(ty) {
        let v = sol.v(&c.net("a")) - sol.v(&c.net("b"));
        let rated = if c.comp.params.contains_key("rated_v") { c.p("rated_v") } else { rated_default };
        let drive = if bipolar || v > 0.0 { v.abs() } else { 0.0 };
        let frac = (drive / rated).min(1.3);
        let active = drive > 0.3 * rated;
        let dir = if v >= 0.0 { 1.0 } else { -1.0 };
        let was = c.flag("was_on");
        if was && v.abs() < 0.1 * rated {
            let near = |p: &str| -> Vec<String> { c.members(p).into_iter().filter(|m| FLYBACK.contains(&m.0.as_str())).map(|m| m.1).collect() };
            let (da, db) = (near("a"), near("b"));
            if !da.iter().any(|x| db.contains(x)) {
                l.events.push(ev("back_emf", Severity::Error,
                    format!("{id} was switched off with no flyback diode: the {thing}'s coil makes a voltage spike that can destroy the transistor."),
                    "A coil resists a change of current. When you cut it the coil pushes back with a spike (back-EMF). A diode across the load, striped end to the + side, gives that spike a safe path.", "concepts/transistor-switch", false));
            }
        }
        let now_on = v.abs() > 0.3 * rated;
        if now_on || v.abs() < 0.1 * rated {
            c.state.insert("was_on".into(), now_on as u8 as f64);
        }
        if v.abs() > 1.3 * rated {
            l.events.push(ev("load_overvoltage", Severity::Warning, format!("{id} gets {:.1} V but is made for {rated} V.", v.abs()), "Too much voltage overheats the windings and wears it out quickly.", "concepts/transistor-switch", true));
        }
        let rps = if active { 4.0 * frac * dir } else { 0.0 };
        l.current_ma = sol.current(&id) * 1000.0;
        l.label = if active { format!("{:.0}% power", frac * 100.0) } else if drive > 0.1 * rated { "too weak".into() } else { String::new() };
        let f = if active { frac } else { 0.0 };
        let (cx, cy) = (40.0, 20.0);
        l.shapes.push(Shape::Circle { x: cx, y: cy, r: 15.0, color: rgb("#8a94a8"), alpha: 0.25 });
        let color = match ty {
            "dc_fan" => "#7fd1ff",
            "water_pump" => "#5ea1ff",
            _ => "#ffb84d",
        };
        if ty == "solenoid" {
            let stroke = ((f - 0.4) / 0.4).clamp(0.0, 1.0) as f32;
            l.shapes.clear();
            l.shapes.push(Shape::Rect { x: 14.0, y: 8.0, w: 36.0, h: 24.0, color: rgb("#c98a3a"), alpha: 0.45 + 0.4 * f.min(1.0) as f32 });
            l.shapes.push(Shape::Rect { x: 50.0, y: 17.0, w: 6.0 + 22.0 * stroke, h: 6.0, color: rgb("#d7dde8"), alpha: 0.9 });
            l = l.val("extended", stroke > 0.6);
        } else if active {
            l.shapes.push(Shape::Spin { cx, cy, r: 13.0, rps: rps as f32, color: rgb(color), width: 3.0 });
            if ty == "dc_fan" {
                l.shapes.push(Shape::Spin { cx, cy, r: 8.0, rps: rps as f32, color: rgb(color), width: 3.0 });
            }
        }
        return l.val("spinning", active).val("rps", rps);
    }
    if is_digital_sensor(c.def) {
        let key: &'static str = match c.def.toggle_key.as_str() {
            "motion" => "motion",
            "obstacle" => "obstacle",
            "sound" => "sound",
            "touch" => "touch",
            "active" => "active",
            _ => "closed",
        };
        let on = c.flag(&on_key(c.def));
        let powered = c.powered("vcc", "gnd", 3.0).is_some();
        l.label = if !powered { "no power".into() } else { sensor_label(ty, on).into() };
        return l.val(key, on).val("closed", on).val("powered", powered);
    }
    if is_ao_do_module(c.def) {
        let ctl = c.def.controls[0].clone();
        let powered = c.powered("vcc", "gnd", 3.0).is_some();
        l.label = if powered { format!("{:.0} {}", c.ctl(&ctl.key), ctl.unit) } else { "no power".into() };
        return l.val("powered", powered).val("ao", sol.v(&c.net("ao")));
    }
    match ty {
        "resistor" => {
            let i = sol.current(&id);
            l.current_ma = i * 1000.0;
            l = l.val("v_drop", sol.v(&c.net("a")) - sol.v(&c.net("b"))).val("ohms", c.p("ohms"));
        }
        "battery" => {
            let out_ma = sol.current(&id) * 1000.0;
            let v = sol.v(&c.net("plus")) - sol.v(&c.net("minus"));
            if out_ma > c.p("max_ma") && !c.static_ {
                l.events.push(ev("battery_overload", Severity::Error,
                    format!("{id} is supplying {out_ma:.0} mA, far more than it can safely give ({} mA): this is a short circuit.", c.p("max_ma")),
                    "Current is limited only by resistance. With almost no resistance in the loop the current is huge: wires and batteries get hot and can burst. Always put a resistor or a load in the loop.", "concepts/short-circuit", true));
            }
            l.current_ma = -out_ma;
            l.label = format!("{v:.2} V") + &if out_ma > 0.05 { format!(" · {out_ma:.1} mA") } else { String::new() };
            l = l.val("volts", v).val("out_ma", out_ma);
        }
        "capacitor" => {
            let v = sol.v(&c.net("a")) - sol.v(&c.net("b"));
            let mx = c.p("max_v");
            if v.abs() > mx * 1.01 && !c.static_ {
                l.events.push(ev("capacitor_overvoltage", Severity::Error,
                    format!("{id} has {v:.1} V across it but is only rated for {mx} V."),
                    "A capacitor's voltage rating is a hard limit. Above it the insulation inside breaks down and an electrolytic can bulge, leak or burst. Choose a capacitor rated above your supply.", "components/capacitor", true));
            }
            l.current_ma = sol.current(&id) * 1000.0;
            l.label = format!("{v:.2} V");
            l = l.val("volts", v);
        }
        "inductor" => {
            let ma = sol.current(&id) * 1000.0;
            l.current_ma = ma;
            l.label = format!("{ma:.1} mA");
            l = l.val("ma", ma);
        }
        "voltmeter" => {
            let v = sol.v(&c.net("plus")) - sol.v(&c.net("minus"));
            l.label = format!("{:.2} V", if v.abs() < 0.005 { 0.0 } else { v });
            l = l.val("volts", v);
        }
        "ammeter" => {
            let ma = sol.current(&id) * 1000.0;
            l.current_ma = ma;
            l.label = format!("{:.2} mA", if ma.abs() < 0.005 { 0.0 } else { ma });
            l = l.val("ma", ma);
        }
        "led" | "led_ir" => {
            let i = sol.current(&id) * 1000.0;
            let mx = if c.comp.params.contains_key("max_ma") { c.p("max_ma") } else { 20.0 };
            let ipk = sol.peak(&id) * 1000.0;
            if ipk > mx * 1.5 && !c.flag("burnt") && !c.static_ {
                c.state.insert("burnt".into(), 1.0);
                c.state.insert("burnt_at_ma".into(), ipk);
            }
            let burnt = c.flag("burnt");
            let b = if burnt { 0.0 } else { bright(i, mx) };
            l.current_ma = i;
            l.brightness = b;
            l.burnt = burnt;
            if ty == "led_ir" {
                l.color = Some(rgb("#b0305a"));
                l.lit = false;
                l = l.val("ir_on", b > 0.02);
                l.label = if b > 0.02 { "IR on (invisible)".into() } else { String::new() };
            } else {
                l.color = Some(led_color(c.ps("color")).1);
                l.lit = b > 0.02;
                l = l.val("lit", b > 0.02);
            }
        }
        "diode" | "schottky_1n5819" => {
            let ma = sol.current(&id) * 1000.0;
            l.current_ma = ma;
            l = l.val("ma", ma);
        }
        "zener_diode" => {
            let i_rev = sol.current(&c.key("zen")) * 1000.0;
            l.current_ma = sol.current(&c.key("fwd")) * 1000.0 - i_rev;
            let p = (sol.v(&c.net("cathode")) - sol.v(&c.net("anode"))) * i_rev / 1000.0;
            if p > c.p("watts") {
                l.events.push(ev("zener_overpower", Severity::Error,
                    format!("{id} dissipates {p:.2} W in reverse breakdown but is rated {} W.", c.p("watts")),
                    "A Zener has no current limit of its own. Put a series resistor so that (supply − Vz) / R stays below rating / Vz.", "concepts/current-limiting", true));
            }
            if i_rev > 0.5 {
                l.label = format!("{} V holding", c.p("vz"));
            }
            l = l.val("regulating", i_rev > 0.5);
        }
        "rgb_led" => {
            let mut lv = [0.0f64; 3];
            for (k, ch) in ["r", "g", "b"].iter().enumerate() {
                let key = c.key(ch);
                let i = sol.current(&key) * 1000.0;
                if sol.peak(&key) * 1000.0 > 30.0 && !c.static_ {
                    c.state.insert(format!("burnt_{ch}"), 1.0);
                }
                lv[k] = if c.flag(&format!("burnt_{ch}")) { 0.0 } else { bright(i.max(0.0), 20.0) };
            }
            let m = lv.iter().cloned().fold(0.0, f64::max);
            let col = [(lv[0] * 255.0) as u8, (lv[1] * 255.0) as u8, (lv[2] * 255.0) as u8];
            if m > 0.05 {
                l.shapes.push(Shape::Circle { x: 52.0, y: 40.0, r: 34.0, color: col, alpha: 0.25 * m as f32 });
            }
            l.shapes.push(Shape::Circle { x: 52.0, y: 40.0, r: 17.0, color: col, alpha: 0.15 + 0.85 * m as f32 });
            l.burnt = ["r", "g", "b"].iter().any(|ch| c.flag(&format!("burnt_{ch}")));
            l.lit = m > 0.05;
            l.color = Some(col);
            if l.burnt {
                l.label = "burnt!".into();
            } else if m > 0.05 {
                l.label = format!("R{:.0}% G{:.0}% B{:.0}%", lv[0] * 100.0, lv[1] * 100.0, lv[2] * 100.0);
            }
        }
        "net_label" => {
            l.label = c.ps("name").to_string();
        }
        "ws2812_strip" | "led_ring" | "neopixel_matrix" => {
            let powered = c.powered("vcc", "gnd", 3.5).is_some();
            let n = if ty == "neopixel_matrix" { (c.p("rows") * c.p("cols")) as usize } else { c.p("count") as usize }.clamp(1, 256);
            let mut lit = 0;
            for i in 0..n {
                let px = c.st(&format!("px{i}")) as u32;
                let rgbv = [(px >> 16) as u8, (px >> 8) as u8, px as u8];
                let on = powered && px != 0;
                let (x, y, rad) = match ty {
                    "ws2812_strip" => (30.0 + (i as f32 + 0.5) * (180.0 / n as f32), 38.0, (80.0 / n as f32).clamp(3.0, 12.0)),
                    "led_ring" => {
                        let a = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
                        (105.0 + 50.0 * a.cos(), 70.0 + 50.0 * a.sin(), 7.0)
                    }
                    _ => {
                        let cols = (c.p("cols") as usize).max(1);
                        (34.0 + (i % cols) as f32 * (150.0 / cols as f32) + 9.0, 14.0 + (i / cols) as f32 * (140.0 / (n / cols).max(1) as f32) + 9.0, 7.0)
                    }
                };
                l.shapes.push(Shape::Circle { x, y, r: rad + 2.0, color: [40, 46, 58], alpha: 1.0 });
                if on {
                    lit += 1;
                    l.shapes.push(Shape::Circle { x, y, r: rad + 4.0, color: rgbv, alpha: 0.25 });
                    l.shapes.push(Shape::Circle { x, y, r: rad, color: rgbv, alpha: 1.0 });
                }
            }
            l.lit = lit > 0;
            l.label = if !powered { "no power".into() } else if lit > 0 { format!("{lit} of {n} lit") } else { String::new() };
            l = l.val("lit_count", lit as f64);
        }
        "led_bar" => {
            let col = led_color(c.ps("color")).1;
            let mut lit = 0;
            for i in 0..10 {
                let key = c.key(&i.to_string());
                let cur = sol.current(&key) * 1000.0;
                if sol.peak(&key) * 1000.0 > 30.0 && !c.static_ {
                    c.state.insert(format!("burnt_{i}"), 1.0);
                }
                let burnt = c.flag(&format!("burnt_{i}"));
                let b = if burnt { 0.0 } else { bright(cur, 20.0) };
                l.shapes.push(Shape::Rect { x: 14.0, y: 10.0 + 20.0 * i as f32 - 6.0, w: 32.0, h: 12.0, color: if burnt { rgb("#ff3b3b") } else { col }, alpha: if burnt { 0.9 } else { b as f32 } });
                if b > 0.05 {
                    lit += 1;
                }
            }
            l.lit = lit > 0;
            l.label = if lit > 0 { format!("{lit} lit") } else { String::new() };
            l = l.val("lit_count", lit as f64);
        }
        "seven_seg" => {
            let rects: [(&str, f32, f32, f32, f32); 7] = [("a", 30.0, 14.0, 28.0, 6.0), ("b", 58.0, 22.0, 6.0, 56.0), ("c", 58.0, 85.0, 6.0, 56.0), ("d", 30.0, 140.0, 28.0, 6.0), ("e", 24.0, 85.0, 6.0, 56.0), ("f", 24.0, 22.0, 6.0, 56.0), ("g", 30.0, 77.0, 28.0, 6.0)];
            let mut on = String::new();
            for s in ["a", "b", "c", "d", "e", "f", "g", "dp"] {
                let key = c.key(s);
                if sol.peak(&key) * 1000.0 > 30.0 && !c.static_ {
                    c.state.insert(format!("burnt_{s}"), 1.0);
                }
                let b = if c.flag(&format!("burnt_{s}")) { 0.0 } else { bright(sol.current(&key) * 1000.0, 20.0) };
                if s == "dp" {
                    l.shapes.push(Shape::Circle { x: 68.0, y: 142.0, r: 4.0, color: rgb("#ff3b3b"), alpha: b as f32 });
                } else {
                    let r = rects.iter().find(|r| r.0 == s).unwrap();
                    l.shapes.push(Shape::Rect { x: r.1, y: r.2, w: r.3, h: r.4, color: rgb("#ff3b3b"), alpha: b as f32 });
                    if b > 0.1 {
                        on.push_str(s);
                    }
                }
            }
            let digit = match on.as_str() {
                "abcdef" => "0", "bc" => "1", "abdeg" => "2", "abcdg" => "3", "bcfg" => "4", "acdfg" => "5", "acdefg" => "6", "abc" => "7", "abcdefg" => "8", "abcdfg" => "9",
                _ => "",
            };
            l.lit = !on.is_empty();
            l.label = digit.to_string();
            l = l.val("digit", digit);
        }
        "button" | "pushbutton_6mm" => {
            l = l.val("pressed", c.flag("pressed")).val("closed", c.flag("pressed"));
        }
        "toggle_switch" => {
            let on = c.flag("closed");
            l.label = if on { "on" } else { "off" }.into();
            l = l.val("closed", on);
        }
        "tilt_switch" => {
            let on = c.flag("tilted");
            l.label = if on { "tilted" } else { "upright" }.into();
            l = l.val("tilted", on).val("closed", on);
        }
        "reed_switch" => {
            let on = c.flag("magnet");
            l.label = if on { "magnet near" } else { "no magnet" }.into();
            l = l.val("magnet", on).val("closed", on);
        }
        "slide_switch" => {
            let right = c.flag("right");
            l.label = if right { "→ P2" } else { "← P1" }.into();
            l = l.val("closed", right);
        }
        "potentiometer" | "slide_potentiometer" => {
            l.label = format!("{:.0}%", c.ctl("position"));
            l = l.val("position", c.ctl("position"));
        }
        "ne555_timer" => {
            let cmos = c.ps("variant") == "TLC555";
            let Some(v) = c.powered("vcc", "gnd", if cmos { 2.0 } else { 4.5 }) else {
                l.label = "no power".into();
                return l.val("powered", false);
            };
            let (trig, thr, rst) = (sol.v(&c.net("trig")), sol.v(&c.net("thresh")), sol.v(&c.net("reset")));
            let was = c.flag("q");
            let mut q = was;
            if rst < 0.7 && c.net("reset") != c.net("vcc") && sol.v(&c.net("reset")).abs() < 0.7 {
                q = false;
            } else if trig < v / 3.0 {
                q = true;
            } else if thr > 2.0 * v / 3.0 {
                q = false;
            }
            if q != was {
                c.state.insert("_dirty".into(), 1.0);
            }
            c.state.insert("q".into(), q as u8 as f64);
            l.lit = q;
            l.label = if q { "OUT high".into() } else { "OUT low".into() };
            l = l.val("out_high", q);
        }
        "ic_cd4017" => {
            if c.powered("vcc", "gnd", 3.0).is_none() {
                l.label = "no power".into();
                return l.val("powered", false);
            }
            let hi = |p: &str| sol.v(&c.net(p)) > V_IH;
            let (clk, rst, cken) = (hi("clk"), hi("reset"), hi("cken"));
            let mut n = c.st("n") as i32;
            let was = n;
            if rst {
                n = 0;
            } else if clk && !c.flag("p_clk") && !cken {
                n = (n + 1) % 10;
            }
            c.state.insert("p_clk".into(), clk as u8 as f64);
            if n != was {
                c.state.insert("_dirty".into(), 1.0);
            }
            c.state.insert("n".into(), n as f64);
            l.label = format!("count {n}");
            l = l.val("count", n as f64);
        }
        "ic_74hc165" => {
            if c.powered("vcc", "gnd", 2.0).is_none() {
                l.label = "no power".into();
                return l.val("powered", false);
            }
            let hi = |p: &str| sol.v(&c.net(p)) > V_IH;
            let mut bits: Vec<bool> = (0..8).map(|i| c.flag(&format!("b{i}"))).collect();
            let before = bits.clone();
            let clk = hi("clk") && !hi("clk_inh");
            if !hi("ld") {
                // parallel load: H comes out first
                for (i, p) in ["h", "g", "f", "e", "d", "c", "b", "a"].iter().enumerate() {
                    bits[i] = hi(p);
                }
            } else if clk && !c.flag("p_clk") {
                for i in 0..7 {
                    bits[i] = bits[i + 1];
                }
                bits[7] = hi("ser");
            }
            c.state.insert("p_clk".into(), clk as u8 as f64);
            for (i, b) in bits.iter().enumerate() {
                c.state.insert(format!("b{i}"), *b as u8 as f64);
            }
            if bits != before {
                c.state.insert("_dirty".into(), 1.0);
            }
        }
        "ams1117_3v3" | "lm7805" | "buck_converter" => {
            let out = if ty == "buck_converter" { "out_plus" } else { "out" };
            l.label = format!("{:.2} V out", sol.v(&c.net(out)));
            l = l.val("volts", sol.v(&c.net(out)));
        }
        "ks2e_relay" => {
            let on = sol.v(&c.net("coil_p")) - sol.v(&c.net("coil_n")) > 3.5;
            l.label = if on { "energized".into() } else { String::new() };
            l = l.val("energized", on);
        }
        "fsr_402" => {
            let rr = fsr_ohms(c.ctl("force"));
            l.label = format!("{:.1} N", c.ctl("force"));
            l = l.val("ohms", rr);
        }
        "lm35_temperature" | "tmp36_temperature" => {
            l.label = format!("{:.1} °C", c.ctl("temperature"));
            l = l.val("volts", sol.v(&c.net("out")));
        }
        "ldr" => {
            let rr = ldr_ohms(c.ctl("light"));
            l.label = format!("{:.0}% light · {:.1} kΩ", c.ctl("light"), rr / 1000.0);
            l = l.val("ohms", rr);
        }
        "thermistor" => {
            let rr = therm_ohms(c.ctl("temperature"), c.p("r25"), c.p("beta"));
            l.label = format!("{:.1} °C", c.ctl("temperature"));
            l = l.val("ohms", rr);
        }
        "buzzer_active" => {
            let v = sol.v(&c.net("plus")) - sol.v(&c.net("minus"));
            l.current_ma = sol.current(&id) * 1000.0;
            l.label = if v > 2.0 { "beep".into() } else { String::new() };
            l = l.val("sounding", v > 2.0).val("voltage", v);
        }
        "passive_buzzer" => {
            let mut freq = 0.0;
            for p in c.pins("plus") {
                if p.out && matches!(p.duty, Some(d) if d > 0.0 && d < 1.0) && p.freq > 0.0 {
                    freq = p.freq;
                }
            }
            let sounding = freq > 20.0 && sol.current(&id) * 1000.0 > 2.0;
            l.label = if sounding { format!("{freq:.0} Hz") } else { String::new() };
            l.current_ma = sol.current(&id) * 1000.0;
            l = l.val("sounding", sounding).val("freq", if sounding { freq } else { 0.0 });
        }
        "speaker_8ohm" => {
            let ipk = sol.peak(&id).abs() * 1000.0;
            let mut pw = c.pins("plus");
            pw.extend(c.pins("minus"));
            let freq = pw.iter().filter(|p| p.out && matches!(p.duty, Some(d) if d > 0.0 && d < 1.0)).map(|p| p.freq).fold(0.0, f64::max);
            let sounding = freq > 0.0 && ipk > 1.0;
            if ipk > 20.0 && pw.iter().any(|p| p.out) {
                l.events.push(ev("speaker_direct_gpio", Severity::Warning,
                    format!("{id}: {ipk:.0} mA flows through the speaker from a GPIO pin (recommended maximum 16 mA)."),
                    "8 Ω is almost a short circuit for a 3.3 V pin. Use an audio amplifier module, or a transistor, and a series resistor for a quieter sound.", "concepts/current-limiting", true));
            }
            l.label = if sounding { format!("{freq:.0} Hz") } else { String::new() };
            l = l.val("sounding", sounding).val("freq", freq);
        }
        "laser_module" => {
            let i = sol.current(&id) * 1000.0;
            let on = i > 3.0;
            let b = (i / 25.0).min(1.0) as f32;
            if on {
                let red = rgb("#ff2a2a");
                l.shapes.push(Shape::Line { x1: 70.0, y1: 30.0, x2: 118.0, y2: 30.0, width: 5.0, color: red, alpha: 0.25 * b });
                l.shapes.push(Shape::Line { x1: 70.0, y1: 30.0, x2: 118.0, y2: 30.0, width: 2.0, color: red, alpha: 0.4 + 0.6 * b });
            }
            l.lit = on;
            l.current_ma = i;
            l.label = if on { "beam on".into() } else { String::new() };
            l = l.val("closed", on);
        }
        "sg90_servo" | "servo_mg996r" | "servo_continuous" => {
            let (lo, hi) = if ty == "sg90_servo" { (4.0, 6.5) } else { (4.6, 7.5) };
            let supply = match (c.rail("vcc"), c.rail("gnd")) {
                (Some(v), Some(g)) if g == 0.0 => v,
                _ => sol.v(&c.net("vcc")) - sol.v(&c.net("gnd")),
            };
            let ok = supply >= lo && supply <= hi;
            let mut pulse = None;
            if ok {
                for p in c.pins("signal") {
                    if p.out && p.freq >= 40.0 && p.freq <= 60.0 {
                        if let Some(d) = p.duty {
                            pulse = Some(d / p.freq * 1000.0);
                        }
                    }
                }
            }
            if ty != "sg90_servo" && c.rail("vcc") == Some(5.0) {
                l.events.push(ev("servo_pi_5v_stall", Severity::Warning,
                    format!("{id} is powered from the Pi's 5 V pin, but a big servo can draw hundreds of mA moving and amps when it stalls."),
                    "The Pi's 5 V supply (and its USB power) browns out under that load and the Pi reboots. Power the servo from its own 5-6 V supply and join its GND to a Pi GND.", "concepts/current-limiting", true));
            }
            if ty == "servo_continuous" {
                let mut speed = 0.0;
                if let Some(p) = pulse {
                    if (0.4..=2.7).contains(&p) && (p - 1.5).abs() > 0.03 {
                        speed = ((p - 1.5) / 0.5).clamp(-1.0, 1.0);
                    }
                }
                l.shapes.push(Shape::Circle { x: 68.0, y: 38.0, r: 16.0, color: rgb("#8a94a8"), alpha: 0.25 });
                l.shapes.push(Shape::Spin { cx: 68.0, cy: 38.0, r: 14.0, rps: (1.5 * speed) as f32, color: rgb("#ffb84d"), width: 4.0 });
                l.label = if !ok { "needs 4.8-6 V".into() } else if speed == 0.0 { "stopped".into() } else { format!("{} {:.0}%", if speed > 0.0 { "clockwise" } else { "counter-clockwise" }, speed.abs() * 100.0) };
                return l.val("speed", speed).val("spinning", speed != 0.0);
            }
            let mut angle = if c.state.contains_key("angle") { c.st("angle") } else { 90.0 };
            if let Some(p) = pulse {
                if (0.4..=2.7).contains(&p) {
                    angle = ((p - 0.5) / 2.0 * 180.0).clamp(0.0, 180.0);
                }
            }
            c.state.insert("angle".into(), angle);
            let (dx, dy) = (-(angle.to_radians().cos()) as f32, -(angle.to_radians().sin()) as f32);
            l.shapes.push(Shape::Circle { x: 68.0, y: 38.0, r: 6.0, color: rgb("#8a94a8"), alpha: 0.5 });
            l.shapes.push(Shape::Line { x1: 68.0, y1: 38.0, x2: 68.0 + 24.0 * dx, y2: 38.0 + 24.0 * dy, width: 4.0, color: rgb("#ffb84d"), alpha: 1.0 });
            l.label = if ok { format!("{angle:.0}°") } else { "no power".into() };
            l = l.val("angle", (angle * 10.0).round() / 10.0).val("powered", ok);
            if let Some(p) = pulse {
                l = l.val("pulse_ms", p);
            }
        }
        "optocoupler_pc817" => {
            let i_f = sol.current(&c.key("led")) * 1000.0;
            let ic = sol.current(&c.key("ce")) * 1000.0;
            if i_f > 0.05 && i_f < 1.0 {
                l.events.push(ev("opto_led_dim", Severity::Warning, format!("{id}: only {i_f:.2} mA flows through the LED side; the output transistor will not switch on reliably."), "A PC817 needs about 5 mA (at least 1 mA) through its LED. Use a smaller series resistor (e.g. 330 Ω from 3.3 V gives ≈6 mA).", "concepts/current-limiting", true));
            }
            if i_f > 50.0 {
                l.events.push(ev("opto_led_overcurrent", Severity::Error, format!("{id}: {i_f:.0} mA through the LED side, over the 50 mA limit."), "The input LED has no resistor of its own. Add a series resistor to limit the current to 5-20 mA.", "concepts/current-limiting", true));
            }
            l.label = format!("IF {i_f:.1} mA");
            l = l.val("closed", i_f > 0.5).val("if_ma", i_f).val("ic_ma", ic);
        }
        "relay_1ch" => {
            let on = relay_on(c);
            let powered = c.powered("vcc", "gnd", 4.0).is_some();
            l.label = if on { "ON (click!)".into() } else if powered { "off".into() } else { "no power".into() };
            l = l.val("closed", on).val("powered", powered);
        }
        "shift_register_74hc595" => {
            if c.powered("vcc", "gnd", 2.0).is_none() {
                l.label = "no power".into();
                return l.val("powered", false);
            }
            let th = V_IH;
            let (ser, clk, lat, mr) = (sol.v(&c.net("ser")) > th, sol.v(&c.net("srclk")) > th, sol.v(&c.net("rclk")) > th, sol.v(&c.net("mr")) > th);
            let mut sr = c.st("sr") as u32;
            let mut latch = c.st("latch") as u32;
            let mut changed = false;
            if !mr {
                if sr != 0 {
                    sr = 0;
                    changed = true;
                }
            } else if clk && !c.flag("p_clk") {
                sr = ((sr << 1) | ser as u32) & 0xFF;
            }
            if lat && !c.flag("p_lat") {
                if latch != sr {
                    changed = true;
                }
                latch = sr;
            }
            c.state.insert("sr".into(), sr as f64);
            c.state.insert("latch".into(), latch as f64);
            c.state.insert("p_clk".into(), clk as u8 as f64);
            c.state.insert("p_lat".into(), lat as u8 as f64);
            if changed {
                c.state.insert("_dirty".into(), 1.0);
            }
            // value: bit i of `latch` is output Qi (the program shifts MSB first, so Q0 is the last bit in)
            let value = (0..8).fold(0u32, |a, i| a | ((latch >> i & 1) << i));
            l.label = (0..8).map(|i| if latch >> i & 1 == 1 { '1' } else { '0' }).collect();
            l = l.val("value", value as f64).val("powered", true);
        }
        "stepper_28byj48" => {
            const SEQ: [[u8; 4]; 8] = [[1, 0, 0, 0], [1, 1, 0, 0], [0, 1, 0, 0], [0, 1, 1, 0], [0, 0, 1, 0], [0, 0, 1, 1], [0, 0, 0, 1], [1, 0, 0, 1]];
            let pat: [u8; 4] = [0, 1, 2, 3].map(|i| (sol.current(&c.key(&format!("c{i}"))) > 0.02) as u8);
            let mut pos = c.st("pos");
            if let Some(idx) = SEQ.iter().position(|p| *p == pat) {
                if c.state.contains_key("idx") {
                    let old = c.st("idx") as i32;
                    let d = (idx as i32 - old + 12).rem_euclid(8) - 4;
                    pos += d as f64;
                }
                c.state.insert("idx".into(), idx as f64);
            }
            c.state.insert("pos".into(), pos);
            let angle = pos / 4096.0 * 360.0;
            let a = (angle - 90.0).to_radians() as f32;
            let ok = c.powered("vcc", "gnd", 4.0).is_some();
            l.shapes.push(Shape::Circle { x: 68.0, y: 60.0, r: 26.0, color: rgb("#8a94a8"), alpha: 0.2 });
            l.shapes.push(Shape::Line { x1: 68.0, y1: 60.0, x2: 68.0 + 24.0 * a.cos(), y2: 60.0 + 24.0 * a.sin(), width: 4.0, color: rgb("#ffb84d"), alpha: 1.0 });
            l.label = if ok { format!("{:.0}°  ({} steps)", angle.rem_euclid(360.0), pos as i64) } else { "no 5 V power".into() };
            l = l.val("position", pos).val("angle", angle.rem_euclid(360.0)).val("powered", ok);
        }
        "hcsr04" => {
            let p = c.powered("vcc", "gnd", 4.5).is_some();
            l.label = if p { format!("{:.0} cm", c.ctl("distance")) } else { "needs 5 V".into() };
            l = l.val("powered", p).val("distance", c.ctl("distance"));
        }
        "keypad_4x4" => {
            let keys = "123A456B789C*0#D".chars().collect::<Vec<_>>();
            let k = if c.state.contains_key("pressed") { c.st("pressed") as i32 } else { -1 };
            let key = if k >= 0 { keys.get(k as usize).copied() } else { None };
            if let Some(ch) = key {
                l.label = format!("key {ch}");
            }
            l = l.val("closed", key.is_some()).val("key", key.map(|c| c.to_string()).unwrap_or_default());
        }
        "rotary_encoder" => {
            let t = c.st("turns");
            let ok = c.rail("vcc").is_some() && c.rail("gnd") == Some(0.0);
            l.label = if ok { format!("{:+} clicks", t as i64) } else { "needs + and GND".into() };
            let a = (t * 0.6 - 1.57) as f32;
            l.shapes.push(Shape::Circle { x: 66.0, y: 54.0, r: 26.0, color: rgb("#8a94a8"), alpha: 0.25 });
            l.shapes.push(Shape::Line { x1: 66.0, y1: 54.0, x2: 66.0 + 22.0 * a.cos(), y2: 54.0 + 22.0 * a.sin(), width: 3.0, color: rgb("#ffb84d"), alpha: 1.0 });
            l = l.val("turns", t).val("pressed", c.flag("pressed"));
        }
        "pcf8591" | "ads7830" => {
            let addr = if c.p("address") != 0.0 { c.p("address") as u32 } else { c.def.i2c_addr.unwrap_or(0) };
            let powered = c.powered("vcc", "gnd", 2.5).is_some();
            if c.state.contains_key("last") {
                l.label = format!("0x{addr:02x} · {}{}={}", if ty == "pcf8591" { "AIN" } else { "CH" }, c.st("ch") as u32, c.st("last") as u32);
            } else {
                l.label = format!("0x{addr:02x}");
            }
            l = l.val("last", c.st("last")).val("powered", powered);
        }
        "ds3231" => {
            let hms = c.st("hms") as u32;
            if c.state.contains_key("hms") {
                l.label = format!("{:02}:{:02}:{:02}", hms / 10000, hms / 100 % 100, hms % 100);
            } else {
                l.label = "0x68".into();
            }
        }
        "mpu6050" => {
            let asleep = (if c.state.contains_key("pwr") { c.st("pwr") as u8 } else { 0x40 }) & 0x40 != 0;
            l.label = format!("0x68 · {}", if asleep { "asleep" } else { "awake" });
            l = l.val("awake", !asleep);
        }
        "lcd1602_parallel" | "lcd2004_parallel" => {
            l.label = if c.powered("vdd", "vss", 2.5).is_some() { String::new() } else { "no power".into() };
        }
        "adxl345_accelerometer" => {
            l.label = format!("0x{:02x}", if c.p("address") != 0.0 { c.p("address") as u32 } else { 0x53 });
        }
        "lcd1602_i2c" | "lcd2004_i2c" => {
            let addr = if c.p("address") != 0.0 { c.p("address") as u32 } else { c.def.i2c_addr.unwrap_or(0x27) };
            l.label = format!("0x{addr:02x}");
        }
        _ => {}
    }
    l
}

fn sensor_label(ty: &str, on: bool) -> &'static str {
    match (ty, on) {
        ("pir", true) => "motion!",
        ("pir", false) => "no motion",
        ("ir_obstacle", true) => "obstacle!",
        ("ir_obstacle", false) => "clear",
        ("sound_sensor", true) => "loud!",
        ("sound_sensor", false) => "quiet",
        ("touch_ttp223", true) => "touched",
        ("touch_ttp223", false) => "not touched",
        (_, true) => "detected",
        (_, false) => "clear",
    }
}

/// A timed sequence for a one-shot user action: [(delay_sim_seconds, {state_key: value})].
pub fn action(c: &Ctx, name: &str) -> Vec<(f64, Vec<(&'static str, f64)>)> {
    match (c.comp.ty.as_str(), name) {
        ("capacitor", "discharge") => vec![(0.0, vec![("v", 0.0)])],
        ("rotary_encoder", "cw") => {
            let d = 0.02;
            let t = c.st("turns") + 1.0;
            vec![(d, vec![("a", 1.0)]), (d, vec![("b", 1.0)]), (d, vec![("a", 0.0)]), (d, vec![("b", 0.0), ("turns", t)])]
        }
        ("rotary_encoder", "ccw") => {
            let d = 0.02;
            let t = c.st("turns") - 1.0;
            vec![(d, vec![("b", 1.0)]), (d, vec![("a", 1.0)]), (d, vec![("b", 0.0)]), (d, vec![("a", 0.0), ("turns", t)])]
        }
        ("rotary_encoder", "click") => vec![(0.0, vec![("pressed", 1.0)]), (0.12, vec![("pressed", 0.0)])],
        _ => vec![],
    }
}

/// Parts whose electrical model is implemented (everything else is drawn and wired but inert).
pub fn is_simulated(def: &PartDef) -> bool {
    let ty = def.ty.as_str();
    ty == "rpi"
        || bjt_spec(ty).is_some()
        || mos_spec(ty).is_some()
        || load_spec(ty).is_some()
        || is_digital_sensor(def)
        || is_ao_do_module(def)
        || matches!(
            ty,
            "resistor" | "battery" | "capacitor" | "inductor" | "voltmeter" | "ammeter" | "led" | "led_ir" | "diode" | "schottky_1n5819" | "zener_diode" | "rgb_led" | "led_bar"
                | "seven_seg" | "button" | "pushbutton_6mm" | "toggle_switch" | "tilt_switch" | "reed_switch" | "slide_switch" | "potentiometer" | "slide_potentiometer" | "ldr"
                | "thermistor" | "buzzer_active" | "passive_buzzer" | "speaker_8ohm" | "laser_module" | "sg90_servo" | "servo_mg996r" | "servo_continuous" | "optocoupler_pc817"
                | "fsr_402" | "flex_sensor" | "analog_joystick" | "lm35_temperature" | "tmp36_temperature" | "ic_74hc00" | "ic_74hc02" | "ic_74hc08" | "ic_74hc32" | "ic_74hc86" | "ic_74hc04" | "ic_74hc14"
                | "net_label" | "adxl345_accelerometer" | "mcp4725_dac" | "pcf8574_expander" | "pcf8574a_expander" | "at24c32_eeprom" | "at24c256_eeprom" | "lcd1602_parallel" | "lcd2004_parallel" | "dht11_sensor" | "dht22" | "ams1117_3v3" | "lm7805" | "buck_converter" | "acs712_current_sensor" | "voltage_sensor_25v" | "uv_sensor_guva" | "water_level_sensor" | "mic_max9814" | "heart_beat_sensor" | "vibration_sensor_sw420" | "ks2e_relay" | "ne555_timer" | "ic_74hc138" | "ic_cd4017" | "ic_74hc165" | "ic_74hc4051" | "l293d" | "l298n_module" | "tb6612_module" | "drv8833_module" | "pcf8591" | "ads7830" | "mpu6050" | "ds3231" | "ds1307" | "bh1750_light" | "ads1115_adc" | "lcd1602_i2c" | "lcd2004_i2c" | "ds18b20" | "uln2003_array" | "ws2812_strip" | "led_ring" | "neopixel_matrix" | "relay_1ch" | "shift_register_74hc595" | "hcsr04" | "stepper_28byj48" | "keypad_4x4" | "rotary_encoder"
        )
}

pub fn pin_info_for(port: &str) -> Option<&'static pins::PinInfo> {
    pins::port_info(port)
}
