//! Drawing the docked layout: tab bars with draggable tabs, the Left / Right / Bottom panes, the main area's tabs,
//! floating windows, and the drop zones shown while a tab is being dragged.

use super::app::*;
use super::dock::{self, Pane, Panel};
use super::theme::*;
use crate::sim::Sim;
use egui::{vec2, Align2, Color32, FontId, Margin, RichText, Sense, Stroke};

impl CircuitvilleApp {
    fn tab_label(&self, panel: Panel, sim: &Sim) -> (String, Color32) {
        if panel == Panel::Problems {
            let (errs, warns) = sim.problem_counts();
            if errs + warns > 0 {
                return (format!("Problems  {}", errs + warns), if errs > 0 { red() } else { pal().amber });
            }
        }
        (panel.title().to_string(), pal().muted)
    }

    /// Panels of a pane that can be shown right now (the Lesson only exists while a project is open).
    fn visible_panels(&self, pane: Pane, sim: &Sim) -> Vec<Panel> {
        self.dock.list(pane).iter().copied().filter(|p| *p != Panel::Lesson || sim.project.is_some()).collect()
    }

    fn active_in(&self, pane: Pane, sim: &Sim) -> Option<Panel> {
        let vis = self.visible_panels(pane, sim);
        self.dock.active(pane).filter(|p| vis.contains(p)).or_else(|| vis.first().copied())
    }

    /// A row of tabs. Click selects; dragging a tab picks the panel up so it can be dropped into another pane.
    pub fn tab_bar(&mut self, ui: &mut egui::Ui, sim: &Sim, pane: Pane) {
        let active = self.active_in(pane, sim);
        let mut clicked: Option<Panel> = None;
        ui.horizontal(|ui| {
            for panel in self.visible_panels(pane, sim) {
                let (label, tint) = self.tab_label(panel, sim);
                let sel = active == Some(panel);
                let galley = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(14.0), Color32::WHITE);
                let size = vec2(galley.size().x + 22.0, 28.0);
                let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let hovered = resp.hovered();
                let fill = if sel { pal().bg3 } else if hovered { alpha(pal().bg3, 0.6) } else { Color32::TRANSPARENT };
                ui.painter().rect_filled(rect, rad(12), fill);
                let col = if sel { pal().strong } else if tint != pal().muted { tint } else if hovered { pal().text } else { pal().muted };
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(14.0), col);
                if sel {
                    ui.painter().line_segment([rect.left_bottom() + vec2(10.0, -1.0), rect.right_bottom() + vec2(-10.0, -1.0)], Stroke::new(2.0, accent()));
                }
                let resp = resp.on_hover_text(format!("{}\n(drag to move this panel)", panel.tip()));
                if resp.clicked() {
                    clicked = Some(panel);
                }
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ui.ctx(), panel);
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            }
        });
        if let Some(p) = clicked {
            self.dock.set_active(pane, p);
            self.dock.save();
        }
    }

    /// The contents of one panel.
    pub fn panel_body(&mut self, ui: &mut egui::Ui, sim: &mut Sim, t: f64, panel: Panel, want_run: &mut bool, want_stop: &mut bool) {
        match panel {
            Panel::Parts => self.parts_body(ui, sim),
            Panel::Inspector => self.inspector(ui, sim, t),
            Panel::Lesson => self.lesson(ui, sim),
            Panel::Docs => self.docs(ui, sim),
            Panel::Assistant => self.assistant(ui, sim),
            Panel::Code => self.code_tab(ui, sim, want_run, want_stop),
            Panel::Console => self.console_tab(ui, sim),
            Panel::Problems => self.problems_tab(ui, sim, t),
            Panel::Pins => self.pins_tab(ui, sim),
            Panel::Bus => self.bus_tab(ui, sim),
            Panel::Scope => self.scope_tab(ui, sim),
        }
    }

    /// Left, right or bottom pane: hidden while it holds no panels.
    pub fn side_pane(&mut self, ui: &mut egui::Ui, sim: &mut Sim, t: f64, pane: Pane, want_run: &mut bool, want_stop: &mut bool) {
        if self.visible_panels(pane, sim).is_empty() || (self.focus_mode && egui::DragAndDrop::payload::<Panel>(ui.ctx()).is_none()) {
            return;
        }
        let margin = if pane == Pane::Bottom { Margin::symmetric(0, 0) } else { Margin::symmetric(10, 10) };
        let frame = egui::Frame::new().fill(pal().bg1).stroke(Stroke::new(1.0, pal().line)).inner_margin(margin);
        let mut body = |this: &mut CircuitvilleApp, ui: &mut egui::Ui| {
            ui.add_space(if pane == Pane::Bottom { 6.0 } else { 0.0 });
            if pane == Pane::Bottom {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    this.tab_bar(ui, sim, pane);
                });
            } else {
                this.tab_bar(ui, sim, pane);
            }
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            if let Some(p) = this.active_in(pane, sim) {
                this.panel_body(ui, sim, t, p, want_run, want_stop);
            }
        };
        let screen = ui.ctx().content_rect().size();
        let (side_w, bottom_h) = ((screen.x * 0.20).clamp(210.0, 268.0), (screen.y * 0.30).clamp(130.0, 260.0));
        match pane {
            Pane::Left => {
                egui::Panel::left("dock-left").resizable(true).default_size(side_w).size_range(200.0..=900.0).frame(frame).show(ui, |ui| body(self, ui));
            }
            Pane::Right => {
                egui::Panel::right("dock-right").resizable(true).default_size((side_w * 1.3).min(360.0)).size_range(240.0..=900.0).frame(frame).show(ui, |ui| body(self, ui));
            }
            Pane::Bottom => {
                egui::Panel::bottom("dock-bottom").resizable(true).default_size(bottom_h).size_range(120.0..=700.0).frame(frame).show(ui, |ui| body(self, ui));
            }
            _ => {}
        }
    }

    /// Panels dragged out into their own windows.
    pub fn floating_panels(&mut self, ctx: &egui::Context, sim: &mut Sim, t: f64) {
        let mut back: Vec<Panel> = vec![];
        for panel in self.dock.list(Pane::Float).clone() {
            if panel == Panel::Lesson && sim.project.is_none() {
                continue; // nothing to show until a project is open
            }
            let mut open = true;
            let (mut r, mut s) = (false, false);
            egui::Window::new(RichText::new(panel.title()).strong()).id(egui::Id::unique(("float", panel))).open(&mut open).default_size(vec2(420.0, 420.0)).resizable(true).show(ctx, |ui| {
                // a small drag handle: pick the panel up again to dock it somewhere
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click_and_drag());
                ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, "⠿  drag here to dock this panel", FontId::proportional(12.0), pal().faint);
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload(ctx, panel);
                }
                ui.separator();
                self.panel_body(ui, sim, t, panel, &mut r, &mut s);
            });
            if s || r {
                self.pending_run_stop = (r, s);
            }
            if !open {
                back.push(panel);
            }
        }
        for p in back {
            self.dock.move_to(p, p.home());
        }
    }

    /// While a tab is dragged: drop zones over the window; releasing over one moves the panel there.
    pub fn drop_overlay(&mut self, ctx: &egui::Context) {
        let Some(panel) = egui::DragAndDrop::payload::<Panel>(ctx).map(|p| *p) else { return };
        let screen = ctx.content_rect();
        let pointer = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
        let target = pointer.map(|p| dock::zone_at(screen, p));
        egui::Area::new(egui::Id::unique("dock-overlay")).order(egui::Order::Tooltip).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
            let painter = ui.painter();
            for z in [Pane::Main, Pane::Left, Pane::Right, Pane::Bottom, Pane::Float] {
                let r = dock::zone_rect(screen, z).shrink(6.0);
                let hot = target == Some(z);
                painter.rect_filled(r, rad(14), alpha(accent(), if hot { 0.28 } else { 0.07 }));
                painter.rect_stroke(r, rad(14), Stroke::new(if hot { 2.5 } else { 1.0 }, alpha(accent(), if hot { 0.95 } else { 0.35 })), egui::StrokeKind::Inside);
                painter.text(r.center(), Align2::CENTER_CENTER, dock::zone_label(z), FontId::proportional(if hot { 20.0 } else { 15.0 }), if hot { pal().strong } else { alpha(pal().strong, 0.6) });
            }
            if let Some(p) = pointer {
                let g = painter.layout_no_wrap(panel.title().to_string(), FontId::proportional(14.0), Color32::WHITE);
                let r = egui::Rect::from_min_size(p + vec2(12.0, 8.0), g.size() + vec2(20.0, 10.0));
                painter.rect_filled(r, rad(10), pal().bg3);
                painter.rect_stroke(r, rad(10), Stroke::new(1.0, accent()), egui::StrokeKind::Inside);
                painter.galley(r.min + vec2(10.0, 5.0), g, Color32::WHITE);
            }
        });
        let (released, esc) = ctx.input(|i| (i.pointer.any_released(), i.key_pressed(egui::Key::Escape)));
        if released || esc {
            let _ = egui::DragAndDrop::take_payload::<Panel>(ctx);
            if released && !esc {
                if let Some(z) = target {
                    if self.dock.pane_of(panel) != Some(z) || z == Pane::Float {
                        self.dock.move_to(panel, z);
                    }
                }
            }
        }
    }
}
