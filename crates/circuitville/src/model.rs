//! The circuit data model (the schematic is the source of truth). JSON-compatible with Circuitville projects.

use crate::catalog;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Comp {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub params: Map<String, Value>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub flip: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Wire {
    pub id: String,
    pub a: String,
    pub b: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Circuit {
    #[serde(default)]
    pub components: BTreeMap<String, Comp>,
    #[serde(default)]
    pub wires: BTreeMap<String, Wire>,
    #[serde(default)]
    pub counters: BTreeMap<String, u32>,
    /// Breadboard placements the user made by hand: component -> [(port, hole)]. Everything else is laid out automatically.
    #[serde(default)]
    pub board: BTreeMap<String, Vec<(String, String)>>,
}

/// Split "comp.port" into its two halves.
pub fn split_ep(ep: &str) -> (&str, &str) {
    ep.split_once('.').unwrap_or((ep, ""))
}

impl Circuit {
    pub fn pi(&self) -> Option<&str> {
        self.components.values().find(|c| c.ty == "rpi").map(|c| c.id.as_str())
    }

    pub fn next_counter(&mut self, key: &str) -> u32 {
        let n = self.counters.entry(key.to_string()).or_insert(0);
        *n += 1;
        *n
    }

    pub fn add_component(&mut self, ty: &str, x: f32, y: f32, params: Option<&Map<String, Value>>, id: Option<&str>, name: Option<&str>) -> Option<String> {
        let def = catalog::part(ty)?;
        let mut p = def.params.clone();
        if let Some(o) = params {
            for (k, v) in o {
                p.insert(k.clone(), v.clone());
            }
        }
        let prefix = if def.ref_prefix.is_empty() { "U" } else { def.ref_prefix.as_str() };
        let id = match id {
            Some(i) if !self.components.contains_key(i) => i.to_string(),
            _ => {
                let mut n;
                loop {
                    n = self.next_counter("id");
                    let cand = format!("c{n}");
                    if !self.components.contains_key(&cand) {
                        break;
                    }
                }
                format!("c{n}")
            }
        };
        let name = match name {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("{}{}", prefix, self.next_counter(&format!("ref:{prefix}"))),
        };
        self.components.insert(id.clone(), Comp { id: id.clone(), ty: ty.to_string(), x, y, params: p, name, flip: false });
        Some(id)
    }

    pub fn remove_component(&mut self, id: &str) {
        self.components.remove(id);
        self.board.remove(id);
        let prefix = format!("{id}.");
        self.wires.retain(|_, w| !w.a.starts_with(&prefix) && !w.b.starts_with(&prefix));
    }

    pub fn add_wire(&mut self, a: &str, b: &str) -> Option<String> {
        if a == b || !self.valid_ep(a) || !self.valid_ep(b) {
            return None;
        }
        if self.wires.values().any(|w| (w.a == a && w.b == b) || (w.a == b && w.b == a)) {
            return None;
        }
        let n = self.next_counter("wire");
        let id = format!("w{n}");
        self.wires.insert(id.clone(), Wire { id: id.clone(), a: a.to_string(), b: b.to_string() });
        Some(id)
    }

    pub fn valid_ep(&self, ep: &str) -> bool {
        let (c, p) = split_ep(ep);
        let Some(comp) = self.components.get(c) else { return false };
        if comp.ty == "rpi" {
            return crate::pins::port_info(p).is_some();
        }
        catalog::part(&comp.ty).map(|d| d.has_port(p)).unwrap_or(false)
    }

    pub fn param_f(&self, id: &str, key: &str) -> f64 {
        self.components.get(id).map(|c| param_f(&c.params, key)).unwrap_or(0.0)
    }

    /// Build a circuit from a project's `circuit` JSON ({components:[{id,type,params,name,x,y}], wires:[[a,b]]}).
    pub fn from_project(v: &Value) -> Circuit {
        let mut c = Circuit::default();
        if let Some(arr) = v.get("components").and_then(|x| x.as_array()) {
            for comp in arr {
                let ty = comp.get("type").and_then(|x| x.as_str()).unwrap_or("");
                let params = comp.get("params").and_then(|x| x.as_object());
                c.add_component(
                    ty,
                    comp.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                    comp.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                    params,
                    comp.get("id").and_then(|x| x.as_str()),
                    comp.get("name").and_then(|x| x.as_str()),
                );
            }
        }
        if let Some(arr) = v.get("wires").and_then(|x| x.as_array()) {
            for w in arr {
                if let (Some(a), Some(b)) = (w.get(0).and_then(|x| x.as_str()), w.get(1).and_then(|x| x.as_str())) {
                    c.add_wire(a, b);
                }
            }
        }
        c
    }
}

/// A numeric part setting. Text is parsed ("330"), and anything that is not a finite number ("inf", "NaN", junk) reads as 0,
/// so a typed or loaded value can never put infinity / NaN into the simulation.
pub fn param_f(p: &Map<String, Value>, key: &str) -> f64 {
    let v = match p.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0.0),
        Some(Value::Bool(b)) => *b as u8 as f64,
        _ => 0.0,
    };
    if v.is_finite() { v } else { 0.0 }
}

pub fn param_s<'a>(p: &'a Map<String, Value>, key: &str) -> &'a str {
    p.get(key).and_then(|v| v.as_str()).unwrap_or("")
}
