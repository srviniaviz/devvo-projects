//! Paleta monocromática em pretos neutros; cor só onde carrega significado (status git),
//! tipografia do próprio Windows (Segoe UI + Cascadia Mono).

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0b, 0x0b);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
pub const RAISED: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
pub const HOVER: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x1a);
pub const SELECTED: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);
pub const LINE: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);

pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xec, 0xec);
pub const MUTED: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);
pub const FAINT: Color32 = Color32::from_rgb(0x58, 0x58, 0x58);

pub const ACCENT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x2c, 0x2c, 0x2c);

pub const ADDED: Color32 = Color32::from_rgb(0x97, 0xb8, 0x72);
pub const MODIFIED: Color32 = Color32::from_rgb(0xd9, 0xb8, 0x5f);
pub const DELETED: Color32 = Color32::from_rgb(0xd2, 0x6a, 0x52);
pub const CONFLICT: Color32 = Color32::from_rgb(0xff, 0x5c, 0x45);
pub const UNTRACKED: Color32 = Color32::from_rgb(0x80, 0x9f, 0xb2);

pub const ADDED_BG: Color32 = Color32::from_rgb(0x1f, 0x2a, 0x1b);
pub const DELETED_BG: Color32 = Color32::from_rgb(0x30, 0x1c, 0x18);

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}
pub fn ui(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn strong(size: f32) -> FontId {
    FontId::new(size, bold())
}

pub fn status_color(code: &str) -> Color32 {
    match code {
        "A" | "C" => ADDED,
        "D" => DELETED,
        "?" => UNTRACKED,
        "M" | "T" | "R" => MODIFIED,
        _ => CONFLICT,
    }
}

fn load(path: &str) -> Option<Arc<FontData>> {
    std::fs::read(path).ok().map(|b| Arc::new(FontData::from_owned(b)))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let base = r"C:\Windows\Fonts\";
    let mut bold_stack = vec![];
    if let Some(f) = load(&format!("{base}segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), f);
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Some(f) = load(&format!("{base}seguisb.ttf")).or_else(|| load(&format!("{base}segoeuib.ttf"))) {
        fonts.font_data.insert("segoe-bold".into(), f);
        bold_stack.push("segoe-bold".to_string());
    }
    for name in ["CascadiaMono.ttf", "consola.ttf"] {
        if let Some(f) = load(&format!("{base}{name}")) {
            fonts.font_data.insert("mono".into(), f);
            fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
            break;
        }
    }
    // a família "bold" cai para a proporcional quando faltar glifo
    bold_stack.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(bold(), bold_stack);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, ui(11.5)),
            (TextStyle::Body, ui(13.5)),
            (TextStyle::Button, ui(13.0)),
            (TextStyle::Heading, strong(20.0)),
            (TextStyle::Monospace, mono(12.5)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;

        let v = &mut s.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = RAISED;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(6);
        v.menu_corner_radius = CornerRadius::same(5);
        v.extreme_bg_color = Color32::from_rgb(0x06, 0x06, 0x06);
        v.faint_bg_color = SIDEBAR;
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = MODIFIED;
        v.error_fg_color = DELETED;
        v.selection.bg_fill = ACCENT_DIM;
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.text_cursor.stroke = Stroke::new(2.0, ACCENT);

        let r = CornerRadius::same(4);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = BG;
        w.noninteractive.weak_bg_fill = BG;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.corner_radius = r;

        w.inactive.bg_fill = RAISED;
        w.inactive.weak_bg_fill = RAISED;
        w.inactive.bg_stroke = Stroke::new(1.0, LINE);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;

        w.hovered.bg_fill = HOVER;
        w.hovered.weak_bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.0;

        w.active.bg_fill = SELECTED;
        w.active.weak_bg_fill = SELECTED;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0, TEXT);
        w.active.corner_radius = r;
        w.active.expansion = 0.0;

        w.open = w.active;
    });
}
