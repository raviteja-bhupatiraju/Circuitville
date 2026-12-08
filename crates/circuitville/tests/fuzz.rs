//! Random circuits must never panic, hang or produce NaN voltages, whatever is wired to whatever.
use circuitville::sim::Sim;
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn endpoints(s: &Sim) -> Vec<String> {
    let mut v = vec![];
    for c in s.circuit.components.values() {
        if c.ty == "rpi" {
            for p in circuitville::pins::pins() {
                v.push(format!("{}.{}", c.id, p.port));
            }
        } else if let Some(d) = circuitville::catalog::part(&c.ty) {
            for p in &d.ports {
                v.push(format!("{}.{}", c.id, p.name));
            }
        }
    }
    v
}

#[test]
fn random_circuits_never_panic_or_go_nan() {
    let types: Vec<String> = circuitville::catalog::catalog().parts.keys().cloned().collect();
    let mut rng = Rng(std::env::var("FUZZ_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x9E3779B97F4A7C15));
    let start = Instant::now();
    let rounds: usize = std::env::var("FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    for round in 0..rounds {
        let mut s = Sim::new();
        let n = 2 + rng.below(9);
        s.edit(|c| {
            if rng.below(2) == 0 {
                c.add_component("rpi", 0.0, 0.0, None, None, None);
            }
            c.add_component("battery", 0.0, 400.0, None, None, None);
            for i in 0..n {
                let ty = &types[rng.below(types.len())];
                c.add_component(ty, 400.0 + 120.0 * i as f32, 100.0 * (i % 3) as f32, None, None, None);
            }
        });
        let eps = endpoints(&s);
        s.edit(|c| {
            for _ in 0..(n * 2 + rng.below(12)) {
                let (a, b) = (&eps[rng.below(eps.len())], &eps[rng.below(eps.len())]);
                if a != b {
                    c.add_wire(a, b);
                }
            }
        });
        // poke some controls at random, then let time pass
        let ids: Vec<String> = s.circuit.components.keys().cloned().collect();
        for id in &ids {
            for key in ["pressed", "closed", "light", "temperature", "position", "distance"] {
                if rng.below(3) == 0 {
                    let v = (rng.below(101)) as f64;
                    s.set_state(id, key, v);
                }
            }
        }
        for _ in 0..4 {
            s.tick();
        }
        // random edits and undo must stay consistent
        s.edit(|c| {
            if let Some(id) = c.components.keys().nth(rng.below(c.components.len().max(1))).cloned() {
                c.remove_component(&id);
            }
        });
        s.undo();
        s.redo();
        s.resolve();
        if let Some(ev) = &s.eval {
            for (net, v) in &ev.sol.volts {
                assert!(v.is_finite(), "round {round}: net {net} is {v}");
            }
        }
        let _ = s.problems();
        assert!(start.elapsed().as_secs() < 150, "fuzz is far too slow: round {round}");
    }
}
