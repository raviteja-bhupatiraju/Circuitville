//! Evaluate the circuit electrically given GPIO pin states -> voltages, currents, live state.
//!
//! Parts may depend on voltages (relay coils, transistor bases) or keep memory (shift register), so the evaluation
//! *settles*: it re-solves until the parts' electrical decisions stop changing (max 6 passes).  PWM pins are averaged over
//! the 2^k high/low phase combinations, so brightness follows the mean current.

use crate::catalog;
use crate::model::Circuit;
use crate::netlist::Nets;
use crate::parts::{self, Ctx, Event, Live, PinView, State, World};
use crate::pins::{self, PinKind};
use crate::sim::{PinState, Pull};
use crate::solver::*;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const RAIL_R: f64 = 0.01;

#[derive(Clone, Debug, Default)]
pub struct PinEval {
    pub st: PinState,
    pub v: f64,
    pub current_ma: f64,
    pub floating: bool,
    pub read: bool,
    pub net: String,
    pub over: bool,
}

pub struct Eval {
    pub nets: Nets,
    pub sol: Solution,
    pub comps: HashMap<String, Live>,
    pub pins: BTreeMap<u8, PinEval>,
    pub events: Vec<(String, Event)>,
    pub has_pi: bool,
}

#[derive(Default)]
pub struct Memo {
    pub sig: u64,
    pub sols: HashMap<Vec<bool>, Solution>,
}

pub fn circuit_sig(c: &Circuit) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (k, v) in &c.components {
        k.hash(&mut h);
        v.ty.hash(&mut h);
    }
    for w in c.wires.values() {
        w.a.hash(&mut h);
        w.b.hash(&mut h);
    }
    h.finish()
}

pub fn evaluate(
    circuit: &Circuit,
    comp_state: &mut HashMap<String, State>,
    pin_states: &BTreeMap<u8, PinState>,
    nets: Nets,
    static_: bool,
    dt: f64,
    memo: &mut Memo,
) -> Eval {
    let pi_id: Option<String> = circuit.pi().map(|s| s.to_string());
    let mut ground: BTreeSet<String> = BTreeSet::new();
    let mut base_sources: Vec<Source> = vec![];
    let mut rails: HashMap<String, f64> = HashMap::new();
    let mut pwm_pins: Vec<(u8, String, f64)> = vec![];
    let mut pin_net: BTreeMap<u8, String> = BTreeMap::new();
    let mut merged: BTreeMap<u8, PinState> = BTreeMap::new();

    if let Some(pi) = &pi_id {
        let mut seen_rail = BTreeSet::new();
        for p in pins::pins() {
            let n = nets.net(pi, &p.port);
            match p.kind {
                PinKind::Gnd => {
                    ground.insert(n.clone());
                    rails.insert(n, 0.0);
                }
                PinKind::V3 | PinKind::V5 => {
                    let v = if p.kind == PinKind::V3 { 3.3 } else { 5.0 };
                    rails.insert(n.clone(), v);
                    if seen_rail.insert(n.clone()) {
                        base_sources.push(Source { key: format!("rail:{}:{}", if p.kind == PinKind::V3 { "3v3" } else { "5v" }, n), node: n, volts: v, ohms: RAIL_R });
                    }
                }
                PinKind::Gpio => {}
            }
        }
        for p in pins::pins() {
            let Some(b) = p.bcm else { continue };
            let n = nets.net(pi, &p.port);
            pin_net.insert(b, n.clone());
            let st = pin_states.get(&b).cloned().unwrap_or_else(|| PinState::default_for(b));
            merged.insert(b, st.clone());
            if st.damaged {
                continue;
            }
            if st.out {
                match st.duty {
                    Some(d) if d > 0.0 && d < 1.0 => pwm_pins.push((b, n, d)),
                    d => {
                        let hi = d == Some(1.0) || (d.is_none() && st.level);
                        base_sources.push(Source { key: format!("pin{b}"), node: n, volts: if hi { 3.3 } else { 0.0 }, ohms: pins::R_OUT });
                    }
                }
            } else {
                let pull = if p.fixed_pullup { Pull::Up } else { st.pull };
                match pull {
                    Pull::Up => base_sources.push(Source { key: format!("pin{b}"), node: n, volts: 3.3, ohms: if p.fixed_pullup { pins::R_PULL_FIXED } else { pins::R_PULL } }),
                    Pull::Down => base_sources.push(Source { key: format!("pin{b}"), node: n, volts: 0.0, ohms: pins::R_PULL }),
                    Pull::None => {}
                }
            }
        }
    }

    // Circuits without a Pi: 0 V is the minus terminal of the first voltage source.
    if pi_id.is_none() && ground.is_empty() {
        for (cid, c) in &circuit.components {
            if c.ty == "battery" {
                let n = nets.net(cid, "minus");
                ground.insert(n.clone());
                rails.insert(n, 0.0);
                break;
            }
        }
    }

    // A battery whose minus side is ground makes its plus net a supply rail (powers ICs and sensors without a Pi).
    for (cid, c) in &circuit.components {
        if c.ty == "battery" && ground.contains(&nets.net(cid, "minus")) {
            let v = crate::model::param_f(&c.params, "volts");
            rails.entry(nets.net(cid, "plus")).or_insert(v);
        }
    }

    let pin_views: BTreeMap<u8, PinView> = merged
        .iter()
        .map(|(b, s)| (*b, PinView { bcm: *b, out: s.out, pull: Some(s.pull), level: s.level, duty: s.duty, freq: s.freq, damaged: s.damaged }))
        .collect();
    let world = World { circuit, nets: &nets, rails, pins: pin_views, pin_net: pin_net.clone() };

    pwm_pins.truncate(5);
    let sig = circuit_sig(circuit);
    if memo.sig != sig {
        memo.sig = sig;
        memo.sols.clear();
    }
    let mut prevs: HashMap<Vec<bool>, Solution> = std::mem::take(&mut memo.sols);
    let usage = Cell::new(false);
    let mut all_events: Vec<(String, Event)> = vec![];
    let mut sig_els: Option<Vec<Vec<Elem>>> = None;
    let mut comps_live: HashMap<String, Live> = HashMap::new();
    let mut final_sol = Solution::default();
    let mut elements_last: Vec<Elem> = vec![];
    let mut drives_last: Vec<Elem> = vec![];

    for _pass in 0..6 {
        let mut acc: Option<Solution> = None;
        let mut peaks: HashMap<String, f64> = HashMap::new();
        let mut new_prevs: HashMap<Vec<bool>, Solution> = HashMap::new();
        let mut sigs: Vec<Vec<Elem>> = vec![];
        let ncombo = 1usize << pwm_pins.len();
        for ci in 0..ncombo {
            // combo bit k set => pin k HIGH; iterate HIGH-first like the original
            let combo: Vec<bool> = (0..pwm_pins.len()).map(|k| (ci >> k) & 1 == 0).collect();
            let mut w = 1.0;
            let mut extra = vec![];
            for ((b, n, d), hi) in pwm_pins.iter().zip(&combo) {
                w *= if *hi { *d } else { 1.0 - d };
                extra.push(Source { key: format!("pin{b}"), node: n.clone(), volts: if *hi { 3.3 } else { 0.0 }, ohms: pins::R_OUT });
            }
            if w <= 0.0 {
                continue;
            }
            let pv = prevs.get(&combo);
            let mut els: Vec<Elem> = vec![];
            let mut drv: Vec<Elem> = vec![];
            for (cid, c) in &circuit.components {
                if c.ty == "rpi" {
                    continue;
                }
                let Some(def) = catalog::part(&c.ty) else { continue };
                let st = comp_state.entry(cid.clone()).or_default();
                let mut ctx = Ctx { id: cid, comp: c, def, w: &world, state: st, prev: pv, static_, dt, usage: &usage };
                for e in parts::elements(&mut ctx) {
                    if matches!(e, Elem::Drive { .. }) {
                        drv.push(e)
                    } else {
                        els.push(e)
                    }
                }
            }
            let mut sigv = els.clone();
            sigv.extend(drv.iter().cloned());
            sigs.push(sigv);
            let mut srcs = base_sources.clone();
            for d in &drv {
                if let Elem::Drive { key, net, volts, ohms } = d {
                    srcs.push(Source { key: key.clone(), node: net.clone(), volts: *volts, ohms: *ohms });
                }
            }
            srcs.extend(extra);
            let s_ = solve(&els, &srcs, &ground);
            for (k, v) in &s_.currents {
                let e = peaks.entry(k.clone()).or_insert(*v);
                if v.abs() > e.abs() {
                    *e = *v;
                }
            }
            match acc.as_mut() {
                None => {
                    acc = Some(Solution {
                        volts: s_.volts.iter().map(|(k, v)| (k.clone(), w * v)).collect(),
                        currents: s_.currents.iter().map(|(k, v)| (k.clone(), w * v)).collect(),
                        converged: s_.converged,
                        peaks: HashMap::new(),
                    });
                }
                Some(a) => {
                    for (k, v) in &s_.volts {
                        *a.volts.entry(k.clone()).or_insert(0.0) += w * v;
                    }
                    for (k, v) in &s_.currents {
                        *a.currents.entry(k.clone()).or_insert(0.0) += w * v;
                    }
                    a.converged &= s_.converged;
                }
            }
            new_prevs.insert(combo, s_);
            elements_last = els;
            drives_last = drv;
        }
        let mut acc = acc.unwrap_or_default();
        acc.peaks = if pwm_pins.is_empty() { HashMap::new() } else { peaks };
        // live state (parts may update their own memory here, e.g. clocked logic) -- re-settle if they did
        let mut dirty = false;
        comps_live.clear();
        for (cid, c) in &circuit.components {
            if c.ty == "rpi" {
                continue;
            }
            let Some(def) = catalog::part(&c.ty) else { continue };
            let st = comp_state.entry(cid.clone()).or_default();
            let mut ctx = Ctx { id: cid, comp: c, def, w: &world, state: st, prev: Some(&acc), static_, dt, usage: &usage };
            let mut live = parts::live(&mut ctx, &acc);
            live.vals.entry("current_ma").or_insert(parts::V::F(live.current_ma.abs()));
            for evt in &live.events {
                if !all_events.iter().any(|(c2, e)| c2 == cid && e.code == evt.code) {
                    all_events.push((cid.clone(), evt.clone()));
                }
            }
            comps_live.insert(cid.clone(), live);
            if ctx.state.remove("_dirty").is_some() {
                dirty = true;
            }
        }
        let same = sig_els.as_ref() == Some(&sigs);
        prevs = new_prevs;
        final_sol = acc;
        if !dirty && (same || !usage.get()) {
            break;
        }
        sig_els = Some(sigs);
    }
    memo.sols = prevs;

    // reachability of driven nets (floating-input detection)
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in &elements_last {
        let (a, b) = match e {
            Elem::R { n1, n2, .. } | Elem::Led { n1, n2, .. } | Elem::Switch { n1, n2, .. } | Elem::VSrc { n1, n2, .. } | Elem::Cap { n1, n2, .. } | Elem::Ind { n1, n2, .. } => (n1.as_str(), n2.as_str()),
            Elem::Drive { .. } => continue,
        };
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    let mut reach: BTreeSet<&str> = BTreeSet::new();
    let mut stack: Vec<&str> = vec![];
    for g in &ground {
        stack.push(g);
    }
    for s in &base_sources {
        if !s.key.starts_with("pin") {
            stack.push(&s.node);
        }
    }
    for d in &drives_last {
        if let Elem::Drive { net, .. } = d {
            stack.push(net);
        }
    }
    while let Some(x) = stack.pop() {
        if !reach.insert(x) {
            continue;
        }
        for y in adj.get(x).into_iter().flatten() {
            stack.push(y);
        }
    }
    let mut pins_eval = BTreeMap::new();
    for (b, n) in &pin_net {
        let st = merged[b].clone();
        let info = pins::port_info(&format!("GPIO{b}")).unwrap();
        let v = final_sol.v(n);
        let i = final_sol.current(&format!("pin{b}"));
        let floating = !st.out && st.pull == Pull::None && !info.fixed_pullup && !reach.contains(n.as_str());
        pins_eval.insert(*b, PinEval { st, v, current_ma: i * 1000.0, floating, read: v > pins::V_IH, net: n.clone(), over: v > 3.6 });
    }
    drop(world);
    Eval { nets, sol: final_sol, comps: comps_live, pins: pins_eval, events: all_events, has_pi: pi_id.is_some() }
}
