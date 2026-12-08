//! Streak, daily review and trophy screens.

use super::app::*;
use super::theme::*;
use crate::progress::{self, ReviewItem, StreakEvent};
use egui::{pos2, vec2, Align2, Color32, FontId, Margin, RichText, Sense, Stroke};

/// A small flame, painted (the bundled font has no emoji).
pub fn flame(p: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let pts: Vec<egui::Pos2> = [
        (0.0, -1.0), (0.28, -0.62), (0.55, -0.25), (0.62, 0.15), (0.45, 0.62), (0.0, 0.95), (-0.45, 0.62), (-0.62, 0.15), (-0.5, -0.2), (-0.28, 0.05), (-0.22, -0.4), (-0.1, -0.7),
    ]
    .iter()
    .map(|(x, y)| pos2(c.x + x * s, c.y + y * s))
    .collect();
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    p.circle_filled(pos2(c.x, c.y + s * 0.45), s * 0.3, mix(color, Color32::WHITE, 0.6));
}

/// A small trophy cup.
pub fn trophy(p: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let cup = vec![pos2(c.x - s * 0.6, c.y - s * 0.7), pos2(c.x + s * 0.6, c.y - s * 0.7), pos2(c.x + s * 0.45, c.y + s * 0.1), pos2(c.x + s * 0.12, c.y + s * 0.35), pos2(c.x - s * 0.12, c.y + s * 0.35), pos2(c.x - s * 0.45, c.y + s * 0.1)];
    p.add(egui::Shape::convex_polygon(cup, color, Stroke::NONE));
    p.rect_filled(egui::Rect::from_center_size(pos2(c.x, c.y + s * 0.62), vec2(s * 0.28, s * 0.4)), 1.0, color);
    p.rect_filled(egui::Rect::from_center_size(pos2(c.x, c.y + s * 0.85), vec2(s * 0.9, s * 0.2)), 3.0, color);
    p.circle_stroke(pos2(c.x - s * 0.72, c.y - s * 0.4), s * 0.28, Stroke::new(s * 0.12, color));
    p.circle_stroke(pos2(c.x + s * 0.72, c.y - s * 0.4), s * 0.28, Stroke::new(s * 0.12, color));
}

pub struct ReviewSession {
    pub items: Vec<ReviewItem>,
    pub idx: usize,
    /// index into the shuffled options
    pub choice: Option<usize>,
    pub right: u32,
    pub first_try_ok: bool,
    pub finished: bool,
}

pub struct Banner {
    pub title: String,
    pub text: String,
    pub kind: u8, // 0 streak, 1 trophy, 2 info
    pub start: f64,
}

impl CircuitvilleApp {
    /// Something real was learned today: count the day, hand out trophies, and tell the player (kindly).
    pub fn progress_event(&mut self, t: f64) {
        let today = progress::today();
        let Some(p) = self.profiles.active_mut() else { return };
        let ev = p.touch(today);
        let earned = progress::newly_earned(p);
        progress::award(p, &earned, today);
        let streak = p.streak;
        let stars_now = p.total_stars();
        let pid = p.id.clone();
        self.profiles.save_active();
        let mut out: Vec<Banner> = vec![];
        for e in ev {
            match e {
                StreakEvent::Started => out.push(Banner { title: "Streak started!".into(), text: "Come back tomorrow to keep it going.".into(), kind: 0, start: 0.0 }),
                StreakEvent::Grew(n) => out.push(Banner { title: format!("{n}-day streak"), text: "Nice. Learning a little every day beats a lot once.".into(), kind: 0, start: 0.0 }),
                StreakEvent::Saved { used, streak } => out.push(Banner { title: format!("Streak saved: {streak} days"), text: format!("A freeze covered {} missed day{}.", used, if used > 1 { "s" } else { "" }), kind: 0, start: 0.0 }),
                StreakEvent::Reset { was } => out.push(Banner { title: "Fresh start".into(), text: if was >= 3 { format!("Your {was}-day streak rested. A new one starts today.") } else { "A new streak starts today.".into() }, kind: 2, start: 0.0 }),
                StreakEvent::EarnedFreeze => out.push(Banner { title: "You earned a freeze".into(), text: "It will cover one missed day, so your streak is safe.".into(), kind: 0, start: 0.0 }),
                StreakEvent::Same => {}
            }
        }
        let _ = streak;
        // rank-up: compare with the rank this player had the last time we looked
        let rank_now = super::quest::rank_of(stars_now);
        match self.rank_seen.get(&pid) {
            Some(&prev) if rank_now.0 > prev => out.push(Banner { title: format!("Rank up: {}", rank_now.1), text: "Your stars just took you up a rank.".into(), kind: 1, start: 0.0 }),
            _ => {}
        }
        self.rank_seen.insert(pid, rank_now.0);
        let all = progress::all_trophies();
        if earned.len() > 3 {
            out.push(Banner { title: format!("{} trophies earned", earned.len()), text: "Open My collection to see them all.".into(), kind: 1, start: 0.0 });
        } else {
        for id in earned {
            if let Some(tr) = all.iter().find(|x| x.id == id) {
                out.push(Banner { title: format!("Trophy: {}", tr.title), text: tr.desc.clone(), kind: 1, start: 0.0 });
            }
        }
        }
        if !out.is_empty() {
            crate::audio::play(if out.iter().any(|b| b.kind == 1) { crate::audio::Sfx::Chime } else { crate::audio::Sfx::Good });
        }
        for mut b in out {
            b.start = t; // timing is fixed when shown
            self.banners.push(b);
        }
    }

    /// One banner at a time, sliding in at the top of the window.
    pub fn banner_ui(&mut self, ctx: &egui::Context, t: f64) {
        let Some(b) = self.banners.first_mut() else { return };
        if b.start <= 0.0 || b.start > t + 100.0 {
            b.start = t;
        }
        // restart the timer the moment this banner becomes the visible one
        if !self.banner_shown {
            b.start = t;
            self.banner_shown = true;
        }
        let age = (t - b.start) as f32;
        if age > 4.2 {
            self.banners.remove(0);
            self.banner_shown = false;
            ctx.request_repaint(); // the next banner in the queue must appear without waiting for input
            return;
        }
        let slide = (age / 0.35).min(1.0);
        let out = ((4.2 - age) / 0.35).clamp(0.0, 1.0);
        let k = slide.min(out);
        let ease = 1.0 - (1.0 - k).powi(3);
        let screen = ctx.content_rect();
        let (title, text, kind) = (b.title.clone(), b.text.clone(), b.kind);
        let reduce = crate::settings::reduce_motion();
        let y = if reduce { 14.0 } else { -60.0 + 74.0 * ease };
        egui::Area::new(egui::Id::unique("banner")).order(egui::Order::Tooltip).fixed_pos(pos2(screen.center().x - 190.0, screen.min.y + y)).interactable(false).show(ctx, |ui| {
            let col = if kind == 1 { pal().amber } else if kind == 0 { accent() } else { pal().blue };
            egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.5, col)).corner_radius(rad(16)).inner_margin(Margin::symmetric(14, 10)).shadow(egui::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }).show(ui, |ui| {
                ui.set_width(362.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 17.0, alpha(col, 0.18));
                    if kind == 1 {
                        trophy(ui.painter(), r.center(), 11.0, col);
                    } else {
                        flame(ui.painter(), r.center(), 11.0, col);
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).strong().size(15.0).color(pal().strong));
                        ui.label(RichText::new(text).size(12.5).color(pal().muted));
                    });
                });
            });
        });
        ctx.request_repaint();
    }

    /// Streak + XP + the two buttons, shown at the top of the Quest window.
    pub fn progress_header(&mut self, ui: &mut egui::Ui, profile: &crate::profile::Profile) {
        let today = progress::today();
        let streak = profile.streak_now(today);
        let due = progress::due_count(profile, today, 5);
        let reviewed_today = profile.review_day == today;
        ui.horizontal(|ui| {
            // streak chip
            let alive = streak > 0;
            let (r, resp) = ui.allocate_exact_size(vec2(118.0, 30.0), Sense::hover());
            ui.painter().rect_filled(r, rad(15), pal().bg2);
            ui.painter().rect_stroke(r, rad(15), Stroke::new(1.0, if alive { pal().amber } else { pal().line }), egui::StrokeKind::Inside);
            flame(ui.painter(), r.left_center() + vec2(18.0, 0.0), 9.0, if alive { pal().amber } else { pal().faint });
            ui.painter().text(r.left_center() + vec2(34.0, 0.0), Align2::LEFT_CENTER, format!("{streak} day{}", if streak == 1 { "" } else { "s" }), FontId::proportional(14.0), if alive { pal().strong } else { pal().muted });
            resp.on_hover_text(format!("Learning streak. Best: {} days.\nFreezes: {} (one is earned every 7 days and covers a missed day).", profile.best_streak, profile.freezes));
            ui.label(RichText::new(format!("{} XP", profile.xp())).color(pal().blue).strong());
            ui.add_space(8.0);
            let label = if due == 0 { "Daily review: all caught up".to_string() } else if reviewed_today { format!("Review more ({due})") } else { format!("Daily review ({due} question{})", if due == 1 { "" } else { "s" }) };
            let mut b = ui.add_enabled(due > 0, egui::Button::new(RichText::new(label).strong().color(if due > 0 && !reviewed_today { pal().on_accent } else { pal().text })).fill(if due > 0 && !reviewed_today { accent() } else { pal().bg2 }).corner_radius(rad(14)));
            b = b.on_hover_text("A few quick questions from levels you already finished. Seeing them again after a few days makes them stick.");
            if b.clicked() {
                let items = progress::due_reviews(profile, today, 4);
                if !items.is_empty() {
                    self.review = Some(ReviewSession { items, idx: 0, choice: None, right: 0, first_try_ok: true, finished: false });
                }
            }
            let n = profile.trophies.len();
            let total = progress::all_trophies().len();
            if ui.add(egui::Button::new(RichText::new(format!("My collection  {n}/{total}")).color(pal().text)).fill(pal().bg2).corner_radius(rad(14))).clicked() {
                self.show_trophies = true;
            }
        });
    }

    pub fn review_window(&mut self, ctx: &egui::Context, t: f64) {
        let Some(mut s) = self.review.take() else { return };
        let mut keep = true;
        let mut answer: Option<(String, bool)> = None;
        let mut finish = false;
        egui::Window::new(RichText::new("Daily review").size(17.0).strong().color(pal().amber)).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 10.0)).order(egui::Order::Tooltip).open(&mut keep).show(ctx, |ui| {
            ui.set_width(480.0);
            if s.finished {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("{} of {} right the first time", s.right, s.items.len())).size(20.0).strong().color(pal().strong));
                    ui.label(RichText::new("Questions you missed will come back tomorrow. That is how memories get built.").color(pal().muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("+{} XP", s.right * 5)).size(18.0).strong().color(pal().blue));
                    ui.add_space(8.0);
                    if super::app::pill_button(ui, "Done", accent(), pal().on_accent).clicked() {
                        finish = true;
                    }
                });
                return;
            }
            let item = &s.items[s.idx];
            ui.label(RichText::new(format!("Question {} of {}   ·   from “{}”", s.idx + 1, s.items.len(), item.level_title)).size(12.0).color(pal().faint));
            ui.add_space(4.0);
            ui.label(RichText::new(&item.quiz.q).size(16.0).strong().color(pal().strong));
            ui.add_space(6.0);
            let solved = s.choice.map(|c| item.shuffled_options[c] == item.quiz.answer).unwrap_or(false);
            for (pos, &oi) in item.shuffled_options.iter().enumerate() {
                let chosen = s.choice == Some(pos);
                let (fill, stroke) = if chosen && oi == item.quiz.answer { (pal().accent_dim, accent()) } else if chosen { (alpha(red(), 0.22), red()) } else { (pal().bg2, pal().line) };
                if ui.add(egui::Button::new(RichText::new(&item.quiz.options[oi]).size(14.0).color(pal().text)).fill(fill).stroke(Stroke::new(1.5, stroke)).corner_radius(rad(12)).min_size(vec2(ui.available_width(), 38.0))).clicked() && !solved {
                    s.choice = Some(pos);
                    if oi != item.quiz.answer {
                        s.first_try_ok = false;
                        crate::audio::play(crate::audio::Sfx::Nudge);
                    } else {
                        crate::audio::play(crate::audio::Sfx::Good);
                    }
                }
            }
            ui.add_space(6.0);
            if solved {
                ui.label(RichText::new(format!("Yes! {}", item.quiz.why)).color(accent()));
                let last = s.idx + 1 == s.items.len();
                if super::app::pill_button(ui, if last { "Finish" } else { "Next question" }, accent(), pal().on_accent).clicked() {
                    answer = Some((item.level_id.clone(), s.first_try_ok));
                }
            } else if s.choice.is_some() {
                ui.label(RichText::new("Not quite. Think about it and try another answer.").color(pal().amber));
            }
        });
        if let Some((id, ok)) = answer {
            let today = progress::today();
            if let Some(p) = self.profiles.active_mut() {
                p.answer_review(&id, ok, today);
            }
            if ok {
                s.right += 1;
            }
            s.choice = None;
            s.first_try_ok = true;
            s.idx += 1;
            if s.idx >= s.items.len() {
                s.finished = true;
                s.idx = s.items.len() - 1;
                if let Some(p) = self.profiles.active_mut() {
                    p.review_day = today;
                }
                self.profiles.save_active();
                self.progress_event(t);
            } else {
                self.profiles.save_active();
            }
        }
        if finish || !keep {
            self.profiles.save_active();
            return;
        }
        self.review = Some(s);
    }

    pub fn trophies_window(&mut self, ctx: &egui::Context) {
        if !self.show_trophies {
            return;
        }
        let Some(profile) = self.profiles.active().cloned() else { return };
        let mut open = true;
        let all = progress::all_trophies();
        let screen = ctx.content_rect().size();
        let parts: Vec<&crate::catalog::PartDef> = {
            let mut v: Vec<&crate::catalog::PartDef> = crate::catalog::catalog().parts.values().filter(|d| d.ty != "net_label").collect();
            // parts you have found come first
            v.sort_by(|a, b| profile.codex.contains(&b.ty).cmp(&profile.codex.contains(&a.ty)).then(a.category.cmp(&b.category)).then(a.title.cmp(&b.title)));
            v
        };
        let have = parts.iter().filter(|d| profile.codex.contains(&d.ty)).count();
        egui::Window::new(RichText::new("My collection").size(18.0).strong().color(pal().amber)).open(&mut open).collapsible(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).default_size(vec2(660.0_f32.min(screen.x - 40.0), 540.0_f32.min(screen.y - 40.0))).max_size(vec2(screen.x - 20.0, screen.y - 20.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in [format!("Trophies  {}/{}", profile.trophies.len(), all.len()), format!("Parts  {}/{}", have, parts.len())].iter().enumerate() {
                    let sel = self.collection_tab == i as u8;
                    if ui.add(egui::Button::new(RichText::new(label).strong().color(if sel { pal().on_accent } else { pal().text })).fill(if sel { accent() } else { pal().bg2 }).corner_radius(rad(14))).clicked() {
                        self.collection_tab = i as u8;
                    }
                }
            });
            ui.add_space(4.0);
            if self.collection_tab == 1 {
                ui.label(RichText::new("Every part you place in a circuit joins your collection. How many can you find?").color(pal().muted));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for d in &parts {
                            let got = profile.codex.contains(&d.ty);
                            let (r, resp) = ui.allocate_exact_size(vec2(196.0, 92.0), Sense::hover());
                            ui.painter().rect_filled(r, rad(12), pal().bg2);
                            ui.painter().rect_stroke(r, rad(12), Stroke::new(if got { 1.5 } else { 1.0 }, if got { accent() } else { pal().line }), egui::StrokeKind::Inside);
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(r.min + vec2(6.0, 8.0), vec2(72.0, 76.0))));
                            if got {
                                super::panels::thumb(&mut child, d, vec2(72.0, 76.0));
                            } else {
                                ui.painter().rect_filled(egui::Rect::from_min_size(r.min + vec2(6.0, 8.0), vec2(72.0, 76.0)), rad(8), pal().bg3);
                                ui.painter().text(r.min + vec2(42.0, 46.0), Align2::CENTER_CENTER, "?", FontId::proportional(26.0), pal().faint);
                            }
                            let name = if got { d.title.clone() } else { "Not found yet".to_string() };
                            let g = ui.painter().layout(name, FontId::proportional(12.5), if got { pal().strong } else { pal().faint }, 106.0);
                            ui.painter().galley(r.min + vec2(84.0, 10.0), g, pal().strong);
                            if got {
                                let tip = ui.painter().layout(d.summary.chars().take(70).collect::<String>() + if d.summary.chars().count() > 70 { "…" } else { "" }, FontId::proportional(10.5), pal().muted, 106.0);
                                ui.painter().galley(r.min + vec2(84.0, 44.0), tip, pal().muted);
                                resp.on_hover_text(&d.summary);
                            } else {
                                resp.on_hover_text(format!("A {} part. Use it in a circuit to add it here.", d.category));
                            }
                        }
                    });
                });
                return;
            }
            ui.label(RichText::new(format!("{} of {} earned. Each one is for something you really learned.", profile.trophies.len(), all.len())).color(pal().muted));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for tr in &all {
                        let got = profile.trophies.contains_key(&tr.id);
                        let (r, resp) = ui.allocate_exact_size(vec2(184.0, 84.0), Sense::hover());
                        ui.painter().rect_filled(r, rad(12), pal().bg2);
                        ui.painter().rect_stroke(r, rad(12), Stroke::new(if got { 1.5 } else { 1.0 }, if got { pal().amber } else { pal().line }), egui::StrokeKind::Inside);
                        trophy(ui.painter(), r.left_center() + vec2(26.0, -2.0), 14.0, if got { pal().amber } else { pal().faint });
                        ui.painter().text(r.min + vec2(54.0, 16.0), Align2::LEFT_CENTER, &tr.title, FontId::proportional(13.5), if got { pal().strong } else { pal().muted });
                        let g = ui.painter().layout(tr.desc.clone(), FontId::proportional(11.5), pal().faint, 120.0);
                        ui.painter().galley(r.min + vec2(54.0, 30.0), g, pal().faint);
                        let _ = resp;
                    }
                });
            });
        });
        if !open {
            self.show_trophies = false;
        }
    }
}
