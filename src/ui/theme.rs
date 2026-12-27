//! Rustify's dark palette and the small tweaks we apply to egui's default style.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0a);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x0d);
pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
pub const HOVER: Color32 = Color32::from_rgb(0x27, 0x27, 0x27);
pub const ACTIVE: Color32 = Color32::from_rgb(0x2f, 0x2f, 0x2f);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x23, 0x23);
pub const TEXT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xa7, 0xa7, 0xa7);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x6e, 0x6e, 0x6e);
pub const GREEN: Color32 = Color32::from_rgb(0x1d, 0xb9, 0x54);
pub const GREEN_BRIGHT: Color32 = Color32::from_rgb(0x1f, 0xd7, 0x64);
pub const GREEN_DIM: Color32 = Color32::from_rgb(0x14, 0x6c, 0x33);
pub const DANGER: Color32 = Color32::from_rgb(0xe9, 0x4f, 0x4f);
/// Offline / "cached data" hints.
pub const WARN: Color32 = Color32::from_rgb(0xe8, 0xb4, 0x3a);

/// Font at a given size, proportional family.
pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(apply);
}

fn apply(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 28.0;
    style.spacing.slider_width = 120.0;

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = SURFACE_2;
    visuals.faint_bg_color = SURFACE_2;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = GREEN;
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.selection.bg_fill = GREEN_DIM;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);

    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);

    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(6);
        widget.bg_stroke = Stroke::NONE;
    }

    visuals.widgets.inactive.bg_fill = SURFACE_2;
    visuals.widgets.inactive.weak_bg_fill = SURFACE_2;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);

    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);

    visuals.widgets.active.bg_fill = ACTIVE;
    visuals.widgets.active.weak_bg_fill = ACTIVE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);

    style.visuals = visuals;

    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(22.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
}

/// Linear interpolation between two colours (in sRGB space — good enough here).
pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| -> u8 {
        (a as f32 + (b as f32 - a as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
        lerp(from.a(), to.a()),
    )
}

/// A colour with alpha applied (`0.0..=1.0`).
pub fn alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    )
}
