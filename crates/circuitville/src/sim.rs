//! The simulation session: circuit + undo, clock, GPIO pin state, solved electrical state, problems, guided-project checks.

use crate::catalog;
use crate::evaluate::{circuit_sig, evaluate, Eval, Memo};
use crate::model::{param_f, split_ep, Circuit};
use crate::netlist::Nets;
use crate::parts::{self, Ctx, Severity, State, World, V};
use crate::pins;
use crate::problems::{self, Fix, FixKind, Problem, Sev};
use crate::project::Project;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use crate::platform::Mutex;
use crate::platform::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pull {
    None,
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct PinState {
    pub out: bool,
    pub pull: Pull,
    pub level: bool,
    pub duty: Option<f64>,
    pub freq: f64,
    pub damaged: bool,
    pub hw: bool,
}

impl Default for PinState {
    fn default() -> Self {
        PinState { out: false, pull: Pull::Down, level: false, duty: None, freq: 0.0, damaged: false, hw: false }
    }
}

impl PinState {
    pub fn default_for(b: u8) -> PinState {
        PinState { pull: pins::default_pull(b), ..Default::default() }
    }
}

pub struct Clock {
    base_sim: f64,
    base_wall: Instant,
    pub speed: f64,
    pub paused: bool,
}

impl Clock {
    pub fn new() -> Clock {
        Clock { base_sim: 0.0, base_wall: Instant::now(), speed: 1.0, paused: false }
    }
    pub fn now(&self) -> f64 {
        if self.paused { self.base_sim } else { self.base_sim + self.base_wall.elapsed().as_secs_f64() * self.speed }
    }
    fn rebase(&mut self) {
        self.base_sim = self.now();
        self.base_wall = Instant::now();
    }
    pub fn set_speed(&mut self, s: f64) {
        self.rebase();
        // time never runs backwards or becomes NaN
        self.speed = if s.is_finite() { s.clamp(0.0, 1000.0) } else { 1.0 };
    }
    pub fn set_paused(&mut self, p: bool) {
        self.rebase();
        self.paused = p;
    }
    pub fn step(&mut self, dt: f64) {
        self.rebase();
        if dt.is_finite() && dt > 0.0 {
            self.base_sim += dt;
        }
    }
    pub fn reset(&mut self) {
        self.base_sim = 0.0;
        self.base_wall = Instant::now();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Running,
    Finished,
    Failed,
}

#[derive(Clone, Debug)]
pub struct ConsoleLine {
    pub text: String,
    pub is_error: bool,
}

#[derive(Default, Clone, Debug)]
pub struct Seen {
    pub vals: Vec<V>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

struct Pending {
    at: f64,
    comp: String,
    key: &'static str,
    val: f64,
}

#[derive(Clone, Debug)]
struct DemoAction {
    at: Option<f64>,
    when_lit: Option<String>,
    delay: f64,
    after: Option<f64>,
    op: Value,
    fired_at: Option<f64>,
}

struct Demo {
    actions: Vec<DemoAction>,
    base: Option<f64>,
    started_at: f64,
    last_fire: Option<f64>,
    /// the demo drives a Python program (kept for debugging output)
    #[allow(dead_code)]
    pi: bool,
}

pub const STARTER_CODE: &str = "from gpiozero import LED\nfrom time import sleep\n\nled = LED(17)\n\nwhile True:\n    led.on()\n    sleep(1)\n    led.off()\n    sleep(1)\n";

pub struct Sim {
    pub circuit: Circuit,
    pub comp_state: HashMap<String, State>,
    pub pins: BTreeMap<u8, PinState>,
    pub eval: Option<Eval>,
    pub clock: Clock,
    pub run_state: RunState,
    pub stop: bool,
    pub console: Vec<ConsoleLine>,
    pub code: String,
    pub static_problems: Vec<Problem>,
    pub runtime_problems: BTreeMap<String, Problem>,
    event_problems: BTreeMap<String, (Problem, bool)>,
    pub trace: HashMap<u8, Vec<(f64, bool)>>,
    pub pwm_seen: HashSet<u8>,
    pub input_changes: HashMap<u8, u32>,
    last_read: HashMap<u8, bool>,
    pub ever_lit: bool,
    pub seen: HashMap<(String, String), Seen>,
    pub scope: crate::scope::Scope,
    pub pixel_data: BTreeMap<u8, Vec<[u8; 3]>>,
    latched: HashSet<String>,
    pub project: Option<Project>,
    pub step_done: Vec<bool>,
    history: Vec<Circuit>,
    future: Vec<Circuit>,
    memo: Memo,
    last_tick: f64,
    pending: Vec<Pending>,
    demo: Option<Demo>,
    pub running_line: u32,
    pub dirty_code: bool,
    pub revision: u64,
    pub claimed: HashSet<u8>,
    pub first_setup_at: Option<f64>,
    pub photos: u32,
    pub i2c: crate::i2c::I2cState,
    pub locked: HashSet<String>,
    pub no_pi_mode: bool,
    /// Quest levels: unfinished wiring is shown as a gentle to-do, not a red error
    pub gentle: bool,
    /// bumped whenever the problem list may have changed (see `problems_rev`)
    prob_rev: u64,
    /// (prob_rev, gentle, list lengths) -> the sorted list `problems()` returns; the UI asks for it several times per frame
    prob_cache: std::cell::RefCell<Option<(ProbKey, Vec<Problem>)>>,
    /// electrical signature of the circuit the static checks last ran on (moving a part does not re-run them)
    static_sig: Option<u64>,
}

type ProbKey = (u64, bool, usize, usize, usize);

impl Sim {
    pub fn new() -> Sim {
        let mut s = Sim {
            circuit: Circuit::default(),
            comp_state: HashMap::new(),
            pins: BTreeMap::new(),
            eval: None,
            clock: Clock::new(),
            run_state: RunState::Idle,
            stop: false,
            console: vec![],
            code: STARTER_CODE.to_string(),
            static_problems: vec![],
            runtime_problems: BTreeMap::new(),
            event_problems: BTreeMap::new(),
            trace: HashMap::new(),
            pwm_seen: HashSet::new(),
            input_changes: HashMap::new(),
            last_read: HashMap::new(),
            ever_lit: false,
            seen: HashMap::new(),
            scope: Default::default(),
            pixel_data: BTreeMap::new(),
            latched: HashSet::new(),
            project: None,
            step_done: vec![],
            history: vec![],
            future: vec![],
            memo: Memo::default(),
            last_tick: 0.0,
            pending: vec![],
            demo: None,
            running_line: 0,
            dirty_code: false,
            revision: 0,
            claimed: HashSet::new(),
            first_setup_at: None,
            photos: 0,
            i2c: Default::default(),
            locked: HashSet::new(),
            no_pi_mode: false,
            gentle: false,
            prob_rev: 0,
            prob_cache: std::cell::RefCell::new(None),
            static_sig: None,
        };
        s.circuit_changed();
        s
    }

    // ------------------------------------------------------------------ circuit editing
    pub fn checkpoint(&mut self) {
        // a checkpoint identical to the previous one (a click that did not change anything) is not an undo step
        if self.history.last() != Some(&self.circuit) {
            self.history.push(self.circuit.clone());
            if self.history.len() > HISTORY_MAX {
                let extra = self.history.len() - HISTORY_MAX;
                self.history.drain(..extra);
            }
        }
        self.future.clear();
    }

    /// Edit the circuit as one undoable step.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Circuit) -> R) -> R {
        self.checkpoint();
        let r = f(&mut self.circuit);
        self.circuit_changed();
        r
    }

    /// Edit without creating an undo point (dragging a part, typing a value).
    pub fn edit_live<R>(&mut self, f: impl FnOnce(&mut Circuit) -> R) -> R {
        let r = f(&mut self.circuit);
        self.circuit_changed();
        r
    }

    pub fn undo(&mut self) {
        if let Some(c) = self.history.pop() {
            self.future.push(std::mem::replace(&mut self.circuit, c));
            self.circuit_changed();
        }
    }
    pub fn redo(&mut self) {
        if let Some(c) = self.future.pop() {
            self.history.push(std::mem::replace(&mut self.circuit, c));
            if self.history.len() > HISTORY_MAX {
                self.history.remove(0);
            }
            self.circuit_changed();
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Call after any structural change: re-validate and re-solve.
    pub fn circuit_changed(&mut self) {
        self.revision += 1;
        let ids: HashSet<&String> = self.circuit.components.keys().collect();
        self.comp_state.retain(|k, _| ids.contains(k));
        // The static checks (ERC + the DC worst-case scenarios, several full solves) only depend on the parts, their
        // settings and names, and the wires: not on positions. Dropping a dragged part does not re-run them.
        let sig = electrical_sig(&self.circuit);
        if self.static_sig != Some(sig) {
            self.static_sig = Some(sig);
            let mut p = problems::run_erc(&self.circuit);
            p.extend(problems::run_dc(&self.circuit));
            if p != self.static_problems {
                self.static_problems = p;
                self.touch_problems();
            }
        }
        self.resolve();
    }

    /// The problem list may have changed: drop the cached copy.
    fn touch_problems(&mut self) {
        self.prob_rev += 1;
    }

    /// A counter that changes whenever the problem list may have changed (for callers that cache derived data).
    pub fn problems_rev(&self) -> u64 {
        self.prob_rev
    }

    /// Insert / replace a runtime problem; only a real change invalidates the cached list.
    fn put_runtime(&mut self, key: String, p: Problem) {
        if self.runtime_problems.get(&key) != Some(&p) {
            self.runtime_problems.insert(key, p);
            self.touch_problems();
        }
    }

    /// Start a fresh, empty circuit with a starter program.
    pub fn new_blank(&mut self) {
        self.project = None;
        self.step_done.clear();
        self.load_circuit(Circuit::default());
        self.code = STARTER_CODE.to_string();
        self.clock.reset();
        self.last_tick = 0.0;
    }

    pub fn load_circuit(&mut self, c: Circuit) {
        self.circuit = c;
        self.history.clear();
        self.future.clear();
        self.reset_run_state();
        self.circuit_changed();
    }

    pub fn apply_fix(&mut self, fix: &Fix) {
        match &fix.kind {
            FixKind::FlipPart { comp } => {
                let comp = comp.clone();
                self.edit(|c| {
                    // swap the two wires' ports of an LED: simplest honest "flip" = mirror the part
                    if let Some(p) = c.components.get_mut(&comp) {
                        let (a, b) = if p.ty == "led" { ("anode", "cathode") } else { ("a", "b") };
                        let (ea, eb) = (format!("{comp}.{a}"), format!("{comp}.{b}"));
                        for w in c.wires.values_mut() {
                            if w.a == ea { w.a = eb.clone() } else if w.a == eb { w.a = ea.clone() }
                            if w.b == ea { w.b = eb.clone() } else if w.b == eb { w.b = ea.clone() }
                        }
                    }
                });
            }
            FixKind::InsertSeriesResistor { led, ohms } => {
                let (led, ohms) = (led.clone(), *ohms);
                self.edit(|c| insert_series_resistor(c, &led, ohms as f64));
            }
        }
    }

    // ------------------------------------------------------------------ solving
    pub fn resolve(&mut self) {
        for _ in 0..3 {
            let nets = Nets::new(&self.circuit);
            let ev = evaluate(&self.circuit, &mut self.comp_state, &self.pins, nets, false, 0.0, &mut self.memo);
            let damaged = self.after_eval(ev);
            if !damaged {
                break;
            }
        }
    }

    /// Record one scope sample of every GPIO in use and every meter / LED / capacitor.
    fn sample_scope(&mut self, ev: &Eval, now: f64) {
        for (b, pe) in &ev.pins {
            if self.claimed.contains(b) || self.pins.contains_key(b) {
                self.scope.push(&format!("GPIO{b}"), "V", true, now, pe.v);
            }
        }
        for (cid, live) in &ev.comps {
            let Some(c) = self.circuit.components.get(cid) else { continue };
            match c.ty.as_str() {
                "voltmeter" | "capacitor" => {
                    if let Some(v) = live.f("volts").or_else(|| live.f("voltage")) {
                        self.scope.push(&format!("{} volts", c.name), "V", false, now, v);
                    }
                }
                "ammeter" | "led" | "inductor" => {
                    let ma = if c.ty == "ammeter" { live.f("ma").unwrap_or(live.current_ma) } else { live.current_ma };
                    self.scope.push(&format!("{} mA", c.name), "mA", false, now, ma);
                }
                _ => {}
            }
        }
    }

    /// Returns true if a pin was just damaged (the caller re-solves).
    fn after_eval(&mut self, ev: Eval) -> bool {
        let now = self.clock.now();
        let mut damaged = false;
        if ev.comps.values().any(|l| l.lit) {
            self.ever_lit = true;
        }
        // scope: GPIO levels in use, plus every meter / LED / capacitor value
        if self.scope.due(now) {
            self.sample_scope(&ev, now);
        }
        // value tracker for guide checks
        for (cid, live) in &ev.comps {
            let Some(c) = self.circuit.components.get(cid) else { continue };
            for (k, v) in &live.vals {
                let e = self.seen.entry((c.ty.clone(), (*k).to_string())).or_default();
                match v {
                    V::F(x) => {
                        e.min = Some(e.min.map_or(*x, |m| m.min(*x)));
                        e.max = Some(e.max.map_or(*x, |m| m.max(*x)));
                    }
                    other => {
                        if !e.vals.contains(other) {
                            e.vals.push(other.clone());
                        }
                    }
                }
            }
            if live.lit {
                let e = self.seen.entry((c.ty.clone(), "lit".into())).or_default();
                if !e.vals.contains(&V::B(true)) {
                    e.vals.push(V::B(true));
                }
            } else if c.ty == "led" {
                let e = self.seen.entry((c.ty.clone(), "lit".into())).or_default();
                if !e.vals.contains(&V::B(false)) {
                    e.vals.push(V::B(false));
                }
            }
        }
        // runtime problems
        let before = self.event_problems.len();
        self.event_problems.retain(|_, (_, clear)| !*clear);
        let mut changed = self.event_problems.len() != before;
        for (cid, e) in &ev.events {
            let id = format!("{}:{}", e.code, cid);
            if self.event_problems.contains_key(&id) {
                continue;
            }
            let targets = vec![(cid.clone(), String::new())];
            let mut p = problems::problem(e.code, if e.severity == Severity::Error { Sev::Error } else { Sev::Warning }, e.message.clone(), &e.why, e.doc, targets, None);
            p.id = id.clone();
            p.runtime = true;
            self.event_problems.insert(id, (p, e.clear));
            changed = true;
        }
        if changed {
            self.touch_problems();
        }
        for (cid, live) in &ev.comps {
            if live.burnt {
                let comp = &self.circuit.components[cid];
                let at = self.comp_state.get(cid).and_then(|s| s.get("burnt_at_ma")).copied();
                let key = format!("led_burnt:{cid}");
                let msg = match at {
                    Some(ma) => format!("{} burnt out: {:.0} mA flowed through it, more than 1.5× its {:.0} mA rating.", comp.name, ma, if comp.params.contains_key("max_ma") { param_f(&comp.params, "max_ma") } else { 20.0 }),
                    None => format!("{} burnt out.", comp.name),
                };
                let mut p = problems::problem("led_burnt", Sev::Error, msg, "Without a resistor an LED draws as much current as the supply gives. It heats up and the chip inside fails. Add a resistor, then press “Repair parts”.", "concepts/current-limiting", vec![(cid.clone(), "anode".into())],
                    Some(Fix { label: "Add a 330 Ω resistor in series".into(), kind: FixKind::InsertSeriesResistor { led: cid.clone(), ohms: 330 } }));
                p.runtime = true;
                p.id = key.clone();
                self.put_runtime(key, p);
            }
        }
        for (b, pe) in &ev.pins {
            if pe.st.out && pe.current_ma.abs() > pins::PIN_DAMAGE_MA && !pe.st.damaged && self.run_state == RunState::Running {
                if let Some(p) = self.pins.get_mut(b) {
                    p.damaged = true;
                    damaged = true;
                }
                let key = format!("pin_damaged:{b}");
                let pi = self.circuit.pi().unwrap_or("").to_string();
                let mut p = problems::problem("pin_damaged", Sev::Error, format!("GPIO{b} was damaged: {:.0} mA flowed through it.", pe.current_ma.abs()), "A GPIO pin can only supply a few milliamps. Too much current fries the pin driver for good. Add a resistor, then press “Repair parts”.", "concepts/current-limiting", vec![(pi, format!("GPIO{b}"))], None);
                p.runtime = true;
                p.id = key.clone();
                self.put_runtime(key, p);
            }
            if pe.floating && self.claimed.contains(b) {
                let key = format!("floating_input:{b}");
                let pi = self.circuit.pi().unwrap_or("").to_string();
                let mut p = problems::problem("floating_input", Sev::Warning, format!("GPIO{b} is an input with nothing pulling it high or low: it will read random values."), "A pin that is not connected to anything “floats” and picks up noise. Enable a pull-up/pull-down (gpiozero Button does this by default) or wire a resistor.", "concepts/floating-input", vec![(pi, format!("GPIO{b}"))], None);
                p.runtime = true;
                p.id = key.clone();
                self.put_runtime(key, p);
            }
            // input edge counting
            if !pe.st.out {
                let prev = self.last_read.insert(*b, pe.read);
                if prev.is_some() && prev != Some(pe.read) {
                    *self.input_changes.entry(*b).or_default() += 1;
                }
            } else {
                self.last_read.remove(b);
            }
        }
        let _ = now;
        self.eval = Some(ev);
        damaged
    }

    /// Everything shown in the Problems panel (cached: cheap to call every frame).
    pub fn problems(&self) -> Vec<Problem> {
        self.with_problems(|p| p.to_vec())
    }

    /// (errors, warnings) in the Problems panel, without copying the list.
    pub fn problem_counts(&self) -> (usize, usize) {
        self.with_problems(|p| {
            let e = p.iter().filter(|x| x.severity == Sev::Error).count();
            (e, p.len() - e)
        })
    }

    /// Borrow the (cached) problem list.
    pub fn with_problems<R>(&self, f: impl FnOnce(&[Problem]) -> R) -> R {
        let key: ProbKey = (self.prob_rev, self.gentle, self.static_problems.len(), self.runtime_problems.len(), self.event_problems.len());
        let stale = self.prob_cache.borrow().as_ref().map(|c| c.0 != key).unwrap_or(true);
        if stale {
            let fresh = self.compute_problems();
            *self.prob_cache.borrow_mut() = Some((key, fresh));
        }
        // a shared borrow: `f` may itself ask for the problems again
        let cache = self.prob_cache.borrow();
        f(cache.as_ref().map(|c| &c.1[..]).unwrap_or(&[]))
    }

    fn compute_problems(&self) -> Vec<Problem> {
        let mut out = self.static_problems.clone();
        out.extend(self.runtime_problems.values().cloned());
        out.extend(self.event_problems.values().map(|(p, _)| p.clone()));
        if self.gentle {
            for p in out.iter_mut() {
                if p.code == "unconnected_pin" {
                    p.severity = Sev::Warning;
                    p.message = p.message.replacen("isn't connected to anything.", "is waiting for a wire.", 1);
                    p.why = "Not an error yet: this part still needs a wire. Drag from its dot to another dot to finish the loop.".into();
                }
            }
        }
        out.sort_by(|a, b| b.severity.cmp(&a.severity));
        out
    }

    pub fn error_count(&self) -> usize {
        self.problem_counts().0
    }

    // ------------------------------------------------------------------ time
    /// Advance dynamic parts (capacitors, inductors), scripted actions and the demo player. Called every UI frame.
    /// Temperature (°C) and humidity (%) from a DHT11 / DHT22 whose DATA is wired to `bcm` (None = no sensor answers).
    pub fn dht_read(&mut self, bcm: u8, kind: u8) -> Option<(f64, f64)> {
        let ev = self.eval.as_ref()?;
        let pi = self.circuit.pi()?;
        let pin_net = ev.nets.net(pi, &format!("GPIO{bcm}"));
        for c in self.circuit.components.values() {
            let want = match kind {
                11 => "dht11_sensor",
                _ => "dht22",
            };
            if c.ty != want || ev.nets.net(&c.id, "data") != pin_net {
                continue;
            }
            let (v, g) = (ev.sol.v(&ev.nets.net(&c.id, "vcc")), ev.sol.v(&ev.nets.net(&c.id, "gnd")));
            if v - g < 3.0 {
                continue;
            }
            if crate::model::param_s(&c.params, "pullup") == "external" {
                let pulled = ev.nets.members.get(&pin_net).into_iter().flatten().any(|ep| {
                    let (oc, op) = crate::model::split_ep(ep);
                    self.circuit.components.get(oc).map(|x| x.ty == "resistor").unwrap_or(false) && (ev.sol.v(&ev.nets.net(oc, if op == "a" { "b" } else { "a" })) - 3.3).abs() < 0.3
                });
                if !pulled {
                    continue;
                }
            }
            let st = self.comp_state.get(&c.id);
            let t = st.and_then(|s| s.get("temperature")).copied().unwrap_or(24.0);
            let h = st.and_then(|s| s.get("humidity")).copied().unwrap_or(40.0);
            return Some(if kind == 11 { (t.round(), h.round()) } else { ((t * 10.0).round() / 10.0, (h * 10.0).round() / 10.0) });
        }
        None
    }

    /// A NeoPixel program pushed colours to a GPIO pin: store them on every strip whose DIN is wired to it.
    pub fn set_pixels(&mut self, bcm: u8, rgb: &[[u8; 3]]) {
        self.pixel_data.insert(bcm, rgb.to_vec());
        let Some(ev) = self.eval.as_ref() else { return };
        let Some(pi) = self.circuit.pi() else { return };
        let pin_net = ev.nets.net(pi, &format!("GPIO{bcm}"));
        let hits: Vec<String> = self.circuit.components.values().filter(|c| matches!(c.ty.as_str(), "ws2812_strip" | "led_ring" | "neopixel_matrix") && ev.nets.net(&c.id, "din") == pin_net).map(|c| c.id.clone()).collect();
        for cid in hits {
            let st = self.comp_state.entry(cid).or_default();
            for (i, p) in rgb.iter().enumerate() {
                st.insert(format!("px{i}"), ((p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32) as f64);
            }
        }
        self.resolve();
    }

    pub fn tick(&mut self) {
        let now = self.clock.now();
        let elapsed = (now - self.last_tick).max(0.0);
        self.last_tick = now;
        // scripted one-shot sequences (encoder clicks...)
        let mut changed = self.run_pending();
        self.run_demo(now, &mut changed);
        let dynamic = self.circuit.components.values().any(|c| catalog::part(&c.ty).map(|d| d.dynamic).unwrap_or(false));
        if dynamic && elapsed > 0.0 {
            let mut left = elapsed;
            let mut steps = 0;
            let chunk = (elapsed / 8.0).clamp(0.01, 0.1);
            // the wiring does not change between sub-steps: build the nets once
            let nets0 = Nets::new(&self.circuit);
            while left > 1e-9 && steps < 8 {
                let dt = left.min(chunk);
                left -= dt;
                steps += 1;
                let nets = nets0.clone();
                let ev = evaluate(&self.circuit, &mut self.comp_state, &self.pins, nets, false, dt, &mut self.memo);
                // commit dynamic state
                for (cid, c) in &self.circuit.components {
                    let st = self.comp_state.entry(cid.clone()).or_default();
                    match c.ty.as_str() {
                        "capacitor" => {
                            st.insert("v".into(), ev.sol.v(&ev.nets.net(cid, "a")) - ev.sol.v(&ev.nets.net(cid, "b")));
                        }
                        "inductor" => {
                            st.insert("i".into(), ev.sol.current(cid));
                        }
                        _ => {}
                    }
                }
                self.after_eval(ev);
            }
            changed = false;
        }
        if changed {
            self.resolve();
        }
        // a steady circuit never re-solves, so keep sampling its last state or the scope would stay empty
        let t = self.clock.now();
        if self.scope.due(t) {
            if let Some(ev) = self.eval.take() {
                self.sample_scope(&ev, t);
                self.eval = Some(ev);
            }
        }
        self.update_guide();
    }

    /// Apply scripted state changes (encoder clicks...) whose time has come, one at a time so quadrature order is kept.
    pub fn run_pending(&mut self) -> bool {
        let now = self.clock.now();
        let mut any = false;
        loop {
            let Some(i) = self.pending.iter().enumerate().filter(|(_, p)| p.at <= now).min_by(|a, b| a.1.at.total_cmp(&b.1.at)).map(|(i, _)| i) else { break };
            let p = self.pending.remove(i);
            self.comp_state.entry(p.comp).or_default().insert(p.key.to_string(), p.val);
            self.resolve();
            any = true;
            break; // one change per call: the program polls between changes
        }
        any
    }

    pub fn has_dynamics(&self) -> bool {
        self.circuit.components.values().any(|c| catalog::part(&c.ty).map(|d| d.dynamic).unwrap_or(false))
    }

    // ------------------------------------------------------------------ interaction
    pub fn on_key(&self, cid: &str) -> Option<String> {
        let c = self.circuit.components.get(cid)?;
        let d = catalog::part(&c.ty)?;
        match d.interactive.as_deref() {
            Some("momentary") => Some("pressed".into()),
            Some("toggle") => Some(if d.toggle_key.is_empty() { "closed".into() } else { d.toggle_key.clone() }),
            _ => None,
        }
    }

    pub fn set_state(&mut self, cid: &str, key: &str, v: f64) {
        self.comp_state.entry(cid.to_string()).or_default().insert(key.to_string(), v);
        self.resolve();
    }

    pub fn state_of(&self, cid: &str, key: &str) -> f64 {
        self.comp_state.get(cid).and_then(|s| s.get(key)).copied().unwrap_or(0.0)
    }

    pub fn do_action(&mut self, cid: &str, name: &str) {
        let Some(comp) = self.circuit.components.get(cid) else { return };
        let Some(def) = catalog::part(&comp.ty) else { return };
        let mut st = self.comp_state.get(cid).cloned().unwrap_or_default();
        let world_nets = Nets::new(&self.circuit);
        let world = World { circuit: &self.circuit, nets: &world_nets, rails: HashMap::new(), pins: BTreeMap::new(), pin_net: BTreeMap::new() };
        let usage = std::cell::Cell::new(false);
        let ctx = Ctx { id: cid, comp, def, w: &world, state: &mut st, prev: None, static_: false, dt: 0.0, usage: &usage };
        let seq = parts::action(&ctx, name);
        let cid = cid.to_string();
        let now = self.clock.now();
        let mut t = now;
        for (d, kv) in seq {
            t += d;
            for (k, v) in kv {
                if t <= now {
                    self.comp_state.entry(cid.clone()).or_default().insert(k.to_string(), v);
                } else {
                    self.pending.push(Pending { at: t, comp: cid.clone(), key: k, val: v });
                }
            }
        }
        self.resolve();
    }

    pub fn reset_damage(&mut self) {
        for st in self.comp_state.values_mut() {
            st.retain(|k, _| !k.starts_with("burnt"));
        }
        for p in self.pins.values_mut() {
            p.damaged = false;
        }
        self.runtime_problems.retain(|_, p| p.code != "led_burnt" && p.code != "pin_damaged");
        self.touch_problems();
        self.resolve();
    }

    pub fn reset_run_state(&mut self) {
        self.trace.clear();
        self.pwm_seen.clear();
        self.input_changes.clear();
        self.last_read.clear();
        self.ever_lit = false;
        self.seen.clear();
        self.scope.clear();
        self.pixel_data.clear();
        self.latched.clear();
        self.runtime_problems.clear();
        self.event_problems.clear();
        self.touch_problems();
        self.comp_state.clear();
        self.console.clear();
        self.pending.clear();
        self.demo = None;
        self.pins.clear();
        self.claimed.clear();
        self.first_setup_at = None;
        self.photos = 0;
        self.i2c = Default::default();
        self.running_line = 0;
        for d in self.step_done.iter_mut() {
            *d = false;
        }
        if self.run_state != RunState::Running {
            self.run_state = RunState::Idle;
        }
    }

    pub fn begin_run(&mut self) {
        self.pins.clear();
        self.claimed.clear();
        self.trace.clear();
        self.pwm_seen.clear();
        self.runtime_problems.clear();
        self.touch_problems();
        self.stop = false;
        self.run_state = RunState::Running;
        self.first_setup_at = None;
        self.i2c = Default::default();
        self.console.clear();
        self.console.push(ConsoleLine { text: "▶ Running main.py …\n".into(), is_error: false });
        self.resolve();
    }

    pub fn end_run(&mut self, state: RunState) {
        self.run_state = state;
        self.running_line = 0;
        self.pins.clear();
        self.claimed.clear();
        self.resolve();
    }

    // ------------------------------------------------------------------ guided projects
    pub fn open_project(&mut self, p: Project) {
        let mut circuit = Circuit::from_project(&p.circuit);
        if crate::layout::needs_layout(&circuit) {
            crate::layout::tidy(&mut circuit);
        }
        self.step_done = vec![false; p.steps.len()];
        self.code = p.files.get("main.py").cloned().unwrap_or_default();
        self.project = Some(p);
        self.load_circuit(circuit);
        self.dirty_code = false;
        self.clock.reset();
        self.last_tick = 0.0;
    }

    /// Start the scripted "user" that shows the project working.
    pub fn start_demo(&mut self) {
        let Some(p) = &self.project else { return };
        let (pi, script) = (p.pi, p.script.clone());
        self.start_script(&script, pi);
    }

    /// Play scripted inputs ({"at":t,"press"|"release"|"set"|"param"|"action":...}) relative to program start.
    pub fn start_script(&mut self, script: &[Value], pi: bool) {
        let actions: Vec<DemoAction> = script
            .iter()
            .map(|a| DemoAction {
                at: a.get("at").and_then(|x| x.as_f64()),
                when_lit: a.get("when_lit").and_then(|x| x.as_str()).map(|s| s.to_string()),
                delay: a.get("delay").and_then(|x| x.as_f64()).unwrap_or(0.0),
                after: a.get("after").and_then(|x| x.as_f64()),
                op: a.clone(),
                fired_at: None,
            })
            .collect();
        self.demo = Some(Demo { actions, base: if pi { None } else { Some(self.clock.now()) }, started_at: self.clock.now(), last_fire: None, pi });
    }

    fn run_demo(&mut self, now: f64, changed: &mut bool) {
        let Some(mut d) = self.demo.take() else { return };
        if d.base.is_none() {
            if self.run_state != RunState::Running && now - d.started_at > 0.5 {
                // the program already finished: play anyway, relative to now
                d.base = Some(now);
            } else if let Some(t) = self.first_setup_at {
                if now - t > 0.4 {
                    d.base = Some(now);
                }
            }
        }
        if let Some(base) = d.base {
            let rel = now - base;
            let lit_now = |me: &Sim, id: &str| me.eval.as_ref().and_then(|e| e.comps.get(id)).map(|l| l.lit).unwrap_or(false);
            let mut fire: Vec<Value> = vec![];
            for i in 0..d.actions.len() {
                if d.actions[i].fired_at.is_some() {
                    continue;
                }
                let due = if let Some(id) = d.actions[i].when_lit.clone() {
                    if lit_now(self, &id) {
                        d.actions[i].at = Some(rel + d.actions[i].delay);
                        d.actions[i].when_lit = None;
                    }
                    false
                } else if let Some(after) = d.actions[i].after {
                    d.last_fire.map(|t| rel >= t + after).unwrap_or(false)
                } else {
                    d.actions[i].at.map(|t| rel >= t).unwrap_or(false)
                };
                if due {
                    d.actions[i].fired_at = Some(rel);
                    d.last_fire = Some(rel);
                    fire.push(d.actions[i].op.clone());
                }
            }
            for op in fire {
                self.run_op(&op);
                *changed = true;
            }
            if d.actions.iter().all(|a| a.fired_at.is_some()) {
                return;
            }
        }
        self.demo = Some(d);
    }

    fn run_op(&mut self, op: &Value) {
        let comp_of = |v: Option<&Value>| v.and_then(|x| x.as_str()).map(|s| s.to_string());
        if let Some(id) = comp_of(op.get("press")) {
            if let Some(k) = self.on_key(&id) {
                self.comp_state.entry(id).or_default().insert(k, 1.0);
            }
        } else if let Some(id) = comp_of(op.get("release")) {
            if let Some(k) = self.on_key(&id) {
                self.comp_state.entry(id).or_default().insert(k, 0.0);
            }
        } else if let Some(a) = op.get("set").and_then(|x| x.as_array()) {
            if let (Some(id), Some(k), Some(v)) = (a.first().and_then(|x| x.as_str()), a.get(1).and_then(|x| x.as_str()), a.get(2)) {
                let f = v.as_f64().or_else(|| v.as_bool().map(|b| b as u8 as f64)).unwrap_or(0.0);
                self.comp_state.entry(id.to_string()).or_default().insert(k.to_string(), f);
            }
        } else if let Some(a) = op.get("param").and_then(|x| x.as_array()) {
            if let (Some(id), Some(k), Some(v)) = (a.first().and_then(|x| x.as_str()), a.get(1).and_then(|x| x.as_str()), a.get(2)) {
                if let Some(c) = self.circuit.components.get_mut(id) {
                    c.params.insert(k.to_string(), v.clone());
                }
            }
        } else if let Some(a) = op.get("action") {
            let (id, name) = match a {
                Value::Array(x) => (x.first().and_then(|y| y.as_str()).map(|s| s.to_string()), x.get(1).and_then(|y| y.as_str()).map(|s| s.to_string())),
                Value::String(s) => (op.get("comp").or(op.get("at_comp")).and_then(|y| y.as_str()).map(|x| x.to_string()), Some(s.clone())),
                _ => (None, None),
            };
            if let (Some(id), Some(name)) = (id, name) {
                self.do_action(&id, &name);
            }
        }
    }

    pub fn demo_active(&self) -> bool {
        self.demo.is_some()
    }

    fn update_guide(&mut self) {
        let Some(p) = self.project.clone() else { return };
        for (i, s) in p.steps.iter().enumerate() {
            if i < self.step_done.len() && !self.step_done[i] {
                if let Some(chk) = &s.check {
                    if self.check(chk) {
                        self.step_done[i] = true;
                    }
                }
            }
        }
    }

    pub fn check(&mut self, chk: &Value) -> bool {
        let kind = chk.get("kind").and_then(|x| x.as_str()).unwrap_or("");
        let comps = &self.circuit.components;
        let s = |k: &str| chk.get(k).and_then(|x| x.as_str()).unwrap_or("");
        let f = |k: &str| chk.get(k).and_then(|x| x.as_f64());
        match kind {
            "has_component" => comps.values().filter(|c| c.ty == s("type")).count() as f64 >= f("count").unwrap_or(1.0),
            "has_components" => chk.get("types").and_then(|t| t.as_object()).map(|t| t.iter().all(|(ty, n)| comps.values().filter(|c| &c.ty == ty).count() as f64 >= n.as_f64().unwrap_or(1.0))).unwrap_or(true),
            "no_errors" => !comps.is_empty() && !self.static_problems.iter().any(|p| p.severity == Sev::Error) && comps.values().any(|c| c.ty != "rpi"),
            "wired" => self.wired(s("port"), s("type")),
            "ever_lit" => self.ever_lit,
            "pin_toggles" => {
                let pin = f("pin").unwrap_or(0.0) as u8;
                let tr = self.trace.get(&pin).cloned().unwrap_or_default();
                tr.windows(2).filter(|w| w[0].1 != w[1].1).count() as f64 >= f("count").unwrap_or(2.0)
            }
            "pin_high_seen" => self.trace.get(&(f("pin").unwrap_or(0.0) as u8)).map(|t| t.iter().any(|x| x.1)).unwrap_or(false),
            "pin_input_changed" => self.input_changes.get(&(f("pin").unwrap_or(0.0) as u8)).copied().unwrap_or(0) as f64 >= f("count").unwrap_or(1.0),
            "pwm_seen" => self.pwm_seen.contains(&(f("pin").unwrap_or(0.0) as u8)),
            "console_contains" => self.console.iter().any(|l| !l.is_error && l.text.contains(s("text"))),
            "comp_flag" => self.seen.get(&(s("type").to_string(), s("flag").to_string())).map(|e| e.vals.contains(&V::B(true)) || e.max.map(|m| m != 0.0).unwrap_or(false)).unwrap_or(false),
            "saw" => {
                let want = chk.get("values").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                let Some(e) = self.seen.get(&(s("type").to_string(), s("key").to_string())) else { return false };
                want.iter().all(|w| match w {
                    Value::Bool(b) => e.vals.contains(&V::B(*b)),
                    Value::String(x) => e.vals.contains(&V::S(x.clone())),
                    Value::Number(n) => e.vals.contains(&V::F(n.as_f64().unwrap_or(0.0))),
                    _ => false,
                })
            }
            "reached" => {
                let key = if s("key").is_empty() { s("flag") } else { s("key") };
                let ty = s("type");
                if ty == "camera_module" && key == "photos" {
                    return self.photos as f64 >= f("high").unwrap_or(1.0);
                }
                match self.seen.get(&(ty.to_string(), key.to_string())) {
                    Some(e) => e.min.is_some() && f("low").map(|l| e.min.unwrap() <= l).unwrap_or(true) && f("high").map(|h| e.max.unwrap() >= h).unwrap_or(true),
                    None => false,
                }
            }
            "band" | "lit_now" => {
                let key = chk.to_string();
                if self.latched.contains(&key) {
                    return true;
                }
                let ok = match (&self.eval, kind) {
                    (Some(ev), "band") => ev.comps.iter().any(|(cid, l)| {
                        comps.get(cid).map(|c| c.ty == s("type")).unwrap_or(false) && l.f(s("key")).map(|v| v >= f("lo").unwrap_or(f64::MIN) && v <= f("hi").unwrap_or(f64::MAX)).unwrap_or(false)
                    }),
                    (Some(ev), _) => ev.comps.iter().filter(|(cid, l)| comps.get(*cid).map(|c| c.ty == "led").unwrap_or(false) && l.lit).count() as f64 >= f("count").unwrap_or(1.0),
                    _ => false,
                };
                if ok {
                    self.latched.insert(key);
                }
                ok
            }
            "all" => {
                let list = chk.get("checks").and_then(|x| x.as_array()).cloned().unwrap_or_default();
                list.iter().all(|c| self.check(c))
            }
            _ => false,
        }
    }

    /// Is a component of `ty` reachable from Pi port `port` (looking through resistors and buttons)?
    fn wired(&self, port: &str, ty: &str) -> bool {
        let Some(ev) = &self.eval else { return false };
        let Some(pi) = self.circuit.pi() else { return false };
        let Some(start) = ev.nets.of.get(&format!("{pi}.{port}")) else { return false };
        let mut seen = vec![start.clone()];
        let mut q = vec![start.clone()];
        while let Some(n) = q.pop() {
            for ep in ev.nets.members.get(&n).into_iter().flatten() {
                let (cid, _) = split_ep(ep);
                let Some(c) = self.circuit.components.get(cid) else { continue };
                if c.ty == ty {
                    return true;
                }
                if c.ty == "resistor" || c.ty == "button" {
                    if let Some(def) = catalog::part(&c.ty) {
                        for p in &def.ports {
                            let nn = ev.nets.net(cid, &p.name);
                            if !seen.contains(&nn) {
                                seen.push(nn.clone());
                                q.push(nn);
                            }
                        }
                    }
                }
            }
        }
        false
    }

    // ------------------------------------------------------------------ hardware (called by the running program)
    pub fn hw_setup(&mut self, bcm: u8, out: bool, pull: Pull, initial: Option<bool>) -> Result<(), String> {
        if bcm > 27 {
            return Err(format!("GPIO{bcm} does not exist on the Raspberry Pi header (BCM 0-27)."));
        }
        let now = self.clock.now();
        if self.first_setup_at.is_none() {
            self.first_setup_at = Some(now);
        }
        self.claimed.insert(bcm);
        let st = PinState { out, pull, level: initial.unwrap_or(false), duty: None, freq: 0.0, damaged: self.pins.get(&bcm).map(|p| p.damaged).unwrap_or(false), hw: false };
        if out {
            self.trace.entry(bcm).or_default().push((now, st.level));
        }
        self.pins.insert(bcm, st);
        self.check_wired(bcm);
        self.resolve();
        Ok(())
    }

    fn check_wired(&mut self, b: u8) {
        let key = format!("pin_not_wired:{b}");
        let Some(pi) = self.circuit.pi().map(|s| s.to_string()) else {
            let mut p = problems::problem("no_pi", Sev::Warning, "Your code uses GPIO pins but there is no Raspberry Pi in the circuit.".into(), "Drag the Raspberry Pi from the palette onto the canvas.", "concepts/getting-started", vec![], None);
            p.runtime = true;
            p.id = "no_pi".into();
            self.put_runtime("no_pi".into(), p);
            return;
        };
        let nets = Nets::new(&self.circuit);
        let n = nets.net(&pi, &format!("GPIO{b}"));
        let prefix = format!("{pi}.");
        if nets.members.get(&n).map(|m| m.iter().all(|e| e.starts_with(&prefix))).unwrap_or(true) {
            let mut p = problems::problem("pin_not_wired", Sev::Warning, format!("Your code uses GPIO{b}, but nothing is wired to that pin in the circuit."), "The program will run, but no part on the canvas will react. Wire a component to this pin (or change the pin number).", "concepts/getting-started", vec![(pi, format!("GPIO{b}"))], None);
            p.runtime = true;
            p.id = key.clone();
            self.put_runtime(key, p);
        }
    }

    pub fn hw_write(&mut self, bcm: u8, high: bool) {
        let e_was_high = self.eval.as_ref().and_then(|e| e.pins.get(&bcm)).map(|p| p.v > 1.65).unwrap_or(false);
        let now = self.clock.now();
        let st = self.pins.entry(bcm).or_insert_with(|| PinState::default_for(bcm));
        let changed = !st.out || st.level != high || st.duty.is_some();
        st.out = true;
        st.level = high;
        st.duty = None;
        if changed {
            self.trace.entry(bcm).or_default().push((now, high));
            if self.trace[&bcm].len() > 4000 {
                self.trace.get_mut(&bcm).unwrap().drain(..2000);
            }
            self.resolve();
            if e_was_high && !high {
                self.lcd_parallel_latch(bcm);
            }
        }
    }

    /// Falling edge of E on a GPIO wired to a parallel HD44780 LCD: latch what is on RS / D0..D7 into the display.
    fn lcd_parallel_latch(&mut self, bcm: u8) {
        let Some(ev) = self.eval.as_ref() else { return };
        let Some(pi) = self.circuit.pi() else { return };
        let pin_net = ev.nets.net(pi, &format!("GPIO{bcm}"));
        let mut jobs: Vec<(String, usize, usize, bool, Option<u8>, u8, bool, bool)> = vec![];
        for c in self.circuit.components.values().filter(|c| matches!(c.ty.as_str(), "lcd1602_parallel" | "lcd2004_parallel")) {
            if ev.nets.net(&c.id, "e") != pin_net || ev.sol.v(&ev.nets.net(&c.id, "vdd")) - ev.sol.v(&ev.nets.net(&c.id, "vss")) < 2.5 {
                continue;
            }
            let hi = |p: &str| ev.sol.v(&ev.nets.net(&c.id, p)) > 2.0;
            let eight = ev.nets.members.get(&ev.nets.net(&c.id, "d0")).map(|m| m.len() > 1).unwrap_or(false);
            let nib = |a: usize| (0..4).fold(0u8, |acc, i| acc | (hi(&format!("d{}", a + i)) as u8) << i);
            let (cols, rows) = if c.ty == "lcd2004_parallel" { (20, 4) } else { (16, 2) };
            let bl = ev.sol.v(&ev.nets.net(&c.id, "a")) - ev.sol.v(&ev.nets.net(&c.id, "k")) > 2.0;
            jobs.push((c.id.clone(), cols, rows, hi("rs"), if eight { Some(nib(0) | nib(4) << 4) } else { None }, nib(4), bl, eight));
        }
        for (id, cols, rows, rs, byte, nib, bl, _eight) in jobs {
            let lcd = self.i2c.lcds.entry(id).or_insert_with(|| crate::i2c::Lcd::new(cols, rows));
            match byte {
                Some(b) => lcd.exec(rs, b),
                None => {
                    let b = (nib << 4) | rs as u8 | if bl { 0x08 } else { 0 };
                    lcd.write(&[b | 0x04, b]);
                }
            }
            lcd.backlight = bl;
            if byte.is_some() {
                lcd.four = true;
            }
        }
    }

    pub fn hw_pwm(&mut self, bcm: u8, duty: f64, freq: f64, hw: bool) {
        let st = self.pins.entry(bcm).or_insert_with(|| PinState::default_for(bcm));
        st.out = true;
        st.duty = Some(duty.clamp(0.0, 1.0));
        st.freq = freq;
        st.hw = hw;
        self.pwm_seen.insert(bcm);
        if hw && !pins::port_info(&format!("GPIO{bcm}")).map(|i| i.hw_pwm).unwrap_or(false) {
            let pi = self.circuit.pi().unwrap_or("").to_string();
            let mut p = problems::problem("pwm_not_hardware", Sev::Warning, format!("GPIO{bcm} has no hardware PWM; only GPIO12, 13, 18 and 19 do."), "Software PWM is fine for LEDs, but can jitter for servos. Use a hardware PWM pin for precise pulses.", "concepts/pwm", vec![(pi, format!("GPIO{bcm}"))], None);
            p.runtime = true;
            p.id = format!("pwm_not_hardware:{bcm}");
            self.put_runtime(p.id.clone(), p);
        }
        self.resolve();
    }

    pub fn hw_read(&mut self, bcm: u8) -> bool {
        match self.eval.as_ref().and_then(|e| e.pins.get(&bcm)) {
            Some(p) => p.read,
            None => false,
        }
    }

    pub fn hw_close(&mut self, bcm: u8) {
        self.pins.remove(&bcm);
        self.claimed.remove(&bcm);
        self.resolve();
    }

    pub fn hw_distance(&mut self, trig: u8, echo: u8) -> Option<f64> {
        let pi = self.circuit.pi()?.to_string();
        let nets = Nets::new(&self.circuit);
        let tn = nets.net(&pi, &format!("GPIO{trig}"));
        let en = nets.net(&pi, &format!("GPIO{echo}"));
        let _ = en;
        // find an HC-SR04 whose trig is wired (directly or through a resistor) to the trigger pin
        for (cid, c) in &self.circuit.components {
            if c.ty != "hcsr04" {
                continue;
            }
            let ok_trig = nets.net(cid, "trig") == tn;
            if !ok_trig {
                continue;
            }
            let ev = self.eval.as_ref()?;
            let vcc = ev.sol.v(&nets.net(cid, "vcc"));
            if vcc < 4.5 {
                return None;
            }
            let d = self.comp_state.get(cid).and_then(|s| s.get("distance")).copied().unwrap_or(100.0);
            return Some(d / 100.0);
        }
        None
    }
}

/// Insert a resistor between an LED's anode and whatever was wired to it.
pub fn insert_series_resistor(c: &mut Circuit, led: &str, ohms: f64) {
    let ep = format!("{led}.anode");
    let Some(lc) = c.components.get(led).cloned() else { return };
    let mut params = serde_json::Map::new();
    params.insert("ohms".into(), serde_json::json!(ohms));
    let rid = c.add_component("resistor", lc.x - 130.0, lc.y, Some(&params), None, None);
    let Some(rid) = rid else { return };
    let mut moved = false;
    for w in c.wires.values_mut() {
        if w.a == ep {
            w.a = format!("{rid}.a");
            moved = true;
        } else if w.b == ep {
            w.b = format!("{rid}.a");
            moved = true;
        }
    }
    if moved {
        c.add_wire(&format!("{rid}.b"), &ep);
    }
}

// ============================================================================================ Hardware bridge for minipy
#[derive(Clone)]
pub struct SimHw(pub Arc<Mutex<Sim>>);

impl SimHw {
    pub fn i2c(&self, addr: u8, write: &[u8], read: usize) -> Result<Vec<u8>, ()> {
        self.lock().hw_i2c(addr, write, read)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Sim> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn to_pull(p: minipy::Pull) -> Pull {
    match p {
        minipy::Pull::None => Pull::None,
        minipy::Pull::Up => Pull::Up,
        minipy::Pull::Down => Pull::Down,
    }
}

impl minipy::Hardware for SimHw {
    fn setup(&mut self, bcm: u8, output: bool, pull: minipy::Pull, initial: Option<bool>) -> Result<(), String> {
        self.lock().hw_setup(bcm, output, to_pull(pull), initial)
    }
    fn write(&mut self, bcm: u8, high: bool) {
        self.lock().hw_write(bcm, high)
    }
    fn pwm(&mut self, bcm: u8, duty: f64, freq: f64, hw: bool) {
        self.lock().hw_pwm(bcm, duty, freq, hw)
    }
    fn read(&mut self, bcm: u8) -> bool {
        self.lock().hw_read(bcm)
    }
    fn close(&mut self, bcm: u8) {
        self.lock().hw_close(bcm)
    }
    fn now(&self) -> f64 {
        self.lock().clock.now()
    }
    fn advance(&mut self, max_dt: f64) -> bool {
        let (speed, paused, stop) = {
            let s = self.lock();
            (s.clock.speed.max(0.01), s.clock.paused, s.stop)
        };
        if stop {
            return false;
        }
        self.lock().run_pending();
        let real = if paused { 0.01 } else { (max_dt / speed).clamp(0.0, 0.01) };
        crate::platform::thread::sleep(std::time::Duration::from_secs_f64(real.max(0.0002)));
        !self.lock().stop
    }
    fn stopped(&self) -> bool {
        self.lock().stop
    }
    fn console(&mut self, text: &str, is_error: bool) {
        let mut s = self.lock();
        if let Some(last) = s.console.last_mut() {
            // (print(..., end="") in a loop must not grow one line forever: start a new one past 2000 bytes)
            if last.is_error == is_error && !last.text.ends_with('\n') && last.text.len() < 2000 {
                last.text.push_str(text);
                return;
            }
        }
        s.console.push(ConsoleLine { text: text.to_string(), is_error });
        if s.console.len() > 2000 {
            s.console.drain(..500);
        }
    }
    fn distance(&mut self, trig: u8, echo: u8) -> Option<f64> {
        self.lock().hw_distance(trig, echo)
    }
    fn i2c(&mut self, addr: u8, write: &[u8], read: usize) -> Result<Vec<u8>, ()> {
        self.lock().hw_i2c(addr, write, read)
    }
    fn w1_list(&mut self) -> Vec<String> {
        self.lock().w1_devices().into_iter().map(|d| d.0).collect()
    }
    fn w1_temp(&mut self, id: &str) -> Option<f64> {
        self.lock().w1_devices().into_iter().find(|d| d.0 == id).map(|d| d.1)
    }
    fn dht(&mut self, bcm: u8, kind: u8) -> Option<(f64, f64)> {
        self.lock().dht_read(bcm, kind)
    }
    fn pixels(&mut self, bcm: u8, rgb: &[[u8; 3]]) {
        self.lock().set_pixels(bcm, rgb);
    }
    fn trace_line(&mut self, line: u32) {
        self.lock().running_line = line;
    }
}

/// Undo steps kept (each is a copy of the circuit).
pub const HISTORY_MAX: usize = 200;

/// Hash of everything the static checks look at: part ids, types, names and settings, and the wires (not positions).
pub fn electrical_sig(c: &Circuit) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (k, v) in &c.components {
        k.hash(&mut h);
        v.ty.hash(&mut h);
        v.name.hash(&mut h);
        for (pk, pv) in &v.params {
            pk.hash(&mut h);
            pv.to_string().hash(&mut h);
        }
        0xffu8.hash(&mut h);
    }
    for w in c.wires.values() {
        w.a.hash(&mut h);
        w.b.hash(&mut h);
    }
    h.finish()
}

pub fn shared() -> Arc<Mutex<Sim>> {
    Arc::new(Mutex::new(Sim::new()))
}

pub fn _sig(c: &Circuit) -> u64 {
    circuit_sig(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn led_only() -> Sim {
        let mut s = Sim::new();
        s.edit(|c| {
            let pi = c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap_or_default();
            let led = c.add_component("led", 300.0, 0.0, None, None, None).unwrap();
            c.add_wire(&format!("{pi}.GPIO17"), &format!("{led}.anode"));
            c.add_wire(&format!("{led}.cathode"), &format!("{pi}.GND_6"));
        });
        s
    }

    #[test]
    fn problems_cache_follows_changes() {
        let mut s = led_only();
        let before = s.problems();
        assert!(before.iter().any(|p| p.code == "led_overcurrent"), "{:?}", before.iter().map(|p| &p.code).collect::<Vec<_>>());
        let rev = s.problems_rev();
        // moving a part changes nothing electrical: same list, static checks not re-run
        s.edit_live(|c| c.components.values_mut().for_each(|p| p.x += 20.0));
        assert_eq!(s.problems(), before);
        assert_eq!(s.problems_rev(), rev);
        // a runtime problem shows up at once
        s.hw_pwm(5, 0.5, 100.0, true);
        assert!(s.problems().iter().any(|p| p.code == "pwm_not_hardware"));
        let (e, w) = s.problem_counts();
        assert_eq!(e + w, s.problems().len());
        // fixing the circuit clears the static problem
        let fix = s.problems().into_iter().find_map(|p| p.fix).unwrap();
        s.apply_fix(&fix);
        assert!(!s.problems().iter().any(|p| p.code == "led_overcurrent"));
        s.reset_run_state();
        assert!(!s.problems().iter().any(|p| p.code == "pwm_not_hardware"));
    }

    #[test]
    fn noop_checkpoints_are_not_undo_steps() {
        let mut s = led_only();
        s.checkpoint();
        let n = s.history.len();
        s.checkpoint();
        s.checkpoint();
        assert_eq!(s.history.len(), n);
        for i in 0..(HISTORY_MAX + 50) {
            s.edit(|c| c.counters.insert("x".into(), i as u32));
        }
        assert_eq!(s.history.len(), HISTORY_MAX);
    }

    #[test]
    fn clock_rejects_bad_speed_and_step() {
        let mut c = Clock::new();
        c.set_paused(true);
        c.set_speed(f64::NAN);
        assert_eq!(c.speed, 1.0);
        c.set_speed(-3.0);
        assert_eq!(c.speed, 0.0);
        let t = c.now();
        c.step(f64::NAN);
        c.step(-1.0);
        assert_eq!(c.now(), t);
        c.step(0.5);
        assert!((c.now() - t - 0.5).abs() < 1e-12);
    }

    #[test]
    fn pending_actions_with_nan_time_do_not_panic() {
        let mut s = led_only();
        s.pending.push(Pending { at: f64::NAN, comp: "x".into(), key: "k", val: 1.0 });
        s.pending.push(Pending { at: -1.0, comp: "x".into(), key: "k", val: 1.0 });
        s.run_pending();
    }
}
