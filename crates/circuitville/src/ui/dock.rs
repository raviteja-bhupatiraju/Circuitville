//! Docking: every panel is a tab that lives in one pane (Left, Right, Bottom, Main) or floats in its own window.
//! Tabs are dragged between panes; while a tab is being dragged, drop zones appear over the window. The layout is saved
//! to `~/.circuitville/dock.json`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Panel {
    Parts,
    Inspector,
    Lesson,
    Docs,
    Assistant,
    Code,
    Console,
    Problems,
    Pins,
    Bus,
    Scope,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Pane {
    Left,
    Right,
    Bottom,
    Main,
    Float,
}

impl Panel {
    pub const ALL: [Panel; 11] = [Panel::Parts, Panel::Inspector, Panel::Lesson, Panel::Docs, Panel::Assistant, Panel::Code, Panel::Console, Panel::Problems, Panel::Pins, Panel::Bus, Panel::Scope];

    pub fn title(self) -> &'static str {
        match self {
            Panel::Parts => "Parts",
            Panel::Inspector => "Inspector",
            Panel::Lesson => "Lesson",
            Panel::Docs => "Docs",
            Panel::Assistant => "Assistant",
            Panel::Code => "main.py",
            Panel::Console => "Console",
            Panel::Problems => "Problems",
            Panel::Pins => "GPIO pins",
            Panel::Bus => "I²C bus",
            Panel::Scope => "Scope",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Panel::Parts => "Every part you can add. Click or drag one onto the canvas",
            Panel::Inspector => "Details and settings of the part you clicked",
            Panel::Lesson => "Step-by-step help for this project",
            Panel::Docs => "Short explanations of electronics ideas",
            Panel::Assistant => "Chat with a helper that can build circuits for you",
            Panel::Code => "The Python program the Pi runs",
            Panel::Console => "Messages your program prints",
            Panel::Problems => "Mistakes and warnings, with help to fix them",
            Panel::Pins => "Live state of the Pi's pins",
            Panel::Bus => "Messages sent over the I²C wires to chips",
            Panel::Scope => "Voltages and currents drawn over time",
        }
    }

    pub fn home(self) -> Pane {
        match self {
            Panel::Parts => Pane::Left,
            Panel::Inspector | Panel::Lesson | Panel::Docs | Panel::Assistant => Pane::Right,
            _ => Pane::Bottom,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    left: Vec<Panel>,
    right: Vec<Panel>,
    bottom: Vec<Panel>,
    main: Vec<Panel>,
    float: Vec<Panel>,
    active: Vec<(Pane, Panel)>,
    /// panel that is being dragged by its tab (not saved)
    #[serde(skip)]
    pub dragging: Option<Panel>,
}

impl Default for Dock {
    fn default() -> Dock {
        let mut d = Dock { left: vec![], right: vec![], bottom: vec![], main: vec![], float: vec![], active: vec![], dragging: None };
        for p in Panel::ALL {
            d.list_mut(p.home()).push(p);
        }
        d.active = vec![(Pane::Left, Panel::Parts), (Pane::Right, Panel::Inspector), (Pane::Bottom, Panel::Code)];
        d
    }
}

fn path() -> std::path::PathBuf {
    crate::profile::default_root().join("dock.json")
}

impl Dock {
    pub fn load() -> Dock {
        let mut d: Dock = crate::storage::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        d.repair();
        d
    }

    pub fn save(&self) {
        let _ = super::prefs::write_atomic(&path(), serde_json::to_string_pretty(self).unwrap_or_default().as_bytes());
    }

    /// Every panel must exist exactly once (older or damaged files, new panels in newer versions).
    fn repair(&mut self) {
        for pane in [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float] {
            let mut seen = std::collections::HashSet::new();
            self.list_mut(pane).retain(|p| seen.insert(*p));
        }
        for p in Panel::ALL {
            let n = [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float].iter().filter(|q| self.list(**q).contains(&p)).count();
            if n == 0 {
                self.list_mut(p.home()).push(p);
            } else if n > 1 {
                let keep = self.pane_of(p).unwrap();
                for q in [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float] {
                    if q != keep {
                        self.list_mut(q).retain(|x| *x != p);
                    }
                }
            }
        }
        let keep: Vec<(Pane, Panel)> = self.active.iter().copied().filter(|(pane, p)| self.list(*pane).contains(p)).collect();
        self.active = keep;
    }

    pub fn list(&self, pane: Pane) -> &Vec<Panel> {
        match pane {
            Pane::Left => &self.left,
            Pane::Right => &self.right,
            Pane::Bottom => &self.bottom,
            Pane::Main => &self.main,
            Pane::Float => &self.float,
        }
    }

    fn list_mut(&mut self, pane: Pane) -> &mut Vec<Panel> {
        match pane {
            Pane::Left => &mut self.left,
            Pane::Right => &mut self.right,
            Pane::Bottom => &mut self.bottom,
            Pane::Main => &mut self.main,
            Pane::Float => &mut self.float,
        }
    }

    pub fn pane_of(&self, p: Panel) -> Option<Pane> {
        [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float].into_iter().find(|q| self.list(*q).contains(&p))
    }

    /// The panel shown in a pane (the pane's first tab when none was chosen).
    pub fn active(&self, pane: Pane) -> Option<Panel> {
        self.active.iter().find(|(q, _)| *q == pane).map(|(_, p)| *p).filter(|p| self.list(pane).contains(p)).or_else(|| self.list(pane).first().copied())
    }

    pub fn set_active(&mut self, pane: Pane, p: Panel) {
        self.active.retain(|(q, _)| *q != pane);
        self.active.push((pane, p));
    }

    /// Bring a panel to the front wherever it lives.
    pub fn focus(&mut self, p: Panel) {
        if let Some(pane) = self.pane_of(p) {
            self.set_active(pane, p);
        }
    }

    /// Show the main area's circuit / breadboard view again.
    pub fn show_main_view(&mut self) {
        self.active.retain(|(q, _)| *q != Pane::Main);
    }

    /// The panel occupying the main area instead of the circuit view, if any.
    pub fn main_panel_for(&self, has_project: bool) -> Option<Panel> {
        self.main_panel().filter(|p| *p != Panel::Lesson || has_project)
    }

    pub fn main_panel(&self) -> Option<Panel> {
        self.active.iter().find(|(q, _)| *q == Pane::Main).map(|(_, p)| *p).filter(|p| self.main.contains(p))
    }

    pub fn move_to(&mut self, p: Panel, pane: Pane) {
        for q in [Pane::Left, Pane::Right, Pane::Bottom, Pane::Main, Pane::Float] {
            self.list_mut(q).retain(|x| *x != p);
            self.active.retain(|(qq, x)| !(*qq == q && *x == p));
        }
        self.list_mut(pane).push(p);
        if pane != Pane::Float {
            self.set_active(pane, p);
        }
        self.save();
    }

    pub fn reset(&mut self) {
        *self = Dock::default();
        self.save();
    }
}

/// Where a dragged tab would land for a pointer position inside `screen`.
pub fn zone_at(screen: egui::Rect, p: egui::Pos2) -> Pane {
    let (w, h) = (screen.width(), screen.height());
    let rel = ((p.x - screen.min.x) / w, (p.y - screen.min.y) / h);
    if rel.0 < 0.22 {
        Pane::Left
    } else if rel.0 > 0.78 {
        Pane::Right
    } else if rel.1 > 0.70 {
        Pane::Bottom
    } else if rel.0 > 0.60 && rel.1 < 0.30 {
        Pane::Float
    } else {
        Pane::Main
    }
}

pub fn zone_rect(screen: egui::Rect, z: Pane) -> egui::Rect {
    let (w, h) = (screen.width(), screen.height());
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| egui::Rect::from_min_max(screen.min + egui::vec2(w * x0, h * y0), screen.min + egui::vec2(w * x1, h * y1));
    match z {
        Pane::Left => r(0.0, 0.0, 0.22, 1.0),
        Pane::Right => r(0.78, 0.0, 1.0, 1.0),
        Pane::Bottom => r(0.22, 0.70, 0.78, 1.0),
        Pane::Float => r(0.60, 0.0, 0.78, 0.30),
        Pane::Main => r(0.22, 0.0, 0.78, 0.70),
    }
}

pub fn zone_label(z: Pane) -> &'static str {
    match z {
        Pane::Left => "Left pane",
        Pane::Right => "Right pane",
        Pane::Bottom => "Bottom pane",
        Pane::Main => "Main area",
        Pane::Float => "Own window",
    }
}
