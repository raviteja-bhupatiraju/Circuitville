//! Auto-layout ("Tidy"): each part goes on the side of the Pi header most of its wires go to; signal chains run outward in
//! columns ordered top-to-bottom by where their wires attach; parts wired to both sides sit below the Pi; finally every part
//! is mirrored if that makes its wires shorter.  Circuits without a Pi are laid out as a tidy grid in connection order.

use crate::model::{split_ep, Circuit};
use crate::netlist::Nets;
use crate::pins::{self, PinKind};
use crate::ui::draw::{comp_size, port_local};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

fn pos(c: &Circuit, cid: &str, port: &str, flip: bool) -> (f32, f32) {
    let mut comp = c.components[cid].clone();
    comp.flip = flip;
    let l = port_local(&comp, port).unwrap_or_default();
    (comp.x + l.x, comp.y + l.y)
}

fn wires_of<'a>(c: &'a Circuit, cid: &'a str) -> impl Iterator<Item = (&'a str, &'a str, &'a str)> + 'a {
    c.wires.values().filter_map(move |w| {
        let (ca, pa) = split_ep(&w.a);
        let (cb, pb) = split_ep(&w.b);
        if ca == cid {
            Some((pa, cb, pb))
        } else if cb == cid {
            Some((pb, ca, pa))
        } else {
            None
        }
    })
}

fn orient(c: &mut Circuit, pi: Option<&str>) {
    let ids: Vec<String> = c.components.keys().cloned().collect();
    for _ in 0..3 {
        for cid in &ids {
            if Some(cid.as_str()) == pi {
                continue;
            }
            let cost = |c: &Circuit, flip: bool| -> f32 {
                let mut total = 0.0;
                let me = &c.components[cid];
                let cx = me.x + comp_size(me).x / 2.0;
                for (mp, oc, op) in wires_of(c, cid) {
                    if oc == cid {
                        continue;
                    }
                    let (x1, y1) = pos(c, cid, mp, flip);
                    let (x2, y2) = pos(c, oc, op, c.components[oc].flip);
                    total += (x1 - x2).abs() + (y1 - y2).abs();
                    if (x2 - x1) * (x1 - cx) < 0.0 {
                        total += 60.0;
                    }
                }
                total
            };
            let cur = c.components[cid].flip;
            let (a, b) = (cost(c, cur), cost(c, !cur));
            if b < a - 20.0 {
                c.components.get_mut(cid).unwrap().flip = !cur;
            }
        }
    }
}

pub fn tidy(c: &mut Circuit) {
    let Some(pi) = c.pi().map(|s| s.to_string()) else {
        tidy_no_pi(c);
        return;
    };
    {
        let p = c.components.get_mut(&pi).unwrap();
        p.x = 0.0;
        p.y = 0.0;
    }
    let (pi_w, pi_h) = (300.0f32, 460.0f32);
    let nets = Nets::new(c);
    let ids: Vec<String> = c.components.keys().filter(|k| **k != pi).cloned().collect();
    let size: HashMap<String, (f32, f32)> = ids.iter().map(|k| (k.clone(), { let s = comp_size(&c.components[k]); (s.x, s.y) })).collect();
    let pin_y = |port: &str| -> f32 { pins::port_info(port).map(|i| 56.0 + i.row as f32 * 20.0).unwrap_or(56.0) };
    let pin_x = |port: &str| -> f32 { pins::port_info(port).map(|i| if i.right { pi_w } else { 0.0 }).unwrap_or(0.0) };

    // (kind-is-gpio, on right side) of every Pi pin wired straight to this part
    let pi_links = |cid: &str| -> Vec<(bool, bool)> {
        let mut out = vec![];
        for (_, oc, op) in wires_of(c, cid) {
            if oc == pi {
                if let Some(i) = pins::port_info(op) {
                    out.push((i.kind == PinKind::Gpio, i.right));
                }
            }
        }
        out
    };
    let neighbours = |cid: &str| -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let Some(def) = crate::catalog::part(&c.components[cid].ty) else { return out };
        for p in &def.ports {
            let net = nets.net(cid, &p.name);
            if !nets.pi_kinds(c, &net).is_empty() {
                continue;
            }
            for ep in &nets.members[&net] {
                let (o, _) = split_ep(ep);
                if o != cid && o != pi && c.components.contains_key(o) {
                    out.insert(o.to_string());
                }
            }
        }
        out
    };
    // groups
    let mut group: HashMap<String, usize> = HashMap::new();
    let mut ngroups = 0;
    for cid in &ids {
        if group.contains_key(cid) {
            continue;
        }
        group.insert(cid.clone(), ngroups);
        let mut stack = vec![cid.clone()];
        while let Some(x) = stack.pop() {
            for o in neighbours(&x) {
                if !group.contains_key(&o) {
                    group.insert(o.clone(), ngroups);
                    stack.push(o);
                }
            }
        }
        ngroups += 1;
    }
    let mut side: HashMap<String, char> = HashMap::new();
    for g in 0..ngroups {
        let members: Vec<&String> = ids.iter().filter(|k| group[*k] == g).collect();
        let links: Vec<(bool, bool)> = members.iter().flat_map(|k| pi_links(k)).collect();
        let gp: Vec<(bool, bool)> = { let x: Vec<_> = links.iter().filter(|l| l.0).cloned().collect(); if x.is_empty() { links.clone() } else { x } };
        let nl = gp.iter().filter(|l| !l.1).count();
        let sd = if nl.min(gp.len() - nl) >= 2 && members.len() <= 3 {
            'B'
        } else {
            let v: i32 = links.iter().map(|l| (if l.0 { 2 } else { 1 }) * if l.1 { 1 } else { -1 }).sum();
            if v > 0 { 'R' } else if v < 0 { 'L' } else { gp.first().map(|l| if l.1 { 'R' } else { 'L' }).unwrap_or('R') }
        };
        for k in members {
            side.insert(k.clone(), sd);
        }
    }
    // depth (chains outward)
    let mut depth: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for k in &ids {
        if pi_links(k).iter().any(|l| l.0) {
            depth.insert(k.clone(), 0);
            queue.push_back(k.clone());
        }
    }
    while let Some(cid) = queue.pop_front() {
        for o in neighbours(&cid) {
            if !depth.contains_key(&o) {
                depth.insert(o.clone(), depth[&cid] + 1);
                queue.push_back(o);
            }
        }
    }
    for k in &ids {
        depth.entry(k.clone()).or_insert(0);
    }
    let below: BTreeSet<String> = ids.iter().filter(|k| side[*k] == 'B').cloned().collect();
    let mut cy: HashMap<String, f32> = HashMap::new();
    let mut cx: HashMap<String, f32> = HashMap::new();
    let mut place: BTreeMap<String, (f32, f32)> = BTreeMap::new();

    let target = |cid: &str, cy: &HashMap<String, f32>| -> f32 {
        let mut ys = vec![];
        for (_, oc, op) in wires_of(c, cid) {
            if oc == pi {
                let w = if pins::port_info(op).map(|i| i.kind == PinKind::Gpio).unwrap_or(false) { 2 } else { 1 };
                for _ in 0..w {
                    ys.push(pin_y(op));
                }
            } else if let Some(y) = cy.get(oc) {
                ys.push(*y);
                ys.push(*y);
            }
        }
        if ys.is_empty() { 56.0 } else { ys.iter().sum::<f32>() / ys.len() as f32 }
    };
    let max_depth = depth.values().copied().max().unwrap_or(0);
    let mut edge_r = pi_w + 100.0;
    let mut edge_l = -100.0f32;
    for sd in ['R', 'L'] {
        for d in 0..=max_depth {
            let col: Vec<&String> = ids.iter().filter(|k| side[*k] == sd && depth[*k] == d && !below.contains(*k)).collect();
            if col.is_empty() {
                continue;
            }
            let wmax = col.iter().map(|k| size[*k].0).fold(0.0, f32::max);
            let col_x;
            if sd == 'R' {
                col_x = edge_r;
                edge_r += wmax + 110.0;
            } else {
                col_x = edge_l - wmax;
                edge_l -= wmax + 110.0;
            }
            let mut order: Vec<(f32, &String)> = col.iter().map(|k| (target(k, &cy), *k)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
            for (t, k) in &order {
                cy.insert((*k).clone(), *t);
            }
            let mut placed_y = -1e9f32;
            for (_, k) in order {
                let (w, h) = size[k];
                let y = (((cy[k] - h / 2.0) / 20.0).round() * 20.0).max(placed_y);
                cy.insert(k.clone(), y + h / 2.0);
                placed_y = y + h + 56.0;
                let x = if sd == 'L' { col_x + (wmax - w) } else { col_x };
                place.insert(k.clone(), (((x / 20.0).round()) * 20.0, y));
            }
        }
    }
    let mut row_y = pi_h + 90.0;
    let max_below = below.iter().map(|k| depth[k]).max();
    if let Some(mb) = max_below {
        for d in 0..=mb {
            let row: Vec<&String> = below.iter().filter(|k| depth[*k] == d).collect();
            if row.is_empty() {
                continue;
            }
            let tx = |k: &str, cx: &HashMap<String, f32>| -> f32 {
                let mut xs = vec![];
                for (_, oc, op) in wires_of(c, k) {
                    if oc == pi {
                        xs.push(pin_x(op));
                    } else if let Some(x) = cx.get(oc) {
                        xs.push(*x);
                    }
                }
                if xs.is_empty() { pi_w / 2.0 } else { xs.iter().sum::<f32>() / xs.len() as f32 }
            };
            let mut order: Vec<(f32, &String)> = row.iter().map(|k| (tx(k, &cx), *k)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
            let mut placed_x = -1e9f32;
            for (t, k) in order {
                let (w, _) = size[k];
                let x = (((t - w / 2.0) / 20.0).round() * 20.0).max(placed_x);
                place.insert(k.clone(), (x, row_y));
                cx.insert(k.clone(), x + w / 2.0);
                placed_x = x + w + 40.0;
            }
            row_y += row.iter().map(|k| size[*k].1).fold(0.0, f32::max) + 80.0;
        }
    }
    for (k, (x, y)) in place {
        let comp = c.components.get_mut(&k).unwrap();
        comp.x = x;
        comp.y = y;
        comp.flip = side[&k] == 'L' && crate::catalog::part(&comp.ty).map(|d| d.ports.len() == 2).unwrap_or(false);
    }
    orient(c, Some(&pi));
    separate(c, Some(&pi));
    refine(c, Some(&pi));
}

/// No Pi: order parts by connection (breadth-first from the first battery) and lay them out in a loose grid.
fn tidy_no_pi(c: &mut Circuit) {
    let nets = Nets::new(c);
    let mut order: Vec<String> = vec![];
    let start = c.components.values().find(|x| x.ty == "battery").or_else(|| c.components.values().next()).map(|x| x.id.clone());
    let Some(start) = start else { return };
    let mut seen: BTreeSet<String> = BTreeSet::from([start.clone()]);
    let mut q = VecDeque::from([start]);
    while let Some(id) = q.pop_front() {
        order.push(id.clone());
        let Some(def) = crate::catalog::part(&c.components[&id].ty) else { continue };
        for p in &def.ports {
            let net = nets.net(&id, &p.name);
            for ep in &nets.members[&net] {
                let (o, _) = split_ep(ep);
                if c.components.contains_key(o) && seen.insert(o.to_string()) {
                    q.push_back(o.to_string());
                }
            }
        }
    }
    for k in c.components.keys() {
        if !seen.contains(k) {
            order.push(k.clone());
        }
    }
    let cols = ((order.len() as f32).sqrt().ceil() as usize).clamp(2, 5);
    for (i, k) in order.iter().enumerate() {
        let comp = c.components.get_mut(k).unwrap();
        let s = comp_size(comp);
        comp.x = 40.0 + (i % cols) as f32 * 220.0;
        comp.y = 40.0 + (i / cols) as f32 * (s.y.max(40.0) + 110.0);
        comp.flip = false;
    }
    orient(c, None);
    separate(c, None);
    refine(c, None);
}

/// Auto-layout for circuits loaded from JSON that have no coordinates (all parts at 0,0).
pub fn needs_layout(c: &Circuit) -> bool {
    let non_pi: Vec<_> = c.components.values().filter(|x| x.ty != "rpi").collect();
    !non_pi.is_empty() && non_pi.iter().all(|x| x.x == 0.0 && x.y == 0.0)
}

/// Room a part needs around itself: space for wires on every side and for its name label underneath.
fn keepout(c: &crate::model::Comp) -> (f32, f32, f32, f32) {
    // (left, top, right, bottom)
    if c.ty == "rpi" {
        (30.0, 30.0, 30.0, 30.0)
    } else {
        (30.0, 26.0, 30.0, 46.0)
    }
}

fn padded(c: &crate::model::Comp) -> (f32, f32, f32, f32) {
    let s = comp_size(c);
    let k = keepout(c);
    (c.x - k.0, c.y - k.1, c.x + s.x + k.2, c.y + s.y + k.3)
}

fn overlap_area(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let ox = a.2.min(b.2) - a.0.max(b.0);
    let oy = a.3.min(b.3) - a.1.max(b.1);
    if ox > 0.0 && oy > 0.0 { ox * oy } else { 0.0 }
}

fn crowd(c: &Circuit, id: &str, (x, y): (f32, f32)) -> f32 {
    let mut probe = c.components[id].clone();
    probe.x = x;
    probe.y = y;
    let me = padded(&probe);
    c.components.values().filter(|o| o.id != id).map(|o| overlap_area(me, padded(o))).sum()
}

/// Final pass: no two parts (including the Pi) may overlap or crowd each other. For each overlapping pair the movable part
/// tries the four ways of clearing the other one (left, right, up, down, on the 20 px grid) and takes the one that crowds
/// the least and moves the least. The Pi never moves. Repeats until nothing touches.
pub fn separate(c: &mut Circuit, pi: Option<&str>) {
    let ids: Vec<String> = c.components.keys().cloned().collect();
    let started = crate::platform::time::Instant::now();
    for _ in 0..300 {
        if started.elapsed() > std::time::Duration::from_millis(800) {
            break;
        }
        let mut moved = false;
        for i in 0..ids.len() {
            for j in (i + 1)..ids.len() {
                let (a, b) = (padded(&c.components[&ids[i]]), padded(&c.components[&ids[j]]));
                if overlap_area(a, b) <= 0.0 {
                    continue;
                }
                let mover_idx = if Some(ids[j].as_str()) == pi { i } else { j };
                if Some(ids[mover_idx].as_str()) == pi {
                    continue;
                }
                let (other, mine) = if mover_idx == j { (a, b) } else { (b, a) };
                let id = ids[mover_idx].clone();
                let (x0, y0) = (c.components[&id].x, c.components[&id].y);
                let snap_up = |v: f32| (v / 20.0).ceil() * 20.0;
                let snap_dn = |v: f32| (v / 20.0).floor() * 20.0;
                let cands = [
                    (x0 + snap_up(other.2 - mine.0), y0),
                    (x0 - snap_up(mine.2 - other.0), y0),
                    (x0, y0 + snap_up(other.3 - mine.1)),
                    (x0, y0 - snap_up(mine.3 - other.1)),
                ];
                let _ = snap_dn;
                let best = cands
                    .iter()
                    .map(|&(x, y)| (crowd(c, &id, (x, y)), (x - x0).abs() + (y - y0).abs(), x, y))
                    .min_by(|p, q| (p.0, p.1).partial_cmp(&(q.0, q.1)).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap();
                let m = c.components.get_mut(&id).unwrap();
                m.x = best.2;
                m.y = best.3;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
}

/// True if any two parts overlap or crowd each other (used by tests and the UI).
pub fn has_overlaps(c: &Circuit) -> bool {
    let ids: Vec<&String> = c.components.keys().collect();
    for i in 0..ids.len() {
        for j in (i + 1)..ids.len() {
            let (a, b) = (padded(&c.components[ids[i]]), padded(&c.components[ids[j]]));
            if a.2.min(b.2) - a.0.max(b.0) > 0.0 && a.3.min(b.3) - a.1.max(b.1) > 0.0 {
                return true;
            }
        }
    }
    false
}

/// Every wire as the polyline the canvas will draw (world coordinates), with the two parts it joins.
fn wire_routes(c: &Circuit) -> Vec<(String, String, Vec<egui::Pos2>)> {
    use crate::ui::draw::{port_dir, port_world};
    c.wires
        .values()
        .filter_map(|w| {
            let (ca, pa) = split_ep(&w.a);
            let (cb, pb) = split_ep(&w.b);
            let (c1, c2) = (c.components.get(ca)?, c.components.get(cb)?);
            let (wa, wb) = (port_world(c1, pa)?, port_world(c2, pb)?);
            Some((ca.to_string(), cb.to_string(), crate::ui::canvas::route(wa, port_dir(c1, pa), wb, port_dir(c2, pb))))
        })
        .collect()
}

/// Layout quality: wires running through a part they do not belong to, plus a little for total wire length.
fn layout_cost(c: &Circuit) -> f32 {
    let bodies: Vec<(&String, egui::Rect)> = c.components.values().map(|p| (&p.id, crate::ui::draw::comp_rect_world(p).expand(8.0))).collect();
    let mut cost = 0.0;
    for (a, b, pts) in wire_routes(c) {
        for seg in pts.windows(2) {
            let sr = egui::Rect::from_two_pos(seg[0], seg[1]);
            for (id, r) in &bodies {
                if **id != a && **id != b && r.intersects(sr) {
                    cost += 100.0;
                }
            }
            cost += (seg[1] - seg[0]).length() * 0.05;
        }
    }
    cost
}

/// Nudge parts (on the 20 px grid) wherever that removes wires crossing parts, never creating an overlap.
pub fn refine(c: &mut Circuit, pi: Option<&str>) {
    if c.components.len() > 30 {
        return;
    }
    // a time budget: Tidy must never freeze the window
    let started = crate::platform::time::Instant::now();
    let budget = std::time::Duration::from_millis(400);
    let ids: Vec<String> = c.components.keys().filter(|k| Some(k.as_str()) != pi).cloned().collect();
    let mut best = layout_cost(c);
    for _ in 0..4 {
        let mut improved = false;
        for id in &ids {
            if started.elapsed() > budget {
                return;
            }
            let (x0, y0) = (c.components[id].x, c.components[id].y);
            let mut choice: Option<(f32, f32, f32)> = None;
            for dx in [-120.0, -80.0, -40.0, -20.0, 0.0, 20.0, 40.0, 80.0, 120.0] {
                for dy in [-120.0, -80.0, -40.0, -20.0, 0.0, 20.0, 40.0, 80.0, 120.0] {
                    if dx == 0.0 && dy == 0.0 {
                        continue;
                    }
                    {
                        let m = c.components.get_mut(id).unwrap();
                        m.x = x0 + dx;
                        m.y = y0 + dy;
                    }
                    if !has_overlaps(c) {
                        let cost = layout_cost(c) + (dx.abs() + dy.abs()) * 0.02;
                        if cost < choice.map(|k| k.2).unwrap_or(best - 0.5) {
                            choice = Some((x0 + dx, y0 + dy, cost));
                        }
                    }
                }
            }
            let m = c.components.get_mut(id).unwrap();
            match choice {
                Some((x, y, cost)) => {
                    m.x = x;
                    m.y = y;
                    best = cost;
                    improved = true;
                }
                None => {
                    m.x = x0;
                    m.y = y0;
                }
            }
        }
        if !improved {
            break;
        }
    }
}

/// Number of (wire, part) pairs where a wire is drawn across a part it does not connect to.
pub fn wire_crossings(c: &Circuit) -> usize {
    let bodies: Vec<(&String, egui::Rect)> = c.components.values().map(|p| (&p.id, crate::ui::draw::comp_rect_world(p).expand(2.0))).collect();
    let mut n = 0;
    for (a, b, pts) in wire_routes(c) {
        for (id, r) in &bodies {
            if **id != a && **id != b && pts.windows(2).any(|s| r.intersects(egui::Rect::from_two_pos(s[0], s[1]))) {
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    /// Broken coordinates (infinite / NaN, e.g. from a tool call or a damaged file) must not make Tidy panic.
    #[test]
    fn tidy_survives_bad_coordinates() {
        let mut c = crate::model::Circuit::default();
        let pi = c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap_or_default();
        for i in 0..4 {
            let r = c.add_component("resistor", f32::NAN, f32::INFINITY, None, None, None).unwrap();
            c.add_wire(&format!("{pi}.GPIO{}", 17 + i), &format!("{r}.a"));
        }
        super::tidy(&mut c);
    }
}
