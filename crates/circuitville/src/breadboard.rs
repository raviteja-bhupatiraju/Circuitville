//! Schematic -> breadboard: auto-placement, jumper routing, build steps, bill of materials and a connectivity verifier.
//!
//! Model: a half-size board (30 columns).  Each column has two 5-hole terminal strips (rows a-e top, f-j bottom).
//! Every signal net gets its own strip; rails go to the power rails; small discrete parts are inserted; modules (sensors,
//! drivers, ICs, meters, batteries) sit beside the board and connect with jumper wires, like in a real kit.  `verify`
//! rebuilds connectivity from the physical layout and compares it with the schematic, so the two can never silently differ.

use crate::catalog;
use crate::model::{param_f, param_s, Circuit};
use crate::netlist::Nets;
use crate::pins::{self, PinKind};
use std::collections::{BTreeMap, HashMap};

pub const COLS: usize = 30;

const INSERT: &[&str] = &[
    "resistor", "led", "diode", "button", "pushbutton_6mm", "toggle_switch", "tilt_switch", "reed_switch", "buzzer_active", "passive_buzzer", "potentiometer", "ldr", "thermistor",
    "npn_2n2222", "npn_2n3904", "npn_bc547", "capacitor", "inductor", "schottky_1n5819", "zener_diode",
];
pub const PALETTE: &[&str] = &["#3b82f6", "#22c55e", "#eab308", "#f97316", "#a855f7", "#14b8a6", "#ec4899", "#ffffff"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireKind {
    Rail,
    Bridge,
    Signal,
}

#[derive(Clone, Debug)]
pub struct BbPin {
    pub port: String,
    pub label: String,
    pub hole: String,
}

#[derive(Clone, Debug)]
pub struct BbPart {
    pub id: String,
    pub ty: String,
    pub name: String,
    pub title: String,
    pub inserted: bool,
    pub pins: Vec<BbPin>,
}

#[derive(Clone, Debug)]
pub struct BbWire {
    pub a: String,
    pub b: String,
    pub color: String,
    pub kind: WireKind,
    pub la: String,
    pub lb: String,
}

#[derive(Clone, Debug)]
pub struct BbStep {
    pub text: String,
    pub part: Option<String>,
    pub wire: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct BbLayout {
    pub columns_used: usize,
    pub parts: Vec<BbPart>,
    pub wires: Vec<BbWire>,
    pub steps: Vec<BbStep>,
    pub bom: Vec<(String, usize)>,
    pub has_pi: bool,
}

fn hole_name(h: &str) -> String {
    if let Some((r, _)) = h.split_once(':') {
        return match r {
            "T-" => "the top − rail",
            "T+" => "the top + rail",
            "B+" => "the bottom + rail",
            "B-" => "the bottom − rail",
            o => o,
        }
        .to_string();
    }
    let (col, row) = split_last(h);
    format!("column {col}, row {row}")
}

fn rail_name(r: &str) -> &'static str {
    match r {
        "T-" => "top blue (−) rail",
        "T+" => "top red (+) rail",
        _ => "bottom red (+) rail",
    }
}

fn pi_label(port: &str) -> String {
    pins::port_info(port).map(|i| format!("Pi pin {} ({})", i.phys, i.name)).unwrap_or_else(|| port.to_string())
}

fn color_name(c: &str) -> &'static str {
    match c {
        "#111827" => "black", "#ef4444" => "red", "#3b82f6" => "blue", "#22c55e" => "green", "#eab308" => "yellow", "#f97316" => "orange",
        "#a855f7" => "purple", "#14b8a6" => "teal", "#ec4899" => "pink", "#ffffff" => "white", _ => "grey",
    }
}

fn plabel(c: &Circuit, cid: &str, port: &str) -> String {
    if c.components.get(cid).map(|x| x.ty == "rpi").unwrap_or(false) {
        return port.to_string();
    }
    c.components.get(cid).and_then(|x| catalog::part(&x.ty)).and_then(|d| d.port(port)).map(|p| p.label.clone()).unwrap_or_else(|| port.to_string())
}

fn canon(kind: PinKind) -> &'static str {
    match kind {
        PinKind::Gnd => "GND_6",
        PinKind::V3 => "3V3_1",
        _ => "5V_2",
    }
}

struct NetInfo {
    net: String,
    rail: Option<PinKind>,
    pi: Vec<String>,
    board: Vec<(String, String)>,
    mods: Vec<(String, String)>,
    cols: Vec<usize>,
}

/// "12a" -> ("12", "a"), splitting before the last character (never inside one; "" stays ("", "")).
fn split_last(h: &str) -> (&str, &str) {
    match h.char_indices().last() {
        Some((i, _)) => h.split_at(i),
        None => ("", ""),
    }
}

fn parse_hole(h: &str) -> Option<(usize, char)> {
    if h.len() < 2 || h.contains(':') {
        return None;
    }
    // split off the last *character* (a hand-edited file may hold non-ASCII text: never split inside a character)
    let row = h.chars().last()?;
    let col: usize = h[..h.len() - row.len_utf8()].parse().ok()?;
    if (1..=COLS).contains(&col) && "abcdefghij".contains(row) { Some((col, row)) } else { None }
}

fn strip_key(col: usize, row: char) -> usize {
    col * 2 + if "abcde".contains(row) { 0 } else { 1 }
}

fn strip_rows(key: usize) -> &'static str {
    if key % 2 == 0 { "abcde" } else { "fghij" }
}

pub fn layout(c: &Circuit) -> Result<BbLayout, String> {
    let nets = Nets::new(c);
    let pi = c.pi().map(|s| s.to_string());
    let mut parts: Vec<BbPart> = vec![];
    let mut wires: Vec<BbWire> = vec![];
    let mut colcount = 0usize;
    let mut strip_free: HashMap<usize, Vec<char>> = HashMap::new();

    let mut info: Vec<NetInfo> = vec![];
    for (net, members) in &nets.members {
        let eps: Vec<(&str, &str)> = members.iter().map(|m| crate::model::split_ep(m)).collect();
        let pins_here: Vec<(&str, &str)> = eps.iter().filter(|(c0, _)| c.components.get(*c0).map(|x| x.ty == "rpi").unwrap_or(false)).cloned().collect();
        let rail = [PinKind::Gnd, PinKind::V3, PinKind::V5].into_iter().find(|k| pins_here.iter().any(|(_, p)| pins::port_info(p).map(|i| i.kind == *k).unwrap_or(false)));
        let gpios: Vec<String> = pins_here.iter().filter(|(_, p)| pins::port_info(p).map(|i| i.kind == PinKind::Gpio).unwrap_or(false)).map(|(_, p)| p.to_string()).collect();
        let others: Vec<(String, String)> = eps.iter().filter(|(c0, _)| c.components.get(*c0).map(|x| x.ty != "rpi").unwrap_or(false)).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let board: Vec<_> = others.iter().filter(|(c0, _)| INSERT.contains(&c.components[c0].ty.as_str())).cloned().collect();
        let mods: Vec<_> = others.iter().filter(|(c0, _)| !INSERT.contains(&c.components[c0].ty.as_str())).cloned().collect();
        let pi_ends = if let Some(r) = rail { vec![canon(r).to_string()] } else { gpios };
        info.push(NetInfo { net: net.clone(), rail, pi: pi_ends, board, mods, cols: vec![] });
    }
    let seq: Vec<&String> = c.components.iter().filter(|(_, x)| INSERT.contains(&x.ty.as_str())).map(|(k, _)| k).collect();
    let mut rank: HashMap<String, usize> = HashMap::new();
    for (i, cid) in seq.iter().enumerate() {
        if let Some(d) = catalog::part(&c.components[*cid].ty) {
            for q in &d.ports {
                let n = rank.len() % 10;
                rank.entry(nets.net(cid, &q.name)).or_insert(i * 10 + n);
            }
        }
    }
    info.sort_by_key(|n| rank.get(&n.net).copied().unwrap_or(1_000_000));
    let by_net: HashMap<String, usize> = info.iter().enumerate().map(|(i, n)| (n.net.clone(), i)).collect();

    // --- honour placements the user made by hand
    let mut bound: HashMap<usize, String> = HashMap::new(); // strip -> net
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut placed: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (cid, hints) in &c.board {
        let Some(comp) = c.components.get(cid) else { continue };
        let Some(def) = catalog::part(&comp.ty) else { continue };
        if !INSERT.contains(&comp.ty.as_str()) || hints.len() != def.ports.len() {
            continue;
        }
        let mut ok = true;
        let mut local: Vec<(usize, String, String)> = vec![];
        for (port, hole) in hints {
            let Some((col, row)) = parse_hole(hole) else { ok = false; break };
            if !def.has_port(port) || taken.contains(hole) || local.iter().any(|l| l.2 == *hole) {
                ok = false;
                break;
            }
            let key = strip_key(col, row);
            let net = nets.net(cid, port);
            if let Some(b) = bound.get(&key) {
                if *b != net {
                    ok = false;
                    break;
                }
            }
            if local.iter().any(|l| l.0 == key && nets.net(cid, &l.1) != net) {
                ok = false;
                break;
            }
            local.push((key, port.clone(), hole.clone()));
        }
        if !ok {
            continue;
        }
        for (key, port, hole) in &local {
            bound.insert(*key, nets.net(cid, port));
            taken.insert(hole.clone());
        }
        placed.insert(cid.clone(), hints.clone());
    }
    let reserved_cols: std::collections::HashSet<usize> = bound.keys().map(|k| k / 2).collect();
    for (key, net) in &bound {
        let free: Vec<char> = strip_rows(*key).chars().filter(|r| !taken.contains(&format!("{}{}", key / 2, r))).collect();
        strip_free.insert(*key, free);
        if let Some(&ni) = by_net.get(net) {
            info[ni].cols.push(*key);
        }
    }
    for n in info.iter_mut() {
        n.cols.sort();
    }
    let max_reserved = reserved_cols.iter().copied().max().unwrap_or(0);

    fn add_wire(wires: &mut Vec<BbWire>, a: String, b: String, color: &str, la: String, lb: String, kind: WireKind) {
        wires.push(BbWire { a, b, color: color.to_string(), kind, la, lb });
    }
    fn take(strip_free: &mut HashMap<usize, Vec<char>>, key: usize) -> Option<String> {
        let v = strip_free.get_mut(&key)?;
        if v.is_empty() { None } else { Some(format!("{}{}", key / 2, v.remove(0))) }
    }
    let new_strip = |colcount: &mut usize, strip_free: &mut HashMap<usize, Vec<char>>| -> Result<usize, String> {
        loop {
            *colcount += 1;
            if *colcount > COLS {
                return Err(format!("This circuit needs more than the {COLS} columns of a half-size breadboard. Use fewer parts, or build it in two parts."));
            }
            if !reserved_cols.contains(colcount) {
                break;
            }
        }
        let key = *colcount * 2;
        strip_free.insert(key, "abcde".chars().collect());
        Ok(key)
    };
    // a free hole in the net's strips (adding a bridged extra strip when they fill up)
    let net_hole = |n: &mut NetInfo, colcount: &mut usize, strip_free: &mut HashMap<usize, Vec<char>>, wires: &mut Vec<BbWire>| -> Result<String, String> {
        if n.cols.is_empty() {
            n.cols.push(new_strip(colcount, strip_free)?);
        }
        if let Some(&k) = n.cols.iter().find(|k| strip_free.get(k).map(|f| f.len() >= 2).unwrap_or(false)) {
            return Ok(take(strip_free, k).unwrap());
        }
        let last = *n.cols.last().unwrap();
        let nxt = new_strip(colcount, strip_free)?;
        if let (Some(h1), Some(h2)) = (take(strip_free, last), take(strip_free, nxt)) {
            add_wire(wires, h1.clone(), h2.clone(), "#9ca3af", hole_name(&h1), hole_name(&h2), WireKind::Bridge);
        }
        n.cols.push(nxt);
        Ok(take(strip_free, nxt).unwrap())
    };
    // nets whose hand-placed legs ended up in several strips are bridged
    for ni in 0..info.len() {
        let cols = info[ni].cols.clone();
        for w in cols.windows(2) {
            if let (Some(h1), Some(h2)) = (take(&mut strip_free, w[0]), take(&mut strip_free, w[1])) {
                add_wire(&mut wires, h1.clone(), h2.clone(), "#9ca3af", hole_name(&h1), hole_name(&h2), WireKind::Bridge);
            }
        }
    }
    // --- insert parts
    for (cid, comp) in &c.components {
        if !INSERT.contains(&comp.ty.as_str()) {
            continue;
        }
        let Some(def) = catalog::part(&comp.ty) else { continue };
        let mut pinv = vec![];
        for q in &def.ports {
            let hole = if let Some(h) = placed.get(cid).and_then(|v| v.iter().find(|(p, _)| *p == q.name)) {
                h.1.clone()
            } else {
                let ni = by_net[&nets.net(cid, &q.name)];
                net_hole(&mut info[ni], &mut colcount, &mut strip_free, &mut wires)?
            };
            pinv.push(BbPin { port: q.name.clone(), label: q.label.clone(), hole });
        }
        parts.push(BbPart { id: cid.clone(), ty: comp.ty.clone(), name: comp.name.clone(), title: def.title.clone(), inserted: true, pins: pinv });
    }
    for (cid, comp) in &c.components {
        if INSERT.contains(&comp.ty.as_str()) || comp.ty == "rpi" {
            continue;
        }
        let Some(def) = catalog::part(&comp.ty) else { continue };
        parts.push(BbPart {
            id: cid.clone(),
            ty: comp.ty.clone(),
            name: comp.name.clone(),
            title: def.title.clone(),
            inserted: false,
            pins: def.ports.iter().map(|q| BbPin { port: q.name.clone(), label: q.label.clone(), hole: format!("m:{cid}.{}", q.name) }).collect(),
        });
    }
    // --- jumper wires
    let mut color_i = 0usize;
    let rail_idx = |wires: &Vec<BbWire>, rail: &str| -> usize { wires.iter().filter(|w| w.kind == WireKind::Rail && w.b.starts_with(&format!("{rail}:"))).count() + 1 };
    for ni in 0..info.len() {
        let n_pi = info[ni].pi.clone();
        let n_mods = info[ni].mods.clone();
        let has_board = !info[ni].board.is_empty();
        let ends: Vec<(String, String)> = n_pi.iter().map(|p| (format!("pi:{p}"), pi_label(p))).chain(n_mods.iter().map(|(cc, p)| (format!("m:{cc}.{p}"), format!("{} {}", c.components[cc].name, plabel(c, cc, p))))).collect();
        if let Some(rk) = info[ni].rail {
            let rail = match rk { PinKind::Gnd => "T-", PinKind::V3 => "T+", _ => "B+" };
            let color = if rk == PinKind::Gnd { "#111827" } else { "#ef4444" };
            if has_board {
                let h = net_hole(&mut info[ni], &mut colcount, &mut strip_free, &mut wires)?;
                let idx = rail_idx(&wires, rail);
                add_wire(&mut wires, h.clone(), format!("{rail}:{idx}"), color, hole_name(&h), rail_name(rail).into(), WireKind::Rail);
            }
            if !n_pi.is_empty() && (has_board || !n_mods.is_empty()) {
                let idx = rail_idx(&wires, rail);
                add_wire(&mut wires, format!("pi:{}", n_pi[0]), format!("{rail}:{idx}"), color, pi_label(&n_pi[0]), rail_name(rail).into(), WireKind::Rail);
            }
            for (cc, p) in &n_mods {
                let idx = rail_idx(&wires, rail);
                add_wire(&mut wires, format!("m:{cc}.{p}"), format!("{rail}:{idx}"), color, format!("{} {}", c.components[cc].name, plabel(c, cc, p)), rail_name(rail).into(), WireKind::Rail);
            }
            continue;
        }
        let color = PALETTE[color_i % PALETTE.len()];
        if has_board {
            for (node, lab) in &ends {
                let h = net_hole(&mut info[ni], &mut colcount, &mut strip_free, &mut wires)?;
                add_wire(&mut wires, node.clone(), h.clone(), color, lab.clone(), hole_name(&h), WireKind::Signal);
            }
            color_i += 1;
        } else if ends.len() > 1 {
            let hub = &ends[0];
            for (node, lab) in &ends[1..] {
                add_wire(&mut wires, hub.0.clone(), node.clone(), color, hub.1.clone(), lab.clone(), WireKind::Signal);
            }
            color_i += 1;
        }
    }
    // --- steps
    let mut steps = vec![];
    let desc = |p: &BbPart| -> String {
        let comp = &c.components[&p.id];
        match p.ty.as_str() {
            "resistor" => format!("{} Ω", param_f(&comp.params, "ohms")),
            "led" => format!("{} LED, long leg = +", param_s(&comp.params, "color")),
            _ => p.title.clone(),
        }
    };
    for p in parts.iter().filter(|p| p.inserted) {
        let pin_txt = p.pins.iter().map(|v| format!("{} in {}", v.label, hole_name(&v.hole))).collect::<Vec<_>>().join(" and ");
        steps.push(BbStep { text: format!("Push {} ({}) into the board: {pin_txt}.", p.name, desc(p)), part: Some(p.id.clone()), wire: None });
    }
    for p in parts.iter().filter(|p| !p.inserted) {
        steps.push(BbStep { text: format!("Place {} ({}) beside the board. It connects with jumper wires only.", p.name, p.title), part: Some(p.id.clone()), wire: None });
    }
    let mut order: Vec<usize> = (0..wires.len()).collect();
    order.sort_by_key(|&j| match wires[j].kind { WireKind::Rail => 0, WireKind::Bridge => 1, WireKind::Signal => 2 });
    for j in order {
        let w = &wires[j];
        steps.push(BbStep { text: format!("Jumper wire ({}): {} → {}.", color_name(&w.color), w.la, w.lb), part: None, wire: Some(j) });
    }
    let mut bom: BTreeMap<String, usize> = BTreeMap::new();
    for p in &parts {
        let mut t = p.title.clone();
        if p.ty == "resistor" {
            t = format!("{t} {} Ω", param_f(&c.components[&p.id].params, "ohms"));
        }
        *bom.entry(t).or_default() += 1;
    }
    bom.insert("Jumper wires".into(), wires.len());
    let used = parts.iter().flat_map(|p| p.pins.iter()).filter_map(|v| parse_hole(&v.hole)).map(|(col, _)| col).max().unwrap_or(0).max(colcount).max(max_reserved);
    Ok(BbLayout { columns_used: used, parts, wires, steps, bom: bom.into_iter().collect(), has_pi: pi.is_some() })
}

// ================================================================================================ two-way editing
/// Remember where every part sits right now (so later layouts keep it).
pub fn freeze(lay: &BbLayout) -> BTreeMap<String, Vec<(String, String)>> {
    lay.parts.iter().filter(|p| p.inserted).map(|p| (p.id.clone(), p.pins.iter().map(|v| (v.port.clone(), v.hole.clone())).collect())).collect()
}

fn strip_of(hole: &str) -> Option<usize> {
    parse_hole(hole).map(|(c, r)| strip_key(c, r))
}

/// Ports (as "comp.port") that share a strip, as unordered pairs.
fn co_strip_pairs(pins: &[(String, String)]) -> std::collections::BTreeSet<(String, String)> {
    let mut out = std::collections::BTreeSet::new();
    for i in 0..pins.len() {
        for j in i + 1..pins.len() {
            if pins[i].1 == pins[j].1 || pins[i].0 == pins[j].0 {
                continue;
            }
            if let (Some(a), Some(b)) = (strip_of(&pins[i].1), strip_of(&pins[j].1)) {
                if a == b {
                    let (x, y) = if pins[i].0 < pins[j].0 { (pins[i].0.clone(), pins[j].0.clone()) } else { (pins[j].0.clone(), pins[i].0.clone()) };
                    out.insert((x, y));
                }
            }
        }
    }
    out
}

fn all_pins(lay: &BbLayout) -> Vec<(String, String)> {
    lay.parts.iter().filter(|p| p.inserted).flat_map(|p| p.pins.iter().map(move |v| (format!("{}.{}", p.id, v.port), v.hole.clone()))).collect()
}

/// After `moves` (comp -> new pin holes), rewire the schematic so it matches the strips (plug two legs into one column
/// and they are wired together; pull one out and that wire goes).  Also freezes the layout so nothing else moves.
fn apply_board_edit(c: &mut Circuit, lay: &BbLayout, moves: &BTreeMap<String, Vec<(String, String)>>) -> String {
    let before = all_pins(lay);
    let after: Vec<(String, String)> = before
        .iter()
        .map(|(ep, h)| {
            let (cid, port) = crate::model::split_ep(ep);
            let nh = moves.get(cid).and_then(|v| v.iter().find(|(p, _)| p == port)).map(|x| x.1.clone()).unwrap_or_else(|| h.clone());
            (ep.clone(), nh)
        })
        .collect();
    let (old_pairs, new_pairs) = (co_strip_pairs(&before), co_strip_pairs(&after));
    let mut added = 0;
    let mut removed = 0;
    for (a, b) in new_pairs.difference(&old_pairs) {
        if c.add_wire(a, b).is_some() {
            added += 1;
        }
    }
    for (a, b) in old_pairs.difference(&new_pairs) {
        let before_len = c.wires.len();
        c.wires.retain(|_, w| !((w.a == *a && w.b == *b) || (w.a == *b && w.b == *a)));
        removed += before_len - c.wires.len();
    }
    // freeze the arrangement
    let mut frozen = freeze(lay);
    for (k, v) in moves {
        frozen.insert(k.clone(), v.clone());
    }
    c.board = frozen;
    match (added, removed) {
        (0, 0) => "Moved.".into(),
        (a, 0) => format!("Moved. {a} new connection(s) made in the schematic."),
        (0, r) => format!("Moved. {r} connection(s) removed from the schematic."),
        (a, r) => format!("Moved. {a} connection(s) made, {r} removed in the schematic."),
    }
}

/// Move a part on the board by whole columns / rows (all legs together).
pub fn move_part(c: &mut Circuit, lay: &BbLayout, id: &str, dcol: i32, drow: i32) -> Result<String, String> {
    let part = lay.parts.iter().find(|p| p.id == id && p.inserted).ok_or("that part is not on the board")?;
    let mut new = vec![];
    for v in &part.pins {
        let (col, row) = parse_hole(&v.hole).ok_or("bad hole")?;
        let nc = col as i32 + dcol;
        let nr = "abcdefghij".find(row).unwrap() as i32 + drow;
        if !(1..=COLS as i32).contains(&nc) || !(0..10).contains(&nr) {
            return Err("There is no room there.".into());
        }
        new.push((v.port.clone(), format!("{nc}{}", "abcdefghij".chars().nth(nr as usize).unwrap())));
    }
    let mut seen = std::collections::HashSet::new();
    let others: std::collections::HashSet<String> = lay.parts.iter().filter(|p| p.inserted && p.id != id).flat_map(|p| p.pins.iter().map(|v| v.hole.clone())).collect();
    for (_, h) in &new {
        if !seen.insert(h.clone()) || others.contains(h) {
            return Err("A hole there is already taken.".into());
        }
    }
    Ok(apply_board_edit(c, lay, &BTreeMap::from([(id.to_string(), new)])))
}

/// Put a new part on the board with its first leg at `hole` (legs go along the row, two columns apart).
pub fn place_part(c: &mut Circuit, lay: &BbLayout, ty: &str, hole: &str) -> Result<String, String> {
    let def = catalog::part(ty).ok_or("unknown part")?;
    if !INSERT.contains(&ty) {
        let id = c.add_component(ty, 0.0, 0.0, None, None, None).ok_or("could not add")?;
        let _ = id;
        return Ok("Added beside the board: connect its pins with jumper wires.".into());
    }
    let (col, row) = parse_hole(hole).ok_or("drop it on the board")?;
    let occupied: std::collections::HashSet<String> = lay.parts.iter().filter(|p| p.inserted).flat_map(|p| p.pins.iter().map(|v| v.hole.clone())).collect();
    let mut holes = vec![];
    for (i, q) in def.ports.iter().enumerate() {
        let nc = col + i * 2;
        let h = format!("{nc}{row}");
        if nc > COLS || occupied.contains(&h) {
            return Err("There is no room for the whole part there. Try another spot.".into());
        }
        holes.push((q.name.clone(), h));
    }
    let id = c.add_component(ty, 0.0, 0.0, None, None, None).ok_or("could not add")?;
    // give it a sensible schematic position: after the others
    let (mx, my) = c.components.values().filter(|x| x.id != id && x.ty != "rpi").fold((0.0f32, 0.0f32), |a, x| (a.0.max(x.x), a.1.max(x.y)));
    if let Some(comp) = c.components.get_mut(&id) {
        comp.x = (mx + 120.0).min(900.0);
        comp.y = my;
    }
    let msg = {
        // include the new part in `lay` for the diff: it had no pins before
        let before = all_pins(lay);
        let mut after = before.clone();
        for (p, h) in &holes {
            after.push((format!("{id}.{p}"), h.clone()));
        }
        let (old_pairs, new_pairs) = (co_strip_pairs(&before), co_strip_pairs(&after));
        let mut added = 0;
        for (a, b) in new_pairs.difference(&old_pairs) {
            if c.add_wire(a, b).is_some() {
                added += 1;
            }
        }
        let mut frozen = freeze(lay);
        frozen.insert(id.clone(), holes);
        c.board = frozen;
        if added > 0 { format!("Added. {added} connection(s) made in the schematic.") } else { "Added.".to_string() }
    };
    Ok(msg)
}

/// The schematic endpoint ("comp.port") a board node stands for: a Pi pin, a module pin, a rail, or a strip with a leg in it.
pub fn node_endpoint(c: &Circuit, lay: &BbLayout, node: &str) -> Option<String> {
    if let Some(p) = node.strip_prefix("pi:") {
        return c.pi().map(|pi| format!("{pi}.{p}"));
    }
    if let Some(m) = node.strip_prefix("m:") {
        return Some(m.to_string());
    }
    if let Some((r, _)) = node.split_once(':') {
        let port = match r { "T-" => "GND_6", "T+" => "3V3_1", "B+" => "5V_2", _ => return None };
        return c.pi().map(|pi| format!("{pi}.{port}"));
    }
    let key = strip_of(node)?;
    all_pins(lay).into_iter().find(|(_, h)| strip_of(h) == Some(key)).map(|(ep, _)| ep)
}

/// Draw a connection between two board nodes: adds the schematic wire.
pub fn connect_nodes(c: &mut Circuit, lay: &BbLayout, a: &str, b: &str) -> Result<String, String> {
    let ea = node_endpoint(c, lay, a).ok_or("Put a part's leg in that column first, then connect to it.")?;
    let eb = node_endpoint(c, lay, b).ok_or("Put a part's leg in that column first, then connect to it.")?;
    if ea == eb {
        return Err("That is the same spot.".into());
    }
    c.board = freeze(lay);
    c.add_wire(&ea, &eb).map(|_| format!("Connected {ea} to {eb}.")).ok_or_else(|| "They are already connected, or the pins do not exist.".to_string())
}

/// Remove a jumper: disconnects the Pi / module pin it serves.
pub fn remove_jumper(c: &mut Circuit, lay: &BbLayout, idx: usize) -> Result<String, String> {
    let w = lay.wires.get(idx).ok_or("no such wire")?;
    let node = [&w.a, &w.b].into_iter().find(|h| h.starts_with("pi:") || h.starts_with("m:")).ok_or("This little wire only joins two strips of the same connection. Change the parts instead.")?;
    let ep = node_endpoint(c, lay, node).ok_or("cannot find that pin")?;
    c.board = freeze(lay);
    let before = c.wires.len();
    c.wires.retain(|_, x| x.a != ep && x.b != ep);
    Ok(format!("Removed {} wire(s) at {ep}.", before - c.wires.len()))
}

/// Rebuild connectivity from the physical layout; return differences from the schematic (empty = identical).
pub fn verify(lay: &BbLayout, c: &Circuit) -> Vec<String> {
    let nets = Nets::new(c);
    let mut parent: HashMap<String, String> = HashMap::new();
    fn find(p: &mut HashMap<String, String>, x: &str) -> String {
        p.entry(x.to_string()).or_insert_with(|| x.to_string());
        let mut r = x.to_string();
        while p[&r] != r {
            r = p[&r].clone();
        }
        r
    }
    fn union(p: &mut HashMap<String, String>, a: &str, b: &str) {
        let (ra, rb) = (find(p, a), find(p, b));
        if ra != rb {
            p.insert(ra, rb);
        }
    }
    let node = |h: &str| -> String {
        if h.starts_with("pi:") || h.starts_with("m:") {
            return h.to_string();
        }
        if let Some((r, _)) = h.split_once(':') {
            return format!("R:{r}");
        }
        let (col, row) = split_last(h);
        format!("S{col}{}", if "abcde".contains(row) { 'T' } else { 'B' })
    };
    for w in &lay.wires {
        union(&mut parent, &node(&w.a), &node(&w.b));
    }
    for p in &lay.parts {
        for v in &p.pins {
            union(&mut parent, &format!("ep:{}.{}", p.id, v.port), &node(&v.hole));
        }
    }
    if let Some(pi) = c.pi() {
        for q in pins::pins() {
            union(&mut parent, &format!("ep:{pi}.{}", q.port), &format!("pi:{}", q.port));
            if q.kind != PinKind::Gpio {
                union(&mut parent, &format!("pi:{}", q.port), &format!("pi:{}", canon(q.kind)));
            }
        }
    }
    let mut problems = vec![];
    let mut roots: HashMap<String, String> = HashMap::new();
    for (net, members) in &nets.members {
        let rs: std::collections::BTreeSet<String> = members.iter().map(|m| find(&mut parent, &format!("ep:{m}"))).collect();
        if rs.len() > 1 {
            problems.push(format!("Not connected on the breadboard but connected in the schematic: {}", members.iter().take(4).cloned().collect::<Vec<_>>().join(", ")));
        }
        for r in rs {
            if let Some(prev) = roots.get(&r) {
                if prev != net {
                    problems.push(format!("Short on the breadboard: {} would touch {}", members.iter().take(3).cloned().collect::<Vec<_>>().join(", "), nets.members[prev].iter().take(3).cloned().collect::<Vec<_>>().join(", ")));
                }
            }
            roots.insert(r, net.clone());
        }
    }
    problems
}

/// A printable build guide (Markdown) from the layout.
pub fn guide_markdown(title: &str, lay: &BbLayout, problems: &[String]) -> String {
    let mut s = format!("# Breadboard guide: {title}\n\n## You need\n");
    for (k, n) in &lay.bom {
        s.push_str(&format!("- {n} × {k}\n"));
    }
    s.push_str("\n## Steps\n");
    for (i, st) in lay.steps.iter().enumerate() {
        s.push_str(&format!("{}. {}\n", i + 1, st.text));
    }
    s.push_str(&format!("\n_Check: {}_\n", if problems.is_empty() { "this layout matches the schematic.".to_string() } else { problems.join("; ") }));
    s
}
