//! Small DC nodal solver (modified-nodal style, damped Newton for diodes). Dense Gaussian elimination: circuits are tiny.

use std::collections::{BTreeSet, HashMap};

pub const GMIN: f64 = 1e-12;
pub const VT: f64 = 0.02585;
pub const DT_MIN: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
pub enum Elem {
    R { key: String, n1: String, n2: String, ohms: f64 },
    /// Diode with series resistance: current n1 (anode) -> n2 (cathode).
    Led { key: String, n1: String, n2: String, vf: f64, rs: f64, n: f64, i_ref: f64 },
    Switch { key: String, n1: String, n2: String, closed: bool },
    /// Floating voltage source with internal resistance: V(n1) - V(n2) = volts - i*ohms.
    VSrc { key: String, n1: String, n2: String, volts: f64, ohms: f64 },
    /// Backward-Euler capacitor companion model.
    Cap { key: String, n1: String, n2: String, farads: f64, v0: f64, dt: f64 },
    /// Backward-Euler inductor companion model.
    Ind { key: String, n1: String, n2: String, henries: f64, i0: f64, dt: f64 },
    /// Pulls `net` toward `volts` through `ohms` (sensor outputs, logic outputs).
    Drive { key: String, net: String, volts: f64, ohms: f64 },
}

pub fn r(key: impl Into<String>, n1: impl Into<String>, n2: impl Into<String>, ohms: f64) -> Elem {
    Elem::R { key: key.into(), n1: n1.into(), n2: n2.into(), ohms }
}
pub fn led(key: impl Into<String>, n1: impl Into<String>, n2: impl Into<String>, vf: f64) -> Elem {
    Elem::Led { key: key.into(), n1: n1.into(), n2: n2.into(), vf, rs: 5.0, n: 2.0, i_ref: 0.020 }
}
pub fn diode(key: impl Into<String>, n1: impl Into<String>, n2: impl Into<String>, vf: f64, rs: f64, n: f64, i_ref: f64) -> Elem {
    Elem::Led { key: key.into(), n1: n1.into(), n2: n2.into(), vf, rs, n, i_ref }
}
pub fn sw(key: impl Into<String>, n1: impl Into<String>, n2: impl Into<String>, closed: bool) -> Elem {
    Elem::Switch { key: key.into(), n1: n1.into(), n2: n2.into(), closed }
}
pub fn drive(key: impl Into<String>, net: impl Into<String>, volts: f64, ohms: f64) -> Elem {
    Elem::Drive { key: key.into(), net: net.into(), volts, ohms }
}

#[derive(Clone, Debug)]
pub struct Source {
    pub key: String,
    pub node: String,
    pub volts: f64,
    pub ohms: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Solution {
    pub volts: HashMap<String, f64>,
    /// element key -> amps (n1->n2) / source -> amps out of the source
    pub currents: HashMap<String, f64>,
    pub converged: bool,
    pub peaks: HashMap<String, f64>,
}

impl Solution {
    pub fn v(&self, net: &str) -> f64 {
        self.volts.get(net).copied().unwrap_or(0.0)
    }
    pub fn current(&self, key: &str) -> f64 {
        self.currents.get(key).copied().unwrap_or(0.0)
    }
    pub fn peak(&self, key: &str) -> f64 {
        self.peaks.get(key).copied().unwrap_or_else(|| self.current(key))
    }
}

/// A resistance the solver can use: NaN (a broken value) is an open circuit, zero / negative is a near-short, infinity is clamped.
pub fn safe_ohms(o: f64) -> f64 {
    if o.is_nan() { 1e12 } else { o.clamp(1e-6, 1e15) }
}

fn safe_val(x: f64, lim: f64) -> f64 {
    if x.is_finite() { x.clamp(-lim, lim) } else { 0.0 }
}

/// Current and small-signal conductance of a diode + series resistance at terminal voltage `v`.
pub fn led_iv(v: f64, vf: f64, rs: f64, n: f64, i_ref: f64) -> (f64, f64) {
    // out-of-range part values (a 0 Ω series resistance, n = 0, NaN...) must not poison the whole solution
    let vf = if vf.is_finite() { vf.clamp(0.05, 50.0) } else { 2.0 };
    let rs = if rs.is_finite() { rs.clamp(1e-3, 1e9) } else { 5.0 };
    let n = if n.is_finite() { n.clamp(0.1, 50.0) } else { 2.0 };
    let i_ref = if i_ref.is_finite() { i_ref.clamp(1e-9, 1e3) } else { 0.020 };
    if !(v > 0.0) {
        return (0.0, GMIN);
    }
    let v = v.min(1e6);
    let is_ = (i_ref / ((vf / (n * VT)).exp() - 1.0)).max(1e-300);
    let (mut lo, mut hi) = (0.0f64, v / rs);
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        let f = n * VT * (mid / is_ + 1.0).ln() + mid * rs - v;
        if f > 0.0 {
            hi = mid
        } else {
            lo = mid
        }
    }
    let i = 0.5 * (lo + hi);
    let g = 1.0 / (n * VT / (i + is_) + rs);
    if !(i.is_finite() && g.is_finite()) {
        return (0.0, GMIN);
    }
    (i, g.max(GMIN))
}

fn switch_ohms(closed: bool) -> f64 {
    if closed { 0.05 } else { 1e9 }
}
fn cap_g(farads: f64, dt: f64) -> f64 {
    let f = if farads.is_finite() { farads.clamp(0.0, 1e6) } else { 0.0 };
    f / if dt.is_finite() { dt.max(DT_MIN) } else { DT_MIN }
}
fn ind_g(henries: f64, dt: f64) -> f64 {
    let h = if henries.is_finite() { henries.clamp(1e-12, 1e6) } else { 1.0 };
    (if dt.is_finite() { dt.max(DT_MIN) } else { DT_MIN }) / h
}

fn fill_currents(sol: &mut Solution, elements: &[Elem], sources: &[Source]) {
    for e in elements {
        match e {
            Elem::R { key, n1, n2, ohms } => {
                sol.currents.insert(key.clone(), (sol.v(n1) - sol.v(n2)) / safe_ohms(*ohms));
            }
            Elem::Switch { key, n1, n2, closed } => {
                sol.currents.insert(key.clone(), (sol.v(n1) - sol.v(n2)) / switch_ohms(*closed));
            }
            Elem::Led { key, n1, n2, vf, rs, n, i_ref } => {
                sol.currents.insert(key.clone(), led_iv(sol.v(n1) - sol.v(n2), *vf, *rs, *n, *i_ref).0);
            }
            Elem::VSrc { key, n1, n2, volts, ohms } => {
                sol.currents.insert(key.clone(), (safe_val(*volts, 1e6) - (sol.v(n1) - sol.v(n2))) / safe_ohms(*ohms));
            }
            Elem::Cap { key, n1, n2, farads, v0, dt } => {
                sol.currents.insert(key.clone(), cap_g(*farads, *dt) * ((sol.v(n1) - sol.v(n2)) - safe_val(*v0, 1e6)));
            }
            Elem::Ind { key, n1, n2, henries, i0, dt } => {
                sol.currents.insert(key.clone(), safe_val(*i0, 1e6) + ind_g(*henries, *dt) * (sol.v(n1) - sol.v(n2)));
            }
            Elem::Drive { .. } => {}
        }
    }
    for s in sources {
        sol.currents.insert(s.key.clone(), (safe_val(s.volts, 1e6) - sol.v(&s.node)) / safe_ohms(s.ohms));
    }
    // nothing non-finite ever reaches the UI
    for v in sol.currents.values_mut() {
        if !v.is_finite() {
            *v = 0.0;
        }
    }
}

/// Solve A x = b in place (partial pivoting) for a row-major n×n matrix. Returns None when singular or not finite.
fn gauss(a: &mut [f64], b: &mut [f64]) -> Option<Vec<f64>> {
    let n = b.len();
    debug_assert_eq!(a.len(), n * n);
    for col in 0..n {
        let mut piv = col;
        for row in col + 1..n {
            if a[row * n + col].abs() > a[piv * n + col].abs() {
                piv = row;
            }
        }
        let pv = a[piv * n + col];
        if !(pv.abs() >= 1e-30) {
            return None; // singular, or NaN
        }
        if piv != col {
            for k in 0..n {
                a.swap(col * n + k, piv * n + k);
            }
            b.swap(col, piv);
        }
        let d = a[col * n + col];
        let (top, rest) = a.split_at_mut((col + 1) * n);
        let pivot_row = &top[col * n..];
        for (ri, row) in rest.chunks_exact_mut(n).enumerate() {
            let f = row[col] / d;
            if f != 0.0 {
                for k in col..n {
                    row[k] -= f * pivot_row[k];
                }
                b[col + 1 + ri] -= f * b[col];
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[i * n + k] * x[k];
        }
        x[i] = s / a[i * n + i];
    }
    if x.iter().all(|v| v.is_finite()) { Some(x) } else { None }
}

pub fn solve(elements: &[Elem], sources: &[Source], ground: &BTreeSet<String>) -> Solution {
    let mut all: BTreeSet<&str> = ground.iter().map(|s| s.as_str()).collect();
    for e in elements {
        match e {
            Elem::R { n1, n2, .. } | Elem::Led { n1, n2, .. } | Elem::Switch { n1, n2, .. } | Elem::VSrc { n1, n2, .. } | Elem::Cap { n1, n2, .. } | Elem::Ind { n1, n2, .. } => {
                all.insert(n1);
                all.insert(n2);
            }
            Elem::Drive { net, .. } => {
                all.insert(net);
            }
        }
    }
    for s in sources {
        all.insert(&s.node);
    }
    let idx: HashMap<&str, usize> = all.iter().filter(|n| !ground.contains(**n)).enumerate().map(|(i, n)| (*n, i)).collect();
    let nn = idx.len();
    let mut sol = Solution { converged: true, ..Default::default() };
    if nn == 0 {
        for n in &all {
            sol.volts.insert(n.to_string(), 0.0);
        }
        fill_currents(&mut sol, elements, sources);
        return sol;
    }
    let ix = |n: &str| idx.get(n).copied();
    // The linear part (resistors, switches, sources, companion models) is the same in every Newton step: stamp it once.
    let mut g0 = vec![0.0f64; nn * nn];
    let mut cur0 = vec![0.0f64; nn];
    for i in 0..nn {
        g0[i * nn + i] = GMIN;
    }
    fn stamp(g: &mut [f64], nn: usize, a: Option<usize>, b: Option<usize>, gv: f64) {
        if let Some(a) = a {
            g[a * nn + a] += gv;
        }
        if let Some(b) = b {
            g[b * nn + b] += gv;
        }
        if let (Some(a), Some(b)) = (a, b) {
            g[a * nn + b] -= gv;
            g[b * nn + a] -= gv;
        }
    }
    fn inject(cur: &mut [f64], n: Option<usize>, i: f64) {
        if let Some(a) = n {
            cur[a] += i;
        }
    }
    // diodes: (anode index, cathode index, vf, rs, n, i_ref)
    let mut diodes: Vec<(Option<usize>, Option<usize>, f64, f64, f64, f64)> = vec![];
    for e in elements {
        match e {
            Elem::R { n1, n2, ohms, .. } => stamp(&mut g0, nn, ix(n1), ix(n2), 1.0 / safe_ohms(*ohms)),
            Elem::Switch { n1, n2, closed, .. } => stamp(&mut g0, nn, ix(n1), ix(n2), 1.0 / switch_ohms(*closed)),
            Elem::Led { n1, n2, vf, rs, n, i_ref, .. } => diodes.push((ix(n1), ix(n2), *vf, *rs, *n, *i_ref)),
            Elem::VSrc { n1, n2, volts, ohms, .. } => {
                let gv = 1.0 / safe_ohms(*ohms);
                let v = safe_val(*volts, 1e6);
                stamp(&mut g0, nn, ix(n1), ix(n2), gv);
                inject(&mut cur0, ix(n1), v * gv);
                inject(&mut cur0, ix(n2), -v * gv);
            }
            Elem::Cap { n1, n2, farads, v0, dt, .. } => {
                let gv = cap_g(*farads, *dt);
                let v0 = safe_val(*v0, 1e6);
                stamp(&mut g0, nn, ix(n1), ix(n2), gv);
                inject(&mut cur0, ix(n1), gv * v0);
                inject(&mut cur0, ix(n2), -gv * v0);
            }
            Elem::Ind { n1, n2, henries, i0, dt, .. } => {
                let i0 = safe_val(*i0, 1e6);
                stamp(&mut g0, nn, ix(n1), ix(n2), ind_g(*henries, *dt));
                inject(&mut cur0, ix(n1), -i0);
                inject(&mut cur0, ix(n2), i0);
            }
            Elem::Drive { .. } => {}
        }
    }
    for s in sources {
        if let Some(a) = ix(&s.node) {
            let gv = 1.0 / safe_ohms(s.ohms);
            g0[a * nn + a] += gv;
            cur0[a] += safe_val(s.volts, 1e6) * gv;
        }
    }
    let has_led = !diodes.is_empty();
    let vn = |n: Option<usize>, v: &[f64]| n.map(|i| v[i]).unwrap_or(0.0);
    let mut v = vec![0.0f64; nn];
    let mut g = vec![0.0f64; nn * nn];
    let mut cur = vec![0.0f64; nn];
    for it in 1..120 {
        g.copy_from_slice(&g0);
        cur.copy_from_slice(&cur0);
        for &(a, b, vf, rs, n, i_ref) in &diodes {
            let vd = vn(a, &v) - vn(b, &v);
            let (i, gd) = led_iv(vd, vf, rs, n, i_ref);
            stamp(&mut g, nn, a, b, gd);
            let ieq = i - gd * vd;
            inject(&mut cur, a, -ieq);
            inject(&mut cur, b, ieq);
        }
        let Some(vnew) = gauss(&mut g, &mut cur) else {
            sol.converged = false;
            break;
        };
        let mut mx = 0.0f64;
        let mut step: Vec<f64> = vnew.iter().zip(&v).map(|(a, b)| a - b).collect();
        for s in &step {
            mx = mx.max(s.abs());
        }
        if mx > 0.4 && has_led {
            for s in step.iter_mut() {
                *s *= 0.4 / mx;
            }
        }
        for (vi, s) in v.iter_mut().zip(&step) {
            *vi += s;
        }
        if mx < 1e-9 || (!has_led && it >= 1) {
            break;
        }
        if it == 119 {
            sol.converged = false;
        }
    }
    for n in &all {
        let x = ix(n).map(|i| v[i]).unwrap_or(0.0);
        sol.volts.insert(n.to_string(), if x.is_finite() { x } else { 0.0 });
    }
    fill_currents(&mut sol, elements, sources);
    sol
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gnd() -> BTreeSet<String> {
        BTreeSet::from(["0".to_string()])
    }

    #[test]
    fn divider() {
        let els = vec![r("r1", "a", "b", 1000.0), r("r2", "b", "0", 1000.0)];
        let src = vec![Source { key: "s".into(), node: "a".into(), volts: 3.3, ohms: 0.01 }];
        let s = solve(&els, &src, &gnd());
        assert!(s.converged);
        assert!((s.v("b") - 1.65).abs() < 1e-3, "{}", s.v("b"));
    }

    #[test]
    fn led_with_resistor_converges() {
        let els = vec![r("r1", "a", "b", 330.0), led("d1", "b", "0", 2.0)];
        let src = vec![Source { key: "s".into(), node: "a".into(), volts: 3.3, ohms: 50.0 }];
        let s = solve(&els, &src, &gnd());
        assert!(s.converged);
        let i = s.current("d1");
        assert!(i > 0.002 && i < 0.004, "{i}");
    }

    /// Broken part values (zero / NaN / infinite) must never put NaN or infinity into the solution.
    #[test]
    fn bad_values_stay_finite() {
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e308] {
            let els = vec![
                r("r1", "a", "b", bad),
                Elem::Led { key: "d1".into(), n1: "b".into(), n2: "0".into(), vf: bad, rs: bad, n: bad, i_ref: bad },
                Elem::VSrc { key: "v1".into(), n1: "c".into(), n2: "0".into(), volts: bad, ohms: bad },
                Elem::Cap { key: "c1".into(), n1: "c".into(), n2: "b".into(), farads: bad, v0: bad, dt: bad },
                Elem::Ind { key: "l1".into(), n1: "c".into(), n2: "a".into(), henries: bad, i0: bad, dt: bad },
            ];
            let src = vec![Source { key: "s".into(), node: "a".into(), volts: bad, ohms: bad }];
            let s = solve(&els, &src, &gnd());
            for (k, v) in s.volts.iter().chain(s.currents.iter()) {
                assert!(v.is_finite(), "{k} = {v} with value {bad}");
            }
        }
    }
}
