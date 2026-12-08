//! Developer harness: scripted screenshots (CIRCUITVILLE_SHOT=out.png CIRCUITVILLE_OPEN=project-id ...), used to check the UI headlessly.

use super::dock::{Dock, Panel};
use super::canvas::Canvas;
use crate::sim::Sim;

pub struct Shot {
    pub path: String,
    pub open: Option<String>,
    pub after: f64,
    pub run: bool,
    pub bottom: Option<String>,
    pub right: Option<String>,
    pub select: Option<String>,
    pub press: Vec<(String, f64, f64)>,
    pub set: Vec<(String, String, f64, f64)>,
    pub projects: bool,
    pub demo: bool,
    pub del: Option<String>,
    pub pins: Vec<(u8, f64, f64, f64, f64)>,
    done_pins: Vec<bool>,
    started: Option<f64>,
    requested: bool,
    ran: bool,
    done_ops: Vec<bool>,
    done_sets: Vec<bool>,
    demoed: bool,
    frames: u32,
    also_done: Vec<usize>,
}

impl Shot {
    pub fn from_env() -> Option<Shot> {
        let path = std::env::var("CIRCUITVILLE_SHOT").ok()?;
        let press: Vec<(String, f64, f64)> = std::env::var("CIRCUITVILLE_PRESS")
            .ok()
            .map(|s| s.split(',').filter_map(|p| { let mut it = p.split('@'); let id = it.next()?.to_string(); let t = it.next()?; let mut tt = t.split('-'); Some((id, tt.next()?.parse().ok()?, tt.next().and_then(|x| x.parse().ok()).unwrap_or(99999.0))) }).collect())
            .unwrap_or_default();
        let set: Vec<(String, String, f64, f64)> = std::env::var("CIRCUITVILLE_SET")
            .ok()
            .map(|s| s.split(',').filter_map(|p| { let (a, t) = p.split_once('@')?; let mut it = a.split(':'); Some((it.next()?.to_string(), it.next()?.to_string(), it.next()?.parse().ok()?, t.parse().ok()?)) }).collect())
            .unwrap_or_default();
        let pins: Vec<(u8, f64, f64, f64, f64)> = std::env::var("CIRCUITVILLE_PIN")
            .ok()
            .map(|s| s.split(',').filter_map(|p| { let v: Vec<&str> = p.split(':').collect(); Some((v.first()?.parse().ok()?, v.get(1)?.parse().ok()?, v.get(2).and_then(|x| x.parse().ok()).unwrap_or(0.0), v.get(3).and_then(|x| x.parse().ok()).unwrap_or(0.0))).map(|(a, b, c, d): (u8, f64, f64, f64)| (a, b, c, d, 0.0)) }).collect())
            .unwrap_or_default();
        let n = press.len();
        let m = set.len();
        Some(Shot {
            path,
            open: std::env::var("CIRCUITVILLE_OPEN").ok(),
            after: std::env::var("CIRCUITVILLE_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0),
            run: std::env::var("CIRCUITVILLE_RUN").is_ok(),
            bottom: std::env::var("CIRCUITVILLE_BOTTOM").ok(),
            right: std::env::var("CIRCUITVILLE_RIGHT").ok(),
            select: std::env::var("CIRCUITVILLE_SELECT").ok(),
            press,
            set,
            projects: std::env::var("CIRCUITVILLE_PROJECTS").is_ok(),
            demo: std::env::var("CIRCUITVILLE_DEMO").is_ok(),
            del: std::env::var("CIRCUITVILLE_DEL").ok(),
            done_pins: vec![false; pins.len()],
            pins,
            started: None,
            requested: false,
            ran: false,
            done_ops: vec![false; n * 2],
            done_sets: vec![false; m],
            demoed: false,
            frames: 0,
            also_done: vec![],
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn drive(&mut self, ctx: &egui::Context, sim: &mut Sim, canvas: &mut Canvas, dock: &mut Dock, t: f64, want_run: &mut bool, show_projects: &mut bool) {
        self.frames += 1;
        let started = *self.started.get_or_insert(t);
        let el = t - started;
        // the bottom panel is applied again after Run (which focuses the Console), so code can be shown running
        if self.frames == 3 || (self.frames == 12 && self.run) {
            match self.bottom.as_deref() {
                Some("console") => dock.focus(Panel::Console),
                Some("problems") => dock.focus(Panel::Problems),
                Some("pins") => dock.focus(Panel::Pins),
                Some("bus") => dock.focus(Panel::Bus),
                Some("scope") => dock.focus(Panel::Scope),
                Some("code") => dock.focus(Panel::Code),
                _ => {}
            }
            match self.right.as_deref() {
                Some("inspector") => dock.focus(Panel::Inspector),
                Some("lesson") => dock.focus(Panel::Lesson),
                Some("docs") => dock.focus(Panel::Docs),
                Some("assistant") => dock.focus(Panel::Assistant),
                _ => {}
            }
            if let Some(s) = &self.select {
                canvas.selected = Some(s.clone());
                dock.focus(Panel::Inspector);
            }
            if self.projects {
                *show_projects = true;
            }
        }
        if self.frames == 6 && std::env::var("CIRCUITVILLE_DRAG").is_ok() {
            egui::DragAndDrop::set_payload(ctx, Panel::Console);
        }
        if self.frames == 4 {
            if let Some(d) = self.del.clone() {
                sim.edit(|c| c.remove_component(&d));
            }
        }
        if self.run && !self.ran && self.frames > 5 {
            self.ran = true;
            *want_run = true;
        }
        if self.demo && !self.demoed && self.frames > 6 {
            self.demoed = true;
            sim.start_demo();
            *want_run = sim.project.as_ref().map(|p| p.pi).unwrap_or(false);
        }
        let now = sim.clock.now();
        for (i, (id, on, off)) in self.press.clone().into_iter().enumerate() {
            if let Some(k) = sim.on_key(&id) {
                if now >= on && !self.done_ops[i * 2] {
                    self.done_ops[i * 2] = true;
                    sim.set_state(&id, &k, 1.0);
                }
                if now >= off && !self.done_ops[i * 2 + 1] {
                    self.done_ops[i * 2 + 1] = true;
                    sim.set_state(&id, &k, 0.0);
                }
            }
        }
        // CIRCUITVILLE_PIN=bcm:level[:at[:duty]]  (duty>0 => pwm at 100 Hz)
        for (i, (b, level, at, duty, _)) in self.pins.clone().into_iter().enumerate() {
            if now >= at && !self.done_pins[i] {
                self.done_pins[i] = true;
                let _ = sim.hw_setup(b, true, crate::sim::Pull::None, Some(false));
                if duty > 0.0 {
                    sim.hw_pwm(b, duty, 100.0, false);
                } else {
                    sim.hw_write(b, level > 0.5);
                }
            }
        }
        for (i, (id, key, v, at)) in self.set.clone().into_iter().enumerate() {
            if now >= at && !self.done_sets[i] {
                self.done_sets[i] = true;
                sim.set_state(&id, &key, v);
            }
        }
        ctx.request_repaint();
        // CIRCUITVILLE_ALSO="secs:path,secs:path": extra screenshots along the way (the window stays open)
        if let Ok(also) = std::env::var("CIRCUITVILLE_ALSO") {
            for (i, item) in also.split(',').enumerate() {
                let Some((secs, path)) = item.split_once(':') else { continue };
                let Ok(secs) = secs.trim().parse::<f64>() else { continue };
                if el > secs && !self.also_done.contains(&i) {
                    self.also_done.push(i);
                    let path = path.trim().to_string();
                    ctx.request_screenshot(move |img| {
                        let (w, h) = (img.size[0] as u32, img.size[1] as u32);
                        let mut buf = Vec::with_capacity((w * h * 4) as usize);
                        for p in &img.pixels {
                            buf.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]);
                        }
                        if let Some(im) = image::RgbaImage::from_raw(w, h, buf) {
                            let _ = im.save(&path);
                        }
                    });
                }
            }
        }
        if el > self.after && !self.requested {
            self.requested = true;
            let path = self.path.clone();
            let c2 = ctx.clone();
            ctx.request_screenshot(move |img| {
                let (w, h) = (img.size[0] as u32, img.size[1] as u32);
                let mut buf = Vec::with_capacity((w * h * 4) as usize);
                for p in &img.pixels {
                    buf.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]);
                }
                if let Some(im) = image::RgbaImage::from_raw(w, h, buf) {
                    let _ = im.save(&path);
                }
                c2.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }
}
