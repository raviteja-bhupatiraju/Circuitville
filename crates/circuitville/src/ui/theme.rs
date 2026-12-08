//! Visual identity: a deep-navy workshop look with a mint accent, soft cards and generous rounding.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals};

pub const BG0: Color32 = Color32::from_rgb(0x0b, 0x0f, 0x16); // canvas
pub const BG1: Color32 = Color32::from_rgb(0x11, 0x16, 0x1f); // panels
pub const BG2: Color32 = Color32::from_rgb(0x18, 0x1f, 0x2b); // cards / inputs
pub const BG3: Color32 = Color32::from_rgb(0x22, 0x2c, 0x3c); // hover
pub const LINE: Color32 = Color32::from_rgb(0x28, 0x33, 0x45);
pub const TEXT: Color32 = Color32::from_rgb(0xe7, 0xec, 0xf3);
pub const MUTED: Color32 = Color32::from_rgb(0x8c, 0x99, 0xad);
pub const FAINT: Color32 = Color32::from_rgb(0x5a, 0x67, 0x7b);
pub const ACCENT: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99); // mint
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x15, 0x4a, 0x3c);
pub const BLUE: Color32 = Color32::from_rgb(0x5e, 0xa1, 0xff);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb8, 0x4d);
pub const RED: Color32 = Color32::from_rgb(0xff, 0x5d, 0x6c);
pub const PINK: Color32 = Color32::from_rgb(0xe8, 0x46, 0x6f);

/// One complete colour scheme for the interface chrome (panels, windows, text). The schematic canvas, the breadboard and the code
/// editor stay on the dark workbench colours above in every theme, because part symbols and syntax colours are drawn for dark.
#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    pub dark: bool,
    pub bg0: Color32,
    pub bg1: Color32,
    pub bg2: Color32,
    pub bg3: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub blue: Color32,
    pub amber: Color32,
    pub pink: Color32,
    pub on_accent: Color32,
    /// headings and selected text (white on dark themes, near-black on light)
    pub strong: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const THEMES: [Palette; 6] = [
    Palette { name: "Midnight", dark: true, bg0: BG0, bg1: BG1, bg2: BG2, bg3: BG3, line: LINE, text: TEXT, muted: MUTED, faint: FAINT, accent: ACCENT, accent_dim: ACCENT_DIM, blue: BLUE, amber: AMBER, pink: PINK, on_accent: c(0x04, 0x1f, 0x16), strong: Color32::WHITE },
    Palette { name: "Daylight", dark: false, bg0: c(0xe9, 0xee, 0xf5), bg1: c(0xf3, 0xf6, 0xfa), bg2: c(0xff, 0xff, 0xff), bg3: c(0xe1, 0xe8, 0xf2), line: c(0xc9, 0xd3, 0xe0), text: c(0x19, 0x22, 0x33), muted: c(0x4f, 0x5d, 0x73), faint: c(0x7d, 0x8a, 0x9e), accent: c(0x10, 0xb9, 0x81), accent_dim: c(0xc9, 0xf2, 0xe3), blue: c(0x25, 0x63, 0xeb), amber: c(0xb4, 0x5f, 0x06), pink: c(0xdb, 0x27, 0x77), on_accent: c(0x03, 0x2b, 0x1e), strong: c(0x0a, 0x12, 0x20) },
    Palette { name: "Blueprint", dark: true, bg0: c(0x0a, 0x1f, 0x3a), bg1: c(0x0f, 0x2c, 0x52), bg2: c(0x15, 0x3a, 0x6a), bg3: c(0x1e, 0x4d, 0x88), line: c(0x2c, 0x62, 0xa3), text: c(0xe8, 0xf2, 0xff), muted: c(0x9d, 0xbd, 0xe6), faint: c(0x6e, 0x93, 0xc4), accent: c(0x5e, 0xe6, 0xff), accent_dim: c(0x12, 0x57, 0x7a), blue: c(0x9b, 0xc2, 0xff), amber: c(0xff, 0xd2, 0x66), pink: c(0xff, 0x8f, 0xb8), on_accent: c(0x02, 0x1b, 0x2e), strong: Color32::WHITE },
    Palette { name: "Terminal", dark: true, bg0: c(0x03, 0x06, 0x03), bg1: c(0x07, 0x0f, 0x07), bg2: c(0x0c, 0x1a, 0x0c), bg3: c(0x14, 0x2b, 0x14), line: c(0x1d, 0x3d, 0x1d), text: c(0xc9, 0xff, 0xc9), muted: c(0x7f, 0xc4, 0x7f), faint: c(0x4c, 0x80, 0x4c), accent: c(0x39, 0xff, 0x14), accent_dim: c(0x0f, 0x4d, 0x0a), blue: c(0x6a, 0xe0, 0xff), amber: c(0xff, 0xd1, 0x4d), pink: c(0xff, 0x6a, 0xa8), on_accent: c(0x02, 0x14, 0x02), strong: Color32::WHITE },
    Palette { name: "Sunset", dark: true, bg0: c(0x15, 0x0f, 0x1c), bg1: c(0x1e, 0x16, 0x28), bg2: c(0x29, 0x1e, 0x37), bg3: c(0x38, 0x28, 0x4b), line: c(0x48, 0x35, 0x5f), text: c(0xf6, 0xea, 0xf5), muted: c(0xb5, 0x9f, 0xc4), faint: c(0x86, 0x70, 0x9c), accent: c(0xff, 0x8a, 0x5c), accent_dim: c(0x6a, 0x2f, 0x1c), blue: c(0x8e, 0xb4, 0xff), amber: c(0xff, 0xcf, 0x5c), pink: c(0xff, 0x6b, 0x9b), on_accent: c(0x2b, 0x0c, 0x02), strong: Color32::WHITE },
    Palette { name: "High contrast", dark: true, bg0: c(0x00, 0x00, 0x00), bg1: c(0x00, 0x00, 0x00), bg2: c(0x10, 0x10, 0x10), bg3: c(0x26, 0x26, 0x26), line: c(0xff, 0xff, 0xff), text: c(0xff, 0xff, 0xff), muted: c(0xe0, 0xe0, 0xe0), faint: c(0xbd, 0xbd, 0xbd), accent: c(0xff, 0xe6, 0x00), accent_dim: c(0x4d, 0x44, 0x00), blue: c(0x7a, 0xc8, 0xff), amber: c(0xff, 0xb0, 0x00), pink: c(0xff, 0x7a, 0xb0), on_accent: c(0x00, 0x00, 0x00), strong: Color32::WHITE },
];

static CURRENT_THEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The active interface palette.
pub fn pal() -> Palette {
    THEMES[CURRENT_THEME.load(std::sync::atomic::Ordering::Relaxed).min(THEMES.len() - 1)]
}

pub fn set_theme_by_name(name: &str) {
    let i = THEMES.iter().position(|t| t.name == name).unwrap_or(0);
    CURRENT_THEME.store(i, std::sync::atomic::Ordering::Relaxed);
}

/// "Good / go" colour (mint, or sky blue in colour-blind-safe mode).
pub fn accent() -> Color32 {
    if crate::settings::colour_blind_safe() { Color32::from_rgb(0x56, 0xb4, 0xe9) } else { pal().accent }
}

/// "Bad / stop" colour (red, or vermillion orange in colour-blind-safe mode).
pub fn red() -> Color32 {
    if crate::settings::colour_blind_safe() { Color32::from_rgb(0xff, 0x7a, 0x1a) } else { RED }
}

/// Read a font that ships with the operating system (Windows: `%WINDIR%\\Fonts`). None elsewhere or when missing.
fn system_font(files: &[&str]) -> Option<(String, Vec<u8>)> {
    if !cfg!(windows) {
        return None;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    files.iter().find_map(|f| std::fs::read(dir.join(f)).ok().filter(|b| b.len() > 1024).map(|b| (f.to_string(), b)))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "dejavu".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../../../assets/fonts/DejaVuSans.ttf"))),
    );
    for fam in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("dejavu".to_owned());
    }
    // On Windows, text looks native in the system UI font (Segoe UI) and code in the console font (Cascadia Mono or
    // Consolas). Segoe UI Symbol covers arrows, stars and check marks; the bundled DejaVu stays as the last fallback.
    if super::prefs::get().system_font {
        let ui_font = system_font(&["segoeui.ttf"]);
        let symbols = system_font(&["seguisym.ttf"]);
        let mono = system_font(&["CascadiaMono.ttf", "consola.ttf"]);
        let mut add = |key: &str, data: Option<(String, Vec<u8>)>, fam: FontFamily, front: bool| {
            if let Some((_, bytes)) = data {
                fonts.font_data.insert(key.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                let list = fonts.families.entry(fam).or_default();
                if front {
                    list.insert(0, key.to_owned());
                } else {
                    let at = list.iter().position(|k| k == "dejavu").unwrap_or(list.len());
                    list.insert(at, key.to_owned());
                }
            }
        };
        add("sys-ui", ui_font, FontFamily::Proportional, true);
        add("sys-mono", mono, FontFamily::Monospace, true);
        if let Some(sym) = symbols {
            add("sys-sym", Some(sym.clone()), FontFamily::Proportional, false);
            add("sys-sym-m", Some(sym), FontFamily::Monospace, false);
        }
    }
    ctx.set_fonts(fonts);
}

static NATIVE_LOOK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Corner rounding for interface chrome. The playful look uses generous pills; the native look uses the small,
/// consistent radii of Windows 11 controls (4 px controls, 8 px windows).
pub fn rad(r: u8) -> CornerRadius {
    if NATIVE_LOOK.load(std::sync::atomic::Ordering::Relaxed) {
        CornerRadius::same(if r >= 12 { 6 } else { r.min(4) })
    } else {
        CornerRadius::same(r)
    }
}

pub fn native_look() -> bool {
    NATIVE_LOOK.load(std::sync::atomic::Ordering::Relaxed)
}

/// The theme named "System" follows the operating system's light / dark setting.
pub const SYSTEM_THEME: &str = "System";

/// Resolve the saved theme name to a palette name (the "System" theme picks Daylight or Midnight).
pub fn resolve_theme(name: &str, ctx: &egui::Context) -> &'static str {
    if name == SYSTEM_THEME {
        match ctx.system_theme() {
            Some(egui::Theme::Light) => "Daylight",
            _ => "Midnight",
        }
    } else {
        THEMES.iter().find(|t| t.name == name).map(|t| t.name).unwrap_or("Midnight")
    }
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    apply_visuals(ctx);
}

pub fn apply_visuals(ctx: &egui::Context) {
    let s = crate::settings::get();
    let prefs = super::prefs::get();
    NATIVE_LOOK.store(prefs.native_look, std::sync::atomic::Ordering::Relaxed);
    set_theme_by_name(resolve_theme(&s.theme, ctx));
    let hc = s.high_contrast;
    let p = pal();
    // the title bar and window frame follow the app's theme (dark title bar on Windows 10/11 for dark themes)
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if p.dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light }));
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg1;
    v.window_fill = p.bg1;
    // text boxes: a slightly different surface than the panel (the code editor draws its own dark frame)
    v.extreme_bg_color = if p.dark { Color32::from_rgb(0x0d, 0x12, 0x19) } else { p.bg2 };
    v.faint_bg_color = p.bg2;
    v.code_bg_color = if p.dark { Color32::from_rgb(0x0d, 0x12, 0x19) } else { p.bg3 };
    v.override_text_color = Some(if hc && p.dark { Color32::WHITE } else { p.text });
    v.hyperlink_color = p.blue;
    v.selection.bg_fill = alpha(accent(), 0.28);
    v.selection.stroke = Stroke::new(1.0, accent());
    v.window_corner_radius = rad(12);
    v.menu_corner_radius = if native_look() { CornerRadius::same(6) } else { CornerRadius::same(10) };
    v.window_stroke = Stroke::new(1.0, p.line);
    let shadow = if p.dark { 140 } else { 50 };
    v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(shadow) };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(shadow - 20) };
    let r = if native_look() { CornerRadius::same(4) } else { CornerRadius::same(8) };
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_fill = p.bg1;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.bg_fill = p.bg2;
    v.widgets.inactive.weak_bg_fill = p.bg2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.bg_fill = p.bg3;
    v.widgets.hovered.weak_bg_fill = p.bg3;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, mix(p.line, p.text, 0.25));
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, if p.dark { Color32::WHITE } else { Color32::BLACK });
    v.widgets.active.bg_fill = p.accent_dim;
    v.widgets.active.weak_bg_fill = p.accent_dim;
    v.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    v.widgets.active.fg_stroke = Stroke::new(1.5, if p.dark { Color32::WHITE } else { Color32::BLACK });
    v.widgets.open.bg_fill = p.bg3;
    if hc {
        let edge = if p.dark { Color32::from_rgb(0x9a, 0xa8, 0xc0) } else { Color32::from_rgb(0x30, 0x3a, 0x4d) };
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_stroke = Stroke::new(1.5, edge);
        }
        v.window_stroke = Stroke::new(1.5, edge);
    }
    // One look at a time: pin egui's own dark/light switch so the operating system's setting cannot swap in another style.
    let which = if p.dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(egui::ThemePreference::from(which));
    ctx.set_visuals_of(which, v.clone());
    ctx.set_visuals_of(if p.dark { egui::Theme::Light } else { egui::Theme::Dark }, v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.window_margin = Margin::same(14);
        s.spacing.interact_size.y = 26.0;
        s.spacing.scroll.bar_width = if native_look() { 10.0 } else { 6.0 };
        // tooltips wait a moment, like native ones, instead of popping up under every passing pointer
        s.interaction.tooltip_delay = 0.45;
        s.interaction.show_tooltips_only_when_still = true;
        s.spacing.slider_width = 150.0;
        s.text_styles.insert(TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace));
    });
}

pub fn card() -> egui::Frame {
    egui::Frame::new().fill(pal().bg2).stroke(Stroke::new(1.0, pal().line)).corner_radius(rad(10)).inner_margin(Margin::same(10))
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn rgb3(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub fn card_ui<R>(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui)
        })
        .inner
}
