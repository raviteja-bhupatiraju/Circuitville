//! Circuitville Quest: levels (see docs/QUEST_FORMAT.md), the goal-condition evaluator and scoring.

use crate::catalog::ASSETS;
use crate::model::Circuit;
use crate::parts::V;
use crate::sim::Sim;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Debug)]
pub struct World {
    pub id: String,
    #[serde(default)]
    pub order: i64,
    pub title: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub requires_stars: u32,
    #[serde(default)]
    pub story: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Goal {
    #[serde(default)]
    pub id: String,
    pub text: String,
    pub when: Value,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Hint {
    pub text: String,
    #[serde(default = "one")]
    pub cost: u32,
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Palette {
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub categories: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Start {
    #[serde(default)]
    pub circuit: Value,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default = "yes")]
    pub pi: bool,
    #[serde(default)]
    pub locked: Vec<String>,
    #[serde(default)]
    pub palette: Option<Palette>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Of {
    pub comp: String,
    pub key: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Predict {
    pub question: String,
    #[serde(default)]
    pub unit: String,
    pub of: Of,
    #[serde(default = "tol")]
    pub tolerance_pct: f64,
}

fn tol() -> f64 {
    20.0
}

#[derive(Deserialize, Clone, Debug)]
pub struct Quiz {
    pub q: String,
    pub options: Vec<String>,
    pub answer: usize,
    #[serde(default)]
    pub why: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Solution {
    #[serde(default)]
    pub circuit: Value,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub script: Vec<Value>,
    #[serde(default = "three")]
    pub seconds: f64,
    #[serde(default = "three_u")]
    pub stars: u32,
    #[serde(default)]
    pub guess: Option<f64>,
}

fn three() -> f64 {
    3.0
}
fn three_u() -> u32 {
    3
}

#[derive(Deserialize, Clone, Debug)]
pub struct TutStep {
    pub title: String,
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Level {
    pub id: String,
    pub world: String,
    #[serde(default)]
    pub order: i64,
    pub title: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub teaches: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub story: String,
    #[serde(default)]
    pub briefing: String,
    #[serde(default)]
    pub tutorial: Vec<TutStep>,
    /// one plain sentence shown when the level is won ("remember this")
    #[serde(default)]
    pub recap: String,
    #[serde(default)]
    pub quiz: Option<Quiz>,
    pub start: Start,
    pub goals: Vec<Goal>,
    #[serde(default)]
    pub stars: Vec<Goal>,
    #[serde(default)]
    pub predict: Option<Predict>,
    #[serde(default)]
    pub hints: Vec<Hint>,
    #[serde(default)]
    pub time_limit_s: f64,
    pub solution: Solution,
}

pub struct Campaign {
    pub worlds: Vec<World>,
    /// levels per world, in order
    pub levels: Vec<Vec<Level>>,
}

pub fn campaign() -> &'static Campaign {
    static C: OnceLock<Campaign> = OnceLock::new();
    C.get_or_init(|| {
        let mut worlds: Vec<(World, Vec<Level>)> = vec![];
        if let Some(root) = ASSETS.get_dir("quest") {
            for d in root.dirs() {
                let Some(w) = d.get_file(d.path().join("world.yaml")).and_then(|f| serde_yaml::from_slice::<World>(f.contents()).map_err(|e| eprintln!("quest world {:?}: {e}", d.path())).ok()) else { continue };
                let mut lv: Vec<Level> = d.files().filter(|f| f.path().extension().map(|e| e == "yaml").unwrap_or(false) && !f.path().ends_with("world.yaml")).filter_map(|f| serde_yaml::from_slice::<Level>(f.contents()).map_err(|e| eprintln!("quest level {:?}: {e}", f.path())).ok()).collect();
                lv.sort_by_key(|l| (l.order, l.id.clone()));
                worlds.push((w, lv));
            }
        }
        worlds.sort_by_key(|(w, _)| w.order);
        Campaign { worlds: worlds.iter().map(|x| x.0.clone()).collect(), levels: worlds.into_iter().map(|x| x.1).collect() }
    })
}

impl Campaign {
    pub fn find(&self, id: &str) -> Option<&Level> {
        self.levels.iter().flatten().find(|l| l.id == id)
    }
    /// The level that follows `id` in play order (next in world, else first of next world).
    pub fn next_after(&self, id: &str) -> Option<&Level> {
        for (wi, ls) in self.levels.iter().enumerate() {
            if let Some(i) = ls.iter().position(|l| l.id == id) {
                return ls.get(i + 1).or_else(|| self.levels.get(wi + 1).and_then(|n| n.first()));
            }
        }
        None
    }
    /// Levels that must be completed before `l` (explicit `requires`, else the previous level in its world).
    pub fn prerequisites(&self, l: &Level) -> Vec<String> {
        if !l.requires.is_empty() {
            return l.requires.clone();
        }
        for ls in &self.levels {
            if let Some(i) = ls.iter().position(|x| x.id == l.id) {
                return if i == 0 { vec![] } else { vec![ls[i - 1].id.clone()] };
            }
        }
        vec![]
    }
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub stars: u32,
    pub time_s: f64,
    pub parts: u32,
    pub hints_used: u32,
    pub bonus_met: Vec<bool>,
}

pub struct QuestRun {
    pub level: &'static Level,
    pub goal_done: Vec<bool>,
    pub bonus_done: Vec<bool>,
    pub hints_used: usize,
    pub guess: Option<f64>,
    pub started_sim: f64,
    pub outcome: Option<Outcome>,
    pub recorded: bool,
    pub attempts_counted: bool,
    latched: HashSet<String>,
    since: HashMap<String, f64>,
}

impl QuestRun {
    /// Load the level's start state into the simulator.
    pub fn start(level: &'static Level, sim: &mut Sim) -> QuestRun {
        sim.project = None;
        sim.step_done.clear();
        let mut c = match &level.start.circuit {
            Value::Object(_) => Circuit::from_project(&level.start.circuit),
            _ => Circuit::default(),
        };
        if crate::layout::needs_layout(&c) {
            crate::layout::tidy(&mut c);
        }
        sim.load_circuit(c);
        sim.code = level.start.code.clone().unwrap_or_else(|| crate::sim::STARTER_CODE.to_string());
        sim.locked = level.start.locked.iter().cloned().collect();
        sim.no_pi_mode = !level.start.pi;
        sim.gentle = true;
        sim.clock.reset();
        QuestRun {
            level,
            goal_done: vec![false; level.goals.len()],
            bonus_done: vec![false; level.stars.len()],
            hints_used: 0,
            guess: None,
            started_sim: sim.clock.now(),
            outcome: None,
            recorded: false,
            attempts_counted: false,
            latched: HashSet::new(),
            since: HashMap::new(),
        }
    }

    pub fn leave(sim: &mut Sim) {
        sim.locked.clear();
        sim.no_pi_mode = false;
        sim.gentle = false;
    }

    pub fn complete(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn hint_cost_so_far(&self) -> u32 {
        self.level.hints.iter().take(self.hints_used).map(|h| h.cost).sum()
    }

    /// Evaluate goals; fills `outcome` the moment every goal is met.
    pub fn update(&mut self, sim: &mut Sim) {
        if self.outcome.is_some() {
            return;
        }
        let now = sim.clock.now();
        for i in 0..self.level.goals.len() {
            let cond = self.level.goals[i].when.clone();
            let ok = self.eval(sim, &cond, true, now);
            self.goal_done[i] = ok;
        }
        let timed_out = self.level.time_limit_s > 0.0 && now - self.started_sim > self.level.time_limit_s;
        if timed_out {
            return;
        }
        if self.goal_done.iter().all(|d| *d) {
            for i in 0..self.level.stars.len() {
                let cond = self.level.stars[i].when.clone();
                self.bonus_done[i] = self.eval(sim, &cond, false, now);
            }
            let bonus = self.bonus_done.iter().filter(|b| **b).count() as u32;
            let stars = (1 + bonus.min(2)).saturating_sub(self.hint_cost_so_far()).max(1);
            let parts = sim.circuit.components.values().filter(|c| c.ty != "rpi").count() as u32;
            self.outcome = Some(Outcome { stars, time_s: now - self.started_sim, parts, hints_used: self.hints_used as u32, bonus_met: self.bonus_done.clone() });
        }
    }

    /// Evaluate a condition. `latch` = default latching for this subtree.
    pub fn eval(&mut self, sim: &mut Sim, cond: &Value, latch: bool, now: f64) -> bool {
        let key = cond.to_string();
        let obj = match cond.as_object() {
            Some(o) => o,
            None => return false,
        };
        let raw = if let Some(v) = obj.get("all").and_then(|v| v.as_array()) {
            let rs: Vec<bool> = v.iter().map(|c| self.eval(sim, c, false, now)).collect();
            rs.iter().all(|b| *b)
        } else if let Some(v) = obj.get("any").and_then(|v| v.as_array()) {
            let rs: Vec<bool> = v.iter().map(|c| self.eval(sim, c, false, now)).collect();
            rs.iter().any(|b| *b)
        } else if let Some(c) = obj.get("not") {
            !self.eval(sim, c, false, now)
        } else if let Some(c) = obj.get("now") {
            return self.eval(sim, c, false, now);
        } else if let Some(c) = obj.get("latch") {
            return self.eval(sim, c, true, now);
        } else if let Some(c) = obj.get("sustained") {
            let for_s = obj.get("for_s").and_then(|v| v.as_f64()).unwrap_or(1.0);
            let inner = self.eval(sim, c, false, now);
            if inner {
                let since = *self.since.entry(key.clone()).or_insert(now);
                now - since >= for_s
            } else {
                self.since.remove(&key);
                false
            }
        } else {
            self.leaf(sim, cond, now)
        };
        if latch {
            if raw {
                self.latched.insert(key);
            }
            raw || self.latched.contains(&cond.to_string())
        } else {
            raw
        }
    }

    fn leaf(&mut self, sim: &mut Sim, c: &Value, now: f64) -> bool {
        let kind = c.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        let s = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let f = |k: &str| c.get(k).and_then(|v| v.as_f64());
        match kind {
            "parts_count" => {
                let ty = s("type");
                let n = sim.circuit.components.values().filter(|x| x.ty != "rpi" && (ty.is_empty() || x.ty == ty)).count() as f64;
                f("min").map(|m| n >= m).unwrap_or(true) && f("max").map(|m| n <= m).unwrap_or(true)
            }
            "connected" => {
                let Some(ev) = &sim.eval else { return false };
                match (ev.nets.of.get(&s("a")), ev.nets.of.get(&s("b"))) {
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                }
            }
            "no_warnings" => sim.problems().is_empty(),
            "problem_absent" => !sim.problems().iter().any(|p| p.code == s("code")),
            "peak_below" => sim.seen.get(&(s("type"), s("key"))).and_then(|e| e.max).map(|m| m < f("below").unwrap_or(f64::MAX)).unwrap_or(false),
            "code_contains" => sim.code.contains(&s("text")),
            "code_lacks" => !sim.code.contains(&s("text")),
            "code_lines_max" => sim.code.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).count() as f64 <= f("n").unwrap_or(f64::MAX),
            "time_under_s" => now - self.started_sim <= f("s").unwrap_or(f64::MAX),
            "prediction_within" => {
                let (Some(g), Some(p)) = (self.guess, &self.level.predict) else { return false };
                let truth = sim.eval.as_ref().and_then(|e| sim.circuit.components.contains_key(&p.of.comp).then(|| e.comps.get(&p.of.comp))).flatten().and_then(|l| l.f(&p.of.key));
                let tol = f("tolerance_pct").unwrap_or(p.tolerance_pct);
                match truth {
                    Some(t) if t.abs() > 1e-9 => ((g - t) / t).abs() * 100.0 <= tol,
                    Some(t) => (g - t).abs() < 1e-6,
                    None => false,
                }
            }
            _ => sim.check(c),
        }
    }

    /// Ports named by goals that are not met yet and ask for a connection: the canvas pulses them.
    pub fn hint_ports(&self) -> Vec<(String, String)> {
        fn walk(v: &Value, out: &mut Vec<(String, String)>) {
            if let Some(o) = v.as_object() {
                if o.get("kind").and_then(|k| k.as_str()) == Some("connected") {
                    for k in ["a", "b"] {
                        if let Some((c, p)) = o.get(k).and_then(|x| x.as_str()).and_then(|e| e.split_once('.')) {
                            out.push((c.to_string(), p.to_string()));
                        }
                    }
                }
                for (_, x) in o {
                    if x.is_array() || x.is_object() {
                        walk(x, out);
                    }
                }
            } else if let Some(a) = v.as_array() {
                for x in a {
                    walk(x, out);
                }
            }
        }
        let mut out = vec![];
        for (i, g) in self.level.goals.iter().enumerate() {
            if !self.goal_done.get(i).copied().unwrap_or(false) {
                walk(&g.when, &mut out);
            }
        }
        out
    }

    pub fn truth_value(&self, sim: &Sim) -> Option<f64> {
        let p = self.level.predict.as_ref()?;
        sim.eval.as_ref()?.comps.get(&p.of.comp)?.f(&p.of.key)
    }
}

pub fn _v(_: V) -> Value {
    json!(null)
}
