//! Quest UI: profile switcher, world map, level HUD, tutorial pager and the completion celebration.

use super::app::*;
use super::draw::glow;
use super::icons::{self, Icon};
use super::theme::*;
use crate::profile::{self, COLORS};
use crate::quest::{campaign, Level};
use crate::sim::Sim;
use egui::{pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, TextEdit};

pub struct NewProfile {
    pub name: String,
    pub color: [u8; 3],
    pub required: bool,
}

pub struct Celebration {
    pub start: f64,
    pub level_id: String,
    pub stars: u32,
    pub earned_text: Vec<(String, bool)>,
    pub bonus_text: Vec<(String, bool)>,
    pub time_s: f64,
    pub new_best: bool,
    pub first_time: bool,
    pub boss: bool,
    pub xp: u32,
    pub total_before: u32,
    pub total_after: u32,
    pub unlocked: Vec<String>,
    pub learned: Vec<String>,
    pub recap: String,
    pub has_quiz: bool,
}

pub const RANKS: &[(&str, u32)] = &[("Apprentice", 0), ("Spark", 10), ("Electrician", 30), ("Engineer", 60), ("Circuit Wizard", 100), ("Legend", 150)];

pub fn rank_of(stars: u32) -> (usize, &'static str) {
    let i = RANKS.iter().rposition(|r| stars >= r.1).unwrap_or(0);
    (i, RANKS[i].0)
}

pub(super) fn pcol(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn hex(s: &str) -> Color32 {
    let h = s.trim_start_matches('#');
    if h.len() < 6 {
        return accent();
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(255);
    Color32::from_rgb(p(0), p(2), p(4))
}

fn ease_out_back(t: f32) -> f32 {
    let (c1, c3) = (1.70158f32, 2.70158f32);
    let x = t.clamp(0.0, 1.0) - 1.0;
    1.0 + c3 * x * x * x + c1 * x * x
}

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E3779B1) ^ 0x85EBCA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A bulb-shaped star that "lights up": the Circuitville twist on the usual gold star.
fn led_star(p: &egui::Painter, c: Pos2, r: f32, lit: f32, color: Color32) {
    if lit > 0.02 {
        glow(p, c, r * (1.9 + 0.5 * lit), color, lit);
    }
    // five-point star polygon
    let mut pts = vec![];
    for i in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let rr = if i % 2 == 0 { r } else { r * 0.46 };
        pts.push(c + vec2(a.cos(), a.sin()) * rr);
    }
    let dark = Color32::from_rgb(0x2a, 0x34, 0x46);
    let fill = mix(dark, color, lit);
    p.add(egui::Shape::convex_polygon(pts, fill, Stroke::new(2.0, mix(Color32::from_rgb(0x44, 0x52, 0x6a), Color32::WHITE, lit * 0.8))));
    if lit > 0.3 {
        p.circle_filled(c + vec2(-r * 0.22, -r * 0.2), r * 0.13, alpha(Color32::WHITE, 0.6 * lit));
    }
}

/// A padlock drawn with shapes (no font dependency).
pub fn lock_icon(p: &egui::Painter, c: Pos2, s: f32, col: Color32) {
    let body = Rect::from_center_size(c + vec2(0.0, s * 0.18), vec2(s * 0.9, s * 0.62));
    p.rect_filled(body, rad((s * 0.1) as u8), col);
    let r = s * 0.28;
    let mut pts = vec![];
    for i in 0..=12 {
        let a = std::f32::consts::PI + i as f32 / 12.0 * std::f32::consts::PI;
        pts.push(pos2(c.x + a.cos() * r, c.y - s * 0.13 + a.sin() * r));
    }
    p.add(egui::Shape::line(pts, Stroke::new(s * 0.12, col)));
}

fn unlocked_level(profile: &crate::profile::Profile, l: &Level) -> bool {
    campaign().prerequisites(l).iter().all(|r| profile.completed(r))
}

impl CircuitvilleApp {
    // ============================================================================================ profiles
    pub fn profile_chip(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.profiles.active().cloned() else { return };
        let (_, rank) = rank_of(p.total_stars());
        ui.menu_button(
            RichText::new(format!("{}  ★{}", p.name, p.total_stars())).color(pal().text),
            |ui| {
                ui.set_min_width(250.0);
                ui.label(RichText::new("WHO'S PLAYING?").size(10.5).strong().color(pal().faint));
                let mut switch = None;
                for (i, q) in self.profiles.list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 13.0, pcol(q.color));
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, q.initial(), FontId::proportional(14.0), Color32::from_rgb(0x08, 0x12, 0x1c));
                        let sel = i == self.profiles.active;
                        if resp.clicked() || ui.add(egui::Button::new(RichText::new(&q.name).strong().color(if sel { accent() } else { pal().text })).fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).clicked() {
                            switch = Some(i);
                        }
                        ui.label(RichText::new(format!("★{} · {}", q.total_stars(), rank_of(q.total_stars()).1)).size(11.5).color(pal().muted));
                    });
                }
                if let Some(i) = switch {
                    self.profiles.select(i);
                    self.progress = self.profiles.active().map(|p| p.projects_done.iter().cloned().collect()).unwrap_or_default();
                    self.quest_leave_request = true;
                    ui.close();
                }
                ui.separator();
                if ui.button("＋  New profile…").clicked() {
                    self.new_profile = Some(NewProfile { name: String::new(), color: COLORS[self.profiles.list.len() % COLORS.len()], required: false });
                    ui.close();
                }
                if self.profiles.list.len() > 1 && ui.add(egui::Button::new(RichText::new(format!("Delete “{}”…", p.name)).color(red()))).clicked() {
                    self.delete_profile_confirm = true;
                    ui.close();
                }
                ui.label(RichText::new(format!("Rank: {rank}")).size(11.5).color(pal().faint));
            },
        );
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 12.0, pcol(p.color));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, p.initial(), FontId::proportional(14.0), Color32::from_rgb(0x08, 0x12, 0x1c));
    }

    pub fn profile_windows(&mut self, ctx: &egui::Context) {
        let mut create: Option<(String, [u8; 3])> = None;
        let mut close = false;
        if let Some(np) = self.new_profile.as_mut() {
            let required = np.required;
            let mut open = true;
            egui::Window::new(RichText::new(if required { "Hi! I'm Circuitville. Who are you?" } else { "New player" }).size(17.0).strong())
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, -40.0))
                .show(ctx, |ui| {
                    ui.set_min_width(340.0);
                    ui.label(RichText::new(if required { "Pick a name and a colour. Your stars and streak are saved under it." } else { "Each player has their own stars and progress." }).color(pal().muted));
                    ui.add_space(6.0);
                    let r = super::code::EditMenu::edit_menu(ui.add(TextEdit::singleline(&mut np.name).hint_text("Your name (or just press Start)").desired_width(f32::INFINITY).font(FontId::proportional(18.0))));
                    if required && np.name.is_empty() {
                        r.request_focus();
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("PICK A COLOUR").size(10.5).strong().color(pal().faint));
                    ui.horizontal(|ui| {
                        for c in COLORS {
                            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                            ui.painter().circle_filled(rect.center(), 13.0, pcol(c));
                            if np.color == c {
                                ui.painter().circle_stroke(rect.center(), 16.0, Stroke::new(2.0, Color32::WHITE));
                            }
                            if resp.clicked() {
                                np.color = c;
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let ok = true;
                        if ui.add_enabled(ok, egui::Button::new(RichText::new("Start playing").strong().color(Color32::from_rgb(0x04, 0x1f, 0x16))).fill(accent()).corner_radius(rad(16)).min_size(vec2(0.0, 32.0))).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                            create = Some((if np.name.trim().is_empty() { "Player".to_string() } else { np.name.trim().to_string() }, np.color));
                        }
                        if !required && ghost_button(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if !open && !required {
                close = true;
            }
        }
        if let Some((n, c)) = create {
            let first_player = self.profiles.list.is_empty();
            self.profiles.create(&n, c);
            self.progress = Default::default();
            self.new_profile = None;
            self.quest_leave_request = true;
            if first_player {
                // a brand-new player goes straight into the first level: playing is the best introduction
                self.pending_quest = campaign().levels.first().and_then(|w| w.first());
            }
        } else if close {
            self.new_profile = None;
        }
        if self.delete_profile_confirm {
            let name = self.profiles.active().map(|p| p.name.clone()).unwrap_or_default();
            egui::Window::new(RichText::new("Delete profile?").strong()).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, -40.0)).show(ctx, |ui| {
                ui.label(format!("All stars and progress of “{name}” will be lost. This cannot be undone."));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Delete").color(Color32::WHITE)).fill(Color32::from_rgb(0x9a, 0x2a, 0x36))).clicked() {
                        let i = self.profiles.active;
                        self.profiles.delete(i);
                        self.progress = self.profiles.active().map(|p| p.projects_done.iter().cloned().collect()).unwrap_or_default();
                        self.delete_profile_confirm = false;
                        self.quest_leave_request = true;
                    }
                    if ghost_button(ui, "Keep it").clicked() {
                        self.delete_profile_confirm = false;
                    }
                });
            });
        }
    }

    // ============================================================================================ world map
    pub fn quest_window(&mut self, ctx: &egui::Context) {
        if !self.show_quest {
            return;
        }
        let Some(profile) = self.profiles.active().cloned() else { return };
        let camp = campaign();
        let mut open = true;
        let mut play: Option<&'static Level> = None;
        let total = profile.total_stars();
        let (ri, rname) = rank_of(total);
        let screen = ctx.content_rect().size();
        let max_body = (screen.y - 250.0).max(180.0);
        egui::Window::new(RichText::new("Quest").size(18.0).strong().color(pal().amber))
            .open(&mut open)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_size(vec2(940.0_f32.min(screen.x - 40.0), 640.0_f32.min(screen.y - 40.0)))
            .max_size(vec2(screen.x - 20.0, screen.y - 20.0))
            .min_width(560.0_f32.min(screen.x - 40.0))
            .show(ctx, |ui| {
                // header: player, rank and progress to the next rank
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 20.0, pcol(profile.color));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, profile.initial(), FontId::proportional(22.0), Color32::from_rgb(0x08, 0x12, 0x1c));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&profile.name).size(17.0).strong().color(pal().strong));
                        ui.label(RichText::new(format!("{rname}  ·  ★ {total}")).color(pal().amber));
                    });
                    ui.add_space(20.0);
                    if let Some(next) = RANKS.get(ri + 1) {
                        let from = RANKS[ri].1;
                        let frac = (total - from) as f32 / (next.1 - from) as f32;
                        let (r, _) = ui.allocate_exact_size(vec2(220.0, 10.0), Sense::hover());
                        ui.painter().rect_filled(r, 5.0, pal().bg3);
                        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * frac, r.height())), 5.0, pal().amber);
                        ui.label(RichText::new(format!("{} more ★ to {}", next.1 - total, next.0)).size(12.0).color(pal().muted));
                    } else {
                        ui.label(RichText::new("Top rank reached!").color(accent()));
                    }
                });
                ui.add_space(4.0);
                self.progress_header(ui, &profile);
                let skills = profile.skills();
                if !skills.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("SKILLS").size(10.5).strong().color(pal().faint));
                        for (k, n) in skills.iter().take(10) {
                            ui.label(RichText::new(format!("{}{}", k.replace('-', " "), if *n > 1 { format!(" ×{n}") } else { String::new() })).size(11.5).color(pal().blue));
                        }
                    });
                }
                ui.add_space(6.0);
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(max_body).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // world list
                    ui.vertical(|ui| {
                        ui.set_width(230.0);
                        for (wi, w) in camp.worlds.iter().enumerate() {
                            let col = hex(&w.color);
                            let got: u32 = camp.levels[wi].iter().map(|l| profile.quest.get(&l.id).map(|r| r.stars).unwrap_or(0)).sum();
                            let max = camp.levels[wi].len() as u32 * 3;
                            let locked = total < w.requires_stars;
                            let sel = self.quest_world == wi;
                            egui::Frame::new().fill(if sel { pal().bg3 } else { pal().bg2 }).stroke(Stroke::new(if sel { 1.5 } else { 1.0 }, if sel { col } else { pal().line })).corner_radius(rad(12)).inner_margin(Margin::symmetric(10, 8)).outer_margin(Margin::symmetric(0, 3)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let resp = ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 17.0, if locked { pal().bg3 } else { alpha(col, 0.25) });
                                    ui.painter().circle_stroke(r.center(), 17.0, Stroke::new(2.0, if locked { pal().faint } else { col }));
                                    if locked { lock_icon(ui.painter(), r.center(), 17.0, pal().faint); } else { ui.painter().text(r.center(), Align2::CENTER_CENTER, w.icon.clone(), FontId::proportional(16.0), col); }
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&w.title).strong().color(if locked { pal().muted } else { pal().strong }));
                                        ui.label(RichText::new(if locked { format!("Needs ★{}", w.requires_stars) } else { format!("★ {got}/{max}") }).size(11.5).color(pal().muted));
                                    });
                                });
                                if resp.response.interact(Sense::click()).clicked() && !locked {
                                    self.quest_world = wi;
                                    self.quest_selected = None;
                                }
                            });
                        }
                    });
                    ui.add_space(10.0);
                    // level path
                    let wi = self.quest_world.min(camp.worlds.len().saturating_sub(1));
                    let w = &camp.worlds[wi];
                    let col = hex(&w.color);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&w.title).size(20.0).strong().color(col));
                        ui.label(RichText::new(&w.tagline).color(pal().muted));
                        ui.add_space(4.0);
                        let levels = &camp.levels[wi];
                        // the first level you can play and have not finished is "up next"
                        let next_idx = levels.iter().position(|l| unlocked_level(&profile, l) && !profile.completed(&l.id));
                        if self.quest_selected.as_ref().and_then(|id| camp.find(id)).map(|l| l.world != w.id).unwrap_or(true) {
                            if let Some(i) = next_idx {
                                self.quest_selected = Some(levels[i].id.clone());
                            }
                        }
                        let per_row = 5usize;
                        let (cell_w, cell_h) = (118.0, 112.0);
                        let rows = levels.len().div_ceil(per_row);
                        let (area, _) = ui.allocate_exact_size(vec2(per_row as f32 * cell_w, rows as f32 * cell_h + 8.0), Sense::hover());
                        let pos_of = |i: usize| -> Pos2 {
                            let (row, c) = (i / per_row, i % per_row);
                            let c = if row % 2 == 1 { per_row - 1 - c } else { c }; // snake path
                            pos2(area.min.x + cell_w * (c as f32 + 0.5), area.min.y + cell_h * (row as f32 + 0.5))
                        };
                        let p = ui.painter();
                        for i in 1..levels.len() {
                            let done = profile.completed(&levels[i - 1].id);
                            p.line_segment([pos_of(i - 1), pos_of(i)], Stroke::new(if done { 4.0 } else { 3.0 }, if done { alpha(col, 0.8) } else { Color32::from_rgb(0x2a, 0x35, 0x48) }));
                        }
                        for (i, l) in levels.iter().enumerate() {
                            let c = pos_of(i);
                            let res = profile.quest.get(&l.id);
                            let open_ = unlocked_level(&profile, l);
                            let stars = res.map(|r| r.stars).unwrap_or(0);
                            let boss = l.kind == "boss";
                            let r = if boss { 30.0 } else { 24.0 };
                            let rect = Rect::from_center_size(c, vec2(r * 2.0 + 10.0, r * 2.0 + 10.0));
                            let resp = ui.interact(rect, egui::Id::unique(("lvl", &l.id)), if open_ { Sense::click() } else { Sense::hover() });
                            let p = ui.painter();
                            let sel = self.quest_selected.as_deref() == Some(&l.id);
                            if open_ && stars == 0 {
                                let ph = ((ui.input(|i| i.time) * 1.8).sin() as f32 * 0.5 + 0.5) * 0.5;
                                p.circle_stroke(c, r + 5.0 + 4.0 * ph, Stroke::new(2.0, alpha(col, 0.5 - 0.3 * ph)));
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
                            }
                            p.circle_filled(c, r, if !open_ { Color32::from_rgb(0x1a, 0x22, 0x30) } else if stars > 0 { alpha(col, 0.28) } else { pal().bg3 });
                            p.circle_stroke(c, r, Stroke::new(if sel || resp.hovered() { 3.5 } else { 2.5 }, if !open_ { Color32::from_rgb(0x34, 0x40, 0x55) } else { col }));
                            if !open_ {
                                lock_icon(p, c, 20.0, pal().faint);
                            } else {
                                let label = if boss { "♛".to_string() } else { (i + 1).to_string() };
                                p.text(c, Align2::CENTER_CENTER, label, FontId::proportional(if boss { 24.0 } else { 18.0 }), Color32::WHITE);
                            }
                            for s in 0..3 {
                                led_star(p, c + vec2((s as f32 - 1.0) * 15.0, r + 14.0), 6.0, if (s as u32) < stars { 1.0 } else { 0.0 }, pal().amber);
                            }
                            let short: String = if l.title.chars().count() > 17 { l.title.chars().take(16).collect::<String>() + "…" } else { l.title.clone() };
                            p.text(c + vec2(0.0, r + 31.0), Align2::CENTER_CENTER, short, FontId::proportional(12.0), if open_ { pal().muted } else { pal().faint });
                            if next_idx == Some(i) {
                                let tag = Rect::from_center_size(c + vec2(0.0, -r - 14.0), vec2(58.0, 18.0));
                                p.rect_filled(tag, rad(9), col);
                                p.text(tag.center(), Align2::CENTER_CENTER, "UP NEXT", FontId::proportional(10.0), Color32::from_rgb(0x08, 0x12, 0x1c));
                            }
                            if resp.clicked() {
                                self.quest_selected = Some(l.id.clone());
                            }
                            resp.on_hover_text(&l.title);
                        }
                        // selected level card
                        ui.add_space(4.0);
                        if let Some(l) = self.quest_selected.as_ref().and_then(|id| camp.find(id)).filter(|l| l.world == w.id) {
                            let res = profile.quest.get(&l.id).cloned();
                            theme_card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&l.title).size(17.0).strong().color(pal().strong));
                                            ui.label(RichText::new(l.kind.to_uppercase()).size(10.5).strong().color(col));
                                        });
                                        ui.label(RichText::new(&l.story).italics().color(pal().muted));
                                        if !l.teaches.is_empty() {
                                            ui.label(RichText::new(format!("You will learn: {}", l.teaches.iter().map(|t| t.replace('-', " ")).collect::<Vec<_>>().join(", "))).size(12.5).color(pal().blue));
                                        }
                                        if let Some(r) = &res {
                                            ui.label(RichText::new(format!("Best so far: {} of 3 stars · {:.0} seconds{}", r.stars, r.best_time_s, if r.hints_used > 0 { format!(" · {} hint{} used", r.hints_used, if r.hints_used == 1 { "" } else { "s" }) } else { String::new() })).size(12.0).color(pal().amber));
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if pill_button(ui, if res.is_some() { "Play again" } else { "Play this level" }, accent(), pal().on_accent).clicked() {
                                            play = Some(l);
                                        }
                                    });
                                });
                            });
                        } else {
                            ui.label(RichText::new("Pick a level to see what it is about.").color(pal().faint));
                        }
                    });
                });
                });
            });
        if !open {
            self.show_quest = false;
        }
        if let Some(l) = play {
            self.pending_quest = Some(l);
            self.show_quest = false;
        }
    }

    // ============================================================================================ tutorial pager
    pub fn tutorial_window(&mut self, ctx: &egui::Context) {
        if !self.tutorial_open {
            return;
        }
        let Some(level) = self.quest.as_ref().map(|q| q.level) else {
            self.tutorial_open = false;
            return;
        };
        let steps = &level.tutorial;
        if steps.is_empty() {
            self.tutorial_open = false;
            return;
        }
        let page = self.tutorial_page.min(steps.len() - 1);
        let world_col = campaign().worlds.iter().find(|w| w.id == level.world).map(|w| hex(&w.color)).unwrap_or(accent());
        let mut done = false;
        egui::Window::new(RichText::new(format!("{}", level.title)).size(17.0).strong().color(world_col))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, -30.0))
            .show(ctx, |ui| {
                ui.set_width(480.0);
                if !level.story.is_empty() {
                    ui.label(RichText::new(&level.story).italics().color(pal().muted));
                    ui.add_space(4.0);
                }
                ui.label(RichText::new(format!("LESSON {} OF {}", page + 1, steps.len())).size(10.5).strong().color(pal().faint));
                ui.label(RichText::new(&steps[page].title).size(18.0).strong().color(pal().strong));
                ui.add_space(4.0);
                super::md::render(ui, &steps[page].text);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for i in 0..steps.len() {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), if i == page { 5.0 } else { 3.5 }, if i == page { world_col } else { pal().faint });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if page + 1 < steps.len() {
                            if pill_button(ui, "Next  →", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                                self.tutorial_page += 1;
                            }
                        } else if pill_button(ui, "Let's go!", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                            done = true;
                        }
                        if page > 0 && ghost_button(ui, "Back").clicked() {
                            self.tutorial_page -= 1;
                        }
                        if ghost_button(ui, "Skip").clicked() {
                            done = true;
                        }
                    });
                });
            });
        if done {
            self.tutorial_open = false;
            let id = level.id.clone();
            if let Some(p) = self.profiles.active_mut() {
                p.tutorials_seen.insert(id);
            }
            self.profiles.save_active();
        }
    }

    // ============================================================================================ HUD
    pub fn quest_hud(&mut self, ctx: &egui::Context, canvas_rect: Rect, sim: &Sim) {
        let Some(q) = self.quest.as_mut() else { return };
        let level = q.level;
        let camp = campaign();
        let wi = camp.worlds.iter().position(|w| w.id == level.world).unwrap_or(0);
        let col = hex(&camp.worlds[wi].color);
        let idx = camp.levels[wi].iter().position(|l| l.id == level.id).unwrap_or(0);
        let mut exit = false;
        let mut restart = false;
        let mut tut = false;
        let mut submit: Option<f64> = None;
        let mut solve_request = false;
        let collapsed = self.hud_collapsed;
        let mut toggle = false;
        let done_n = q.goal_done.iter().filter(|d| **d).count();
        let total_n = q.goal_done.len();
        egui::Area::new(egui::Id::unique("quest_hud")).fixed_pos(canvas_rect.min + vec2(14.0, 56.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            if collapsed {
                // a small pill: the level name and how many goals are done
                egui::Frame::new().fill(alpha(pal().bg1, 0.96)).stroke(Stroke::new(1.5, alpha(col, 0.7))).corner_radius(rad(18)).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&level.title).strong().color(pal().strong));
                        ui.label(RichText::new(format!("Goals {done_n}/{total_n}")).color(col));
                        if ui.small_button("Show").on_hover_text("Show the goals").clicked() {
                            toggle = true;
                        }
                    });
                });
                return;
            }
            egui::Frame::new().fill(alpha(pal().bg1, 0.96)).stroke(Stroke::new(1.5, alpha(col, 0.7))).corner_radius(rad(14)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_width(330.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}  ·  LEVEL {}", camp.worlds[wi].title.to_uppercase(), idx + 1)).size(10.5).strong().color(col));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Leave the level").clicked() {
                            exit = true;
                        }
                        if ui.small_button("Hide").on_hover_text("Shrink this card so it does not cover your circuit").clicked() {
                            toggle = true;
                        }
                        if ui.small_button("?").on_hover_text("Show the lesson again").clicked() {
                            tut = true;
                        }
                        if ui.small_button("↺").on_hover_text("Start this level over").clicked() {
                            restart = true;
                        }
                    });
                });
                ui.label(RichText::new(&level.title).size(18.0).strong().color(pal().strong));
                ui.add_space(2.0);
                super::md::render(ui, &level.briefing);
                if let Some(pr) = &level.predict {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&pr.question).strong().color(pal().amber));
                    ui.horizontal(|ui| {
                        ui.add(TextEdit::singleline(&mut self.guess_text).hint_text(format!("your guess ({})", pr.unit)).desired_width(130.0));
                        if ui.add(egui::Button::new(RichText::new("Lock in").strong()).fill(pal().amber).corner_radius(rad(12))).clicked() {
                            submit = self.guess_text.trim().replace(',', ".").parse::<f64>().ok();
                        }
                    });
                    if let Some(g) = q.guess {
                        ui.label(RichText::new(format!("Locked in: {g} {}", pr.unit)).size(12.5).color(pal().muted));
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new("GOALS").size(10.5).strong().color(pal().faint));
                for (i, g) in level.goals.iter().enumerate() {
                    let ok = q.goal_done.get(i).copied().unwrap_or(false);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        if ok {
                            ui.painter().circle_filled(r.center(), 8.0, accent());
                            icons::paint(ui.painter(), r.center(), 9.0, Icon::Check, Color32::from_rgb(0x04, 0x1f, 0x16));
                        } else {
                            ui.painter().circle_stroke(r.center(), 8.0, Stroke::new(1.6, pal().faint));
                        }
                        ui.label(RichText::new(&g.text).color(if ok { pal().muted } else { pal().strong }));
                    });
                }
                if !level.stars.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("BONUS STARS").size(10.5).strong().color(pal().faint));
                    for (i, s) in level.stars.iter().enumerate() {
                        let ok = q.bonus_done.get(i).copied().unwrap_or(false);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                            led_star(ui.painter(), r.center(), 7.0, if ok { 1.0 } else { 0.0 }, pal().amber);
                            ui.label(RichText::new(&s.text).size(13.0).color(if ok { pal().amber } else { pal().muted }));
                        });
                    }
                }
                // hints
                ui.add_space(6.0);
                for h in level.hints.iter().take(q.hints_used) {
                    ui.label(RichText::new(format!("Hint: {}", h.text)).color(pal().amber).size(13.0));
                }
                if q.hints_used < level.hints.len() {
                    let cost = level.hints[q.hints_used].cost;
                    if ghost_button(ui, if cost == 0 { "Need a hint?  (free)".to_string() } else { format!("Need a hint?  (costs ★{cost})") }).clicked() {
                        q.hints_used += 1;
                    }
                } else if q.outcome.is_none() {
                    ui.label(RichText::new("Still stuck? That is okay. Everyone gets stuck sometimes.").size(12.5).color(pal().muted));
                    if ghost_button(ui, "Show me the answer").on_hover_text("Builds the solution so you can see how it works. You still finish the level.").clicked() {
                        solve_request = true;
                    }
                }
            });
        });
        if let Some(g) = submit {
            if let Some(q) = self.quest.as_mut() {
                q.guess = Some(g);
            }
        }
        if toggle {
            self.hud_collapsed = !self.hud_collapsed;
        }
        if exit {
            self.quest_exit_request = true;
        }
        if restart {
            self.pending_quest = Some(level);
        }
        if solve_request {
            self.solve_request = true;
        }
        if tut {
            self.tutorial_open = true;
            self.tutorial_page = 0;
        }
        let _ = sim;
    }

    // ============================================================================================ quick check
    pub fn quiz_window(&mut self, ctx: &egui::Context) {
        let Some(id) = self.quiz_level.clone() else { return };
        let Some(level) = campaign().find(&id) else { return };
        let Some(q) = &level.quiz else { return };
        let mut close = false;
        let mut open = true;
        egui::Window::new(RichText::new("Quick check").size(17.0).strong().color(pal().amber)).open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 20.0)).order(egui::Order::Tooltip).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new(&q.q).size(16.0).strong().color(pal().strong));
            ui.add_space(6.0);
            let solved = self.quiz_choice == Some(q.answer);
            // authored with the right answer first; shown in a stable shuffled order so position gives nothing away
            let mut order: Vec<usize> = (0..q.options.len()).collect();
            order.sort_by_key(|i| {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (&id, i).hash(&mut h);
                h.finish()
            });
            for i in order {
                let o = &q.options[i];
                let chosen = self.quiz_choice == Some(i);
                let (fill, stroke) = if chosen && i == q.answer { (pal().accent_dim, accent()) } else if chosen { (Color32::from_rgb(0x3a, 0x1a, 0x20), red()) } else { (pal().bg2, pal().line) };
                if ui.add(egui::Button::new(RichText::new(o).size(14.0).color(pal().text)).fill(fill).stroke(Stroke::new(1.5, stroke)).corner_radius(rad(12)).min_size(vec2(ui.available_width(), 38.0))).clicked() && !solved {
                    self.quiz_choice = Some(i);
                    crate::audio::play(if i == q.answer { crate::audio::Sfx::Good } else { crate::audio::Sfx::Nudge });
                }
            }
            ui.add_space(6.0);
            match self.quiz_choice {
                Some(c) if c == q.answer => {
                    ui.label(RichText::new(format!("Yes! {}", q.why)).color(accent()));
                    if pill_button(ui, "Done  (+25 XP)", accent(), Color32::from_rgb(0x04, 0x1f, 0x16)).clicked() {
                        if let Some(p) = self.profiles.active_mut() {
                            p.quiz_done.insert(id.clone());
                        }
                        self.profiles.save_active();
                        self.progress_event(ctx.input(|i| i.time));
                        close = true;
                    }
                }
                Some(_) => {
                    ui.label(RichText::new("Not quite. That is a very common mix-up. Think about it and try another answer.").color(pal().amber));
                }
                None => {
                    ui.label(RichText::new("No pressure: you can try as many times as you like.").color(pal().muted));
                }
            }
        });
        if !open || close {
            self.quiz_level = None;
        }
    }

    // ============================================================================================ celebration
    pub fn celebration_window(&mut self, ctx: &egui::Context, t: f64) {
        let Some(c) = &self.celebration else { return };
        let el = (t - c.start) as f32;
        let screen = ctx.content_rect();
        let mut next = false;
        let mut replay = false;
        let mut to_map = false;
        let mut quiz_open = false;
        let quiz_taken = self.profiles.active().map(|p| p.quiz_done.contains(&c.level_id)).unwrap_or(false);
        let camp = campaign();
        let col = camp.find(&c.level_id).and_then(|l| camp.worlds.iter().find(|w| w.id == l.world)).map(|w| hex(&w.color)).unwrap_or(accent());
        egui::Area::new(egui::Id::unique("celebrate")).fixed_pos(screen.min).order(egui::Order::Tooltip).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            let p = ui.painter_at(rect);
            // 0. dim + shockwave from the middle of the player's circuit
            let dim = (el / 0.5).clamp(0.0, 1.0) * 0.72;
            p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 8, 14, (dim * 255.0) as u8));
            for k in 0..3 {
                let t0 = el - k as f32 * 0.18;
                if (0.0..1.3).contains(&t0) {
                    let r = t0 * rect.width() * 0.55;
                    p.circle_stroke(rect.center(), r, Stroke::new(6.0 * (1.0 - t0 / 1.3), alpha(col, 0.55 * (1.0 - t0 / 1.3))));
                }
            }
            // 1. the card slides up with an overshoot
            let slide = ease_out_back((el - 0.35) / 0.55);
            let card_w = 520.0f32.min(rect.width() - 40.0);
            let card_h = 470.0;
            let cy = rect.center().y + (1.0 - slide) * 260.0;
            let card = Rect::from_center_size(pos2(rect.center().x, cy), vec2(card_w, card_h));
            p.rect_filled(card.translate(vec2(0.0, 10.0)), rad(22), Color32::from_black_alpha(110));
            p.rect_filled(card, rad(22), pal().bg1);
            p.rect_stroke(card, rad(22), Stroke::new(2.0, alpha(col, 0.8)), egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(card.min, vec2(card.width(), 6.0)), CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 }, col);
            if slide > 0.2 {
                let title = if c.boss { "BOSS DEFEATED!" } else if c.stars == 3 { "PERFECT!" } else { "LEVEL COMPLETE!" };
                let pop = ease_out_back((el - 0.6) / 0.4);
                p.text(pos2(card.center().x, card.min.y + 44.0), Align2::CENTER_CENTER, title, FontId::proportional(30.0 * pop.max(0.1)), Color32::WHITE);
                let lvl = camp.find(&c.level_id).map(|l| l.title.clone()).unwrap_or_default();
                p.text(pos2(card.center().x, card.min.y + 76.0), Align2::CENTER_CENTER, lvl, FontId::proportional(15.0), pal().muted);
                // 2. LED stars light up one by one
                for s in 0..3u32 {
                    let t0 = 0.95 + s as f32 * 0.55;
                    let earned = s < c.stars;
                    let lit = if earned { ease_out_back((el - t0) / 0.45).max(0.0).min(1.3) } else { 0.0 };
                    let sc = pos2(card.center().x + (s as f32 - 1.0) * 100.0, card.min.y + 168.0 - if s == 1 { 14.0 } else { 0.0 });
                    led_star(&p, sc, 30.0 * (0.8 + 0.2 * lit.min(1.0)), lit.min(1.0), pal().amber);
                    if earned && el > t0 && el < t0 + 0.9 {
                        // spark burst
                        let tt = el - t0;
                        for k in 0..14u32 {
                            let a = hash(k * 7 + s * 131) * std::f32::consts::TAU;
                            let v = 70.0 + hash(k * 13 + s) * 130.0;
                            p.circle_filled(sc + vec2(a.cos(), a.sin()) * v * tt, 3.0 * (1.0 - tt / 0.9), alpha(pal().amber, 1.0 - tt / 0.9));
                        }
                    }
                    if !earned && el > t0 + 0.2 && s >= 1 {
                        let txt = c.bonus_text.get(s as usize - 1).map(|b| b.0.clone()).unwrap_or_default();
                        if !txt.is_empty() {
                            let g = p.layout(format!("Try: {txt}"), FontId::proportional(11.5), pal().muted, 120.0);
                            p.galley(sc + vec2(-g.size().x / 2.0, 42.0), g, pal().muted);
                        }
                    }
                }
                // 3. what you proved: goals tick in sequence
                let mut y = card.min.y + 250.0;
                let t_goals = 2.7f32;
                for (i, (g, ok)) in c.earned_text.iter().enumerate() {
                    let vis = ((el - (t_goals + i as f32 * 0.18)) / 0.25).clamp(0.0, 1.0);
                    if vis <= 0.0 {
                        continue;
                    }
                    p.circle_filled(pos2(card.min.x + 40.0, y), 7.0 * vis, if *ok { accent() } else { pal().faint });
                    p.text(pos2(card.min.x + 56.0, y), Align2::LEFT_CENTER, g, FontId::proportional(14.0), alpha(Color32::WHITE, vis));
                    y += 22.0;
                }
                // recap: the one idea to remember
                let rc = c.recap.clone();
                if !rc.is_empty() && el > t_goals + 0.3 {
                    let vis = ((el - t_goals - 0.3) / 0.5).clamp(0.0, 1.0);
                    let g = p.layout(format!("Remember: {rc}"), FontId::proportional(14.0), alpha(pal().amber, vis), card.width() - 60.0);
                    p.galley(pos2(card.min.x + 30.0, y + 8.0), g, pal().amber);
                }
                // 4. stars -> XP count-up, rank bar, chips
                let t_xp = t_goals + c.earned_text.len() as f32 * 0.18 + 0.2;
                let k = ((el - t_xp) / 0.9).clamp(0.0, 1.0);
                if k > 0.0 {
                    let xp_now = (c.xp as f32 * k).round() as u32;
                    p.text(pos2(card.min.x + 28.0, card.max.y - 104.0), Align2::LEFT_CENTER, format!("+{xp_now} XP"), FontId::proportional(20.0), pal().amber);
                    let (ri, rname) = rank_of(c.total_after);
                    let from = RANKS[ri].1;
                    let (to, nxt) = RANKS.get(ri + 1).map(|r| (r.1, r.0)).unwrap_or((from + 1, "max"));
                    let shown = c.total_before as f32 + (c.total_after as f32 - c.total_before as f32) * k;
                    let frac = ((shown - from as f32) / (to - from) as f32).clamp(0.0, 1.0);
                    let bar = Rect::from_min_size(pos2(card.min.x + 150.0, card.max.y - 110.0), vec2(card.width() - 180.0, 10.0));
                    p.rect_filled(bar, 5.0, pal().bg3);
                    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height())), 5.0, pal().amber);
                    p.text(pos2(bar.min.x, bar.max.y + 10.0), Align2::LEFT_CENTER, format!("{rname}  →  {nxt}"), FontId::proportional(11.5), pal().muted);
                    let mut chip_x = card.min.x + 28.0;
                    let mut row_y = card.max.y - 70.0;
                    for (label, color) in c.unlocked.iter().map(|u| (format!("Unlocked: {u}"), accent())).chain(c.learned.iter().take(1).map(|l| (format!("You learned about {}", l.replace('-', " ")), pal().text))) {
                        let wdt = p.layout_no_wrap(label.clone(), FontId::proportional(11.5), color).size().x + 11.0;
                        if chip_x + wdt > card.max.x - 20.0 {
                            chip_x = card.min.x + 28.0;
                            row_y -= 26.0;
                        }
                        super::draw::chip(&p, pos2(chip_x + wdt / 2.0, row_y), &label, 11.5, color, pal().bg2);
                        chip_x += wdt + 16.0;
                    }
                }
                if c.new_best && el > 1.2 {
                    let rib = pos2(card.max.x - 64.0, card.min.y + 38.0);
                    let rot = ease_out_back((el - 1.2) / 0.4);
                    p.text(rib, Align2::CENTER_CENTER, "NEW BEST", FontId::proportional(13.0 * rot.max(0.2)), pal().amber);
                }
            }
            // confetti: electrons, LED dots, resistor-band stripes (stateless, driven by time)
            if el > 0.3 && !crate::settings::reduce_motion() {
                let tt = el - 0.3;
                for i in 0..110u32 {
                    let delay = hash(i * 3) * 0.5;
                    let t = tt - delay;
                    if t <= 0.0 || t > 3.6 {
                        continue;
                    }
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let origin = pos2(rect.center().x + side * rect.width() * 0.42, rect.max.y - 30.0);
                    let ang = -std::f32::consts::FRAC_PI_2 - side * (0.25 + hash(i) * 0.55);
                    let sp = 520.0 + hash(i * 5 + 1) * 520.0;
                    let pos = origin + vec2(ang.cos() * sp * t, ang.sin() * sp * t + 0.5 * 880.0 * t * t);
                    let fade = (1.0 - t / 3.6).clamp(0.0, 1.0);
                    let colr = [pal().amber, accent(), pal().blue, pal().pink, Color32::from_rgb(0xb0, 0x7c, 0xff), Color32::WHITE][(i % 6) as usize];
                    let rot = t * (3.0 + hash(i * 9) * 8.0);
                    match i % 3 {
                        0 => {
                            p.circle_filled(pos, 4.0, alpha(colr, fade));
                        }
                        1 => {
                            let d = vec2(rot.cos(), rot.sin()) * 7.0;
                            p.line_segment([pos - d, pos + d], Stroke::new(4.0, alpha(colr, fade)));
                            p.line_segment([pos - d * 0.4, pos + d * 0.4], Stroke::new(4.0, alpha(Color32::BLACK, fade * 0.6)));
                        }
                        _ => {
                            glow(&p, pos, 9.0, colr, fade * 0.8);
                        }
                    }
                }
            }
            // buttons
            if el > 3.0 {
                let appear = ease_out_back((el - 3.0) / 0.4);
                let by = card.max.y - 28.0;
                let mid = card.center().x;
                let w = |s: f32| s * appear.max(0.01);
                let btn = |ui: &mut egui::Ui, center: Pos2, label: &str, primary: bool, wd: f32| -> bool {
                    let r = Rect::from_center_size(center, vec2(w(wd), w(34.0)));
                    let resp = ui.interact(r, egui::Id::unique(("cel", label)), Sense::click());
                    let pulse = if primary { ((el * 3.0).sin() * 0.5 + 0.5) * 0.15 } else { 0.0 };
                    ui.painter().rect_filled(r, rad(17), if primary { mix(accent(), Color32::WHITE, pulse + if resp.hovered() { 0.15 } else { 0.0 }) } else if resp.hovered() { pal().bg3 } else { pal().bg2 });
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0 * appear.clamp(0.3, 1.0)), if primary { Color32::from_rgb(0x04, 0x1f, 0x16) } else { pal().text });
                    resp.clicked()
                };
                let has_next = camp.next_after(&c.level_id).is_some();
                if c.has_quiz && !quiz_taken {
                    if btn(ui, pos2(mid, by - 44.0), "Quick check  +25 XP", false, 190.0) {
                        quiz_open = true;
                    }
                }
                if has_next {
                    next = btn(ui, pos2(mid + 120.0, by), "Next level  →", true, 160.0);
                    replay = btn(ui, pos2(mid - 26.0, by), "Replay", false, 100.0);
                    to_map = btn(ui, pos2(mid - 136.0, by), "Map", false, 80.0);
                } else {
                    to_map = btn(ui, pos2(mid + 60.0, by), "Back to the map", true, 190.0);
                    replay = btn(ui, pos2(mid - 90.0, by), "Replay", false, 100.0);
                }
            }
        });
        // animate at full rate while the stars and confetti move, then only now and then (it is a static card by then)
        if t - c.start < 6.0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if quiz_open {
            self.quiz_level = Some(c.level_id.clone());
            self.quiz_choice = None;
        }
        if next || replay || to_map {
            let id = c.level_id.clone();
            self.celebration = None;
            if next {
                self.pending_quest = camp.next_after(&id);
            } else if replay {
                self.pending_quest = camp.find(&id);
            } else {
                self.quest_exit_request = true;
                self.show_quest = true;
                if let Some(l) = camp.find(&id) {
                    self.quest_world = camp.worlds.iter().position(|w| w.id == l.world).unwrap_or(0);
                }
            }
        }
    }
}

fn theme_card(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    super::theme::card_ui(ui, f)
}

pub fn _unused(_: profile::LevelResult) {}
