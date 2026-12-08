//! Union-find netlist extraction from the schematic.

use crate::{catalog, model::Circuit, pins};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default)]
pub struct Nets {
    /// endpoint ("comp.port") -> net name
    pub of: HashMap<String, String>,
    /// net name -> sorted endpoints
    pub members: BTreeMap<String, Vec<String>>,
}

impl Nets {
    pub fn new(c: &Circuit) -> Nets {
        let mut parent: HashMap<String, String> = HashMap::new();
        fn find(parent: &mut HashMap<String, String>, x: &str) -> String {
            parent.entry(x.to_string()).or_insert_with(|| x.to_string());
            let mut r = x.to_string();
            while parent[&r] != r {
                r = parent[&r].clone();
            }
            // path compression
            let mut cur = x.to_string();
            while parent[&cur] != r {
                let nx = parent[&cur].clone();
                parent.insert(cur, r.clone());
                cur = nx;
            }
            r
        }
        fn union(parent: &mut HashMap<String, String>, a: &str, b: &str) {
            let (ra, rb) = (find(parent, a), find(parent, b));
            if ra != rb {
                parent.insert(ra, rb);
            }
        }
        for (cid, comp) in &c.components {
            if comp.ty == "rpi" {
                for p in pins::pins() {
                    find(&mut parent, &format!("{cid}.{}", p.port));
                }
            } else if let Some(d) = catalog::part(&comp.ty) {
                for p in &d.ports {
                    find(&mut parent, &format!("{cid}.{}", p.name));
                }
            }
        }
        for (cid, comp) in &c.components {
            if comp.ty == "rpi" {
                for kind in [pins::PinKind::Gnd, pins::PinKind::V3, pins::PinKind::V5] {
                    let ports: Vec<String> = pins::pins().iter().filter(|p| p.kind == kind).map(|p| format!("{cid}.{}", p.port)).collect();
                    for q in &ports[1..] {
                        union(&mut parent, &ports[0], q);
                    }
                }
            }
        }
        // net labels: every label with the same name is the same net
        let mut by_name: HashMap<String, String> = HashMap::new();
        for (cid, comp) in &c.components {
            if comp.ty == "net_label" {
                let name = crate::model::param_s(&comp.params, "name").trim().to_lowercase();
                if name.is_empty() {
                    continue;
                }
                let ep = format!("{cid}.p");
                match by_name.get(&name) {
                    Some(first) => union(&mut parent, first, &ep),
                    None => {
                        by_name.insert(name, ep);
                    }
                }
            }
        }
        for w in c.wires.values() {
            if parent.contains_key(&w.a) && parent.contains_key(&w.b) {
                union(&mut parent, &w.a, &w.b);
            }
        }
        let keys: Vec<String> = parent.keys().cloned().collect();
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for ep in keys {
            let r = find(&mut parent, &ep);
            groups.entry(r).or_default().push(ep);
        }
        let mut list: Vec<Vec<String>> = groups.into_values().collect();
        for g in list.iter_mut() {
            g.sort();
        }
        list.sort_by(|a, b| a[0].cmp(&b[0]));
        let mut of = HashMap::new();
        let mut members = BTreeMap::new();
        for (i, g) in list.into_iter().enumerate() {
            let name = format!("n{i}");
            for ep in &g {
                of.insert(ep.clone(), name.clone());
            }
            members.insert(name, g);
        }
        Nets { of, members }
    }

    pub fn net(&self, comp: &str, port: &str) -> String {
        self.of.get(&format!("{comp}.{port}")).cloned().unwrap_or_else(|| format!("nc:{comp}.{port}"))
    }

    pub fn has(&self, comp: &str, port: &str) -> bool {
        self.of.contains_key(&format!("{comp}.{port}"))
    }

    /// Pi pin kinds present on a net.
    pub fn pi_kinds(&self, c: &Circuit, net: &str) -> Vec<pins::PinKind> {
        let mut out = vec![];
        for e in self.members.get(net).into_iter().flatten() {
            let (cid, port) = crate::model::split_ep(e);
            if c.components.get(cid).map(|x| x.ty == "rpi").unwrap_or(false) {
                if let Some(i) = pins::port_info(port) {
                    if !out.contains(&i.kind) {
                        out.push(i.kind);
                    }
                }
            }
        }
        out
    }

    pub fn pi_gpios(&self, c: &Circuit, net: &str) -> Vec<u8> {
        let mut out = vec![];
        for e in self.members.get(net).into_iter().flatten() {
            let (cid, port) = crate::model::split_ep(e);
            if c.components.get(cid).map(|x| x.ty == "rpi").unwrap_or(false) {
                if let Some(b) = pins::port_info(port).and_then(|i| i.bcm) {
                    out.push(b);
                }
            }
        }
        out
    }
}
