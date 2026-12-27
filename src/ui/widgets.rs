//! Small painted widgets that give Rustify its Spotify-ish look.
//!
//! Everything here is drawn from primitives (no icon font, no SVG): triangles,
//! rounded rectangles, circles and text galleys.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Galley, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

use super::theme;
use crate::demo;
use crate::spotify::models::{Episode, Track};

// ------------------------------------------------------------------------ icons

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    RepeatOne,
    Home,
    HomeFilled,
    Search,
    Library,
    LibraryFilled,
    Heart,
    HeartFilled,
    Plus,
    More,
    Device,
    Back,
    Forward,
    Volume,
    Close,
    External,
    Bars,
    Music,
    Queue,
    Check,
    /// A microphone — the "Tekst utworu" button.
    Lyrics,
    Spotify,
}

/// What a dragged track row carries: the row index (for reordering) and the
/// track itself, so drop targets outside the table (the sidebar playlists) can
/// use it without knowing which view the drag started in.
#[derive(Clone)]
pub struct DraggedTrack {
    pub index: usize,
    pub track: Track,
}

/// An eased `0..=1` value for a hover state, so hovers fade instead of popping.
fn hover_t(ui: &Ui, response: &Response, hovered: bool) -> f32 {
    ui.ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.12)
}

fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

fn line_width(rect: Rect, ratio: f32) -> f32 {
    (rect.width().min(rect.height()) * ratio).max(1.0)
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new(line_width(rect, 0.1), color);
    match icon {
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![at(rect, 0.2, 0.1), at(rect, 0.88, 0.5), at(rect, 0.2, 0.9)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            for (left, right) in [(0.22_f32, 0.4_f32), (0.6, 0.78)] {
                painter.rect_filled(
                    Rect::from_min_max(at(rect, left, 0.12), at(rect, right, 0.88)),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        Icon::Next => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(rect, 0.1, 0.12),
                    at(rect, 0.68, 0.5),
                    at(rect, 0.1, 0.88),
                ],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.74, 0.12), at(rect, 0.88, 0.88)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Prev => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(rect, 0.9, 0.12),
                    at(rect, 0.32, 0.5),
                    at(rect, 0.9, 0.88),
                ],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.12, 0.12), at(rect, 0.26, 0.88)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Shuffle => {
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.06, 0.28),
                    at(rect, 0.3, 0.28),
                    at(rect, 0.68, 0.72),
                    at(rect, 0.82, 0.72),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.06, 0.72),
                    at(rect, 0.3, 0.72),
                    at(rect, 0.68, 0.28),
                    at(rect, 0.82, 0.28),
                ],
                stroke,
            ));
            for y in [0.72_f32, 0.28] {
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        at(rect, 0.78, y - 0.1),
                        at(rect, 0.94, y),
                        at(rect, 0.78, y + 0.1),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Repeat | Icon::RepeatOne => {
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.14, 0.66),
                    at(rect, 0.14, 0.38),
                    at(rect, 0.26, 0.26),
                    at(rect, 0.74, 0.26),
                    at(rect, 0.86, 0.38),
                    at(rect, 0.86, 0.58),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.86, 0.66),
                    at(rect, 0.86, 0.74),
                    at(rect, 0.74, 0.74),
                    at(rect, 0.14, 0.74),
                    at(rect, 0.14, 0.7),
                ],
                stroke,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(rect, 0.8, 0.62),
                    at(rect, 0.94, 0.74),
                    at(rect, 0.8, 0.86),
                ],
                color,
                Stroke::NONE,
            ));
            if icon == Icon::RepeatOne {
                painter.text(
                    at(rect, 0.5, 0.5),
                    Align2::CENTER_CENTER,
                    "1",
                    FontId::proportional(rect.height() * 0.34),
                    color,
                );
            }
        }
        Icon::Home | Icon::HomeFilled => {
            let filled = icon == Icon::HomeFilled;
            if filled {
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        at(rect, 0.5, 0.08),
                        at(rect, 0.94, 0.44),
                        at(rect, 0.84, 0.44),
                        at(rect, 0.84, 0.9),
                        at(rect, 0.16, 0.9),
                        at(rect, 0.16, 0.44),
                        at(rect, 0.06, 0.44),
                    ],
                    color,
                    Stroke::NONE,
                ));
            } else {
                painter.add(egui::Shape::line(
                    vec![at(rect, 0.1, 0.46), at(rect, 0.5, 0.1), at(rect, 0.9, 0.46)],
                    stroke,
                ));
                painter.rect_stroke(
                    Rect::from_min_max(at(rect, 0.22, 0.46), at(rect, 0.78, 0.9)),
                    CornerRadius::same(1),
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        Icon::Search => {
            painter.circle_stroke(
                at(rect, 0.44, 0.44),
                rect.width() * 0.3,
                Stroke::new(line_width(rect, 0.11), color),
            );
            painter.add(egui::Shape::line(
                vec![at(rect, 0.66, 0.66), at(rect, 0.92, 0.92)],
                Stroke::new(line_width(rect, 0.13), color),
            ));
        }
        Icon::Library | Icon::LibraryFilled => {
            let filled = icon == Icon::LibraryFilled;
            let bars = [(0.14_f32, 0.16_f32), (0.42, 0.08), (0.7, 0.2)];
            for (x, inset) in bars {
                let bar = Rect::from_min_max(at(rect, x, inset), at(rect, x + 0.14, 0.9));
                if filled {
                    painter.rect_filled(bar, CornerRadius::same(1), color);
                } else {
                    painter.rect_stroke(bar, CornerRadius::same(1), stroke, StrokeKind::Middle);
                }
            }
        }
        Icon::Heart | Icon::HeartFilled => {
            if icon == Icon::HeartFilled {
                painter.circle_filled(at(rect, 0.32, 0.36), rect.width() * 0.22, color);
                painter.circle_filled(at(rect, 0.68, 0.36), rect.width() * 0.22, color);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        at(rect, 0.1, 0.42),
                        at(rect, 0.9, 0.42),
                        at(rect, 0.5, 0.92),
                    ],
                    color,
                    Stroke::NONE,
                ));
            } else {
                painter.circle_stroke(
                    at(rect, 0.32, 0.36),
                    rect.width() * 0.21,
                    Stroke::new(line_width(rect, 0.09), color),
                );
                painter.circle_stroke(
                    at(rect, 0.68, 0.36),
                    rect.width() * 0.21,
                    Stroke::new(line_width(rect, 0.09), color),
                );
                painter.add(egui::Shape::line(
                    vec![
                        at(rect, 0.13, 0.44),
                        at(rect, 0.5, 0.9),
                        at(rect, 0.87, 0.44),
                    ],
                    Stroke::new(line_width(rect, 0.09), color),
                ));
            }
        }
        Icon::Plus => {
            painter.add(egui::Shape::line(
                vec![at(rect, 0.5, 0.12), at(rect, 0.5, 0.88)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![at(rect, 0.12, 0.5), at(rect, 0.88, 0.5)],
                stroke,
            ));
        }
        Icon::More => {
            for x in [0.18_f32, 0.46, 0.74] {
                painter.circle_filled(at(rect, x, 0.5), rect.width() * 0.075, color);
            }
        }
        Icon::Device => {
            painter.rect_stroke(
                Rect::from_min_max(at(rect, 0.14, 0.2), at(rect, 0.86, 0.68)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Middle,
            );
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.38, 0.76), at(rect, 0.62, 0.84)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Back | Icon::Forward => {
            let mirror = icon == Icon::Forward;
            let x = |value: f32| if mirror { 1.0 - value } else { value };
            painter.add(egui::Shape::line(
                vec![
                    at(rect, x(0.62), 0.12),
                    at(rect, x(0.34), 0.5),
                    at(rect, x(0.62), 0.88),
                ],
                stroke,
            ));
        }
        Icon::Volume => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(rect, 0.1, 0.36),
                    at(rect, 0.28, 0.36),
                    at(rect, 0.46, 0.16),
                    at(rect, 0.46, 0.84),
                    at(rect, 0.28, 0.64),
                    at(rect, 0.1, 0.64),
                ],
                color,
                Stroke::NONE,
            ));
            for (index, ratio) in [0.18_f32, 0.3].iter().enumerate() {
                let radius = rect.width() * ratio;
                let center = at(rect, 0.44, 0.5);
                let mut points = Vec::new();
                let steps = 12;
                let start = -0.9_f32;
                let end = 0.9_f32;
                for step in 0..=steps {
                    let angle = start + (end - start) * (step as f32 / steps as f32);
                    points.push(Pos2::new(
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    ));
                }
                let _ = index;
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(line_width(rect, 0.08), color),
                ));
            }
        }
        Icon::Close => {
            painter.add(egui::Shape::line(
                vec![at(rect, 0.2, 0.2), at(rect, 0.8, 0.8)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![at(rect, 0.8, 0.2), at(rect, 0.2, 0.8)],
                stroke,
            ));
        }
        Icon::External => {
            painter.rect_stroke(
                Rect::from_min_max(at(rect, 0.12, 0.3), at(rect, 0.7, 0.88)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Middle,
            );
            painter.add(egui::Shape::line(
                vec![at(rect, 0.44, 0.56), at(rect, 0.88, 0.12)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.62, 0.12),
                    at(rect, 0.88, 0.12),
                    at(rect, 0.88, 0.38),
                ],
                stroke,
            ));
        }
        Icon::Bars => {
            let heights = [0.5_f32, 0.86, 0.66];
            for (index, height) in heights.iter().enumerate() {
                let x = 0.18 + index as f32 * 0.26;
                let bar = Rect::from_min_max(
                    at(rect, x, 0.5 - height / 2.0),
                    at(rect, x + 0.14, 0.5 + height / 2.0),
                );
                painter.rect_filled(bar, CornerRadius::same(1), color);
            }
        }
        Icon::Queue => {
            for (index, y) in [0.28_f32, 0.5, 0.72].iter().enumerate() {
                let width = if index == 1 { 0.62 } else { 0.82 };
                painter.rect_filled(
                    Rect::from_min_max(at(rect, 0.12, y - 0.06), at(rect, 0.12 + width, y + 0.06)),
                    CornerRadius::same(1),
                    color,
                );
            }
        }
        Icon::Music => {
            painter.circle_filled(at(rect, 0.3, 0.74), rect.width() * 0.16, color);
            painter.add(egui::Shape::line(
                vec![at(rect, 0.44, 0.72), at(rect, 0.44, 0.18)],
                Stroke::new(line_width(rect, 0.1), color),
            ));
            painter.add(egui::Shape::line(
                vec![at(rect, 0.44, 0.2), at(rect, 0.8, 0.34), at(rect, 0.8, 0.5)],
                Stroke::new(line_width(rect, 0.1), color),
            ));
        }
        Icon::Lyrics => {
            // capsule body
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.38, 0.1), at(rect, 0.62, 0.58)),
                CornerRadius::same((rect.width() * 0.12).max(1.0) as u8),
                color,
            );
            // cradle
            let cradle = Stroke::new(line_width(rect, 0.09), color);
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.26, 0.42),
                    at(rect, 0.26, 0.58),
                    at(rect, 0.74, 0.58),
                    at(rect, 0.74, 0.42),
                ],
                cradle,
            ));
            // stand
            painter.add(egui::Shape::line(
                vec![at(rect, 0.5, 0.58), at(rect, 0.5, 0.84)],
                cradle,
            ));
            painter.add(egui::Shape::line(
                vec![at(rect, 0.32, 0.88), at(rect, 0.68, 0.88)],
                cradle,
            ));
        }
        Icon::Check => {
            painter.add(egui::Shape::line(
                vec![
                    at(rect, 0.16, 0.52),
                    at(rect, 0.42, 0.78),
                    at(rect, 0.86, 0.22),
                ],
                Stroke::new(line_width(rect, 0.12), color),
            ));
        }
        Icon::Spotify => {
            painter.circle_filled(rect.center(), rect.width() * 0.5, color);
            let arc = Stroke::new(line_width(rect, 0.09), Color32::BLACK);
            for (index, ratio) in [0.34_f32, 0.24, 0.15].iter().enumerate() {
                let y = 0.38 + index as f32 * 0.14;
                let mut points = Vec::new();
                for step in 0..=10 {
                    let t = step as f32 / 10.0;
                    let x = 0.24 + 0.52 * t;
                    let bend = (t - 0.5).abs() * 0.5;
                    points.push(at(rect, x, y + bend * 0.35 - 0.12 + ratio * 0.0));
                }
                painter.add(egui::Shape::line(points, arc));
            }
        }
    }
}

// ----------------------------------------------------------------- text helper

/// Lay out `text` on a single line, trimming it with `…` when it does not fit.
pub fn fitted_text(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if galley.size().x <= max_width || max_width <= 10.0 {
        return galley;
    }

    let characters: Vec<char> = text.chars().collect();
    let mut low = 0_usize;
    let mut high = characters.len();

    while low < high {
        let mid = (low + high + 1) / 2;
        let candidate: String = characters[..mid].iter().collect::<String>() + "…";
        let width = painter
            .layout_no_wrap(candidate, font.clone(), color)
            .size()
            .x;
        if width <= max_width {
            low = mid;
        } else {
            high = mid.saturating_sub(1);
        }
    }

    let truncated: String = characters[..low].iter().collect::<String>() + "…";
    painter.layout_no_wrap(truncated, font, color)
}

/// Paint a single line of text, trimmed to `max_width`.
pub fn paint_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) {
    let galley = fitted_text(painter, text, font, color, max_width);
    let size = galley.size();
    let offset = Vec2::new(
        match align.x() {
            egui::Align::Min => 0.0,
            egui::Align::Center => -size.x / 2.0,
            egui::Align::Max => -size.x,
        },
        match align.y() {
            egui::Align::Min => 0.0,
            egui::Align::Center => -size.y / 2.0,
            egui::Align::Max => -size.y,
        },
    );
    painter.galley(pos + offset, galley, color);
}

// --------------------------------------------------------------- cover artwork

fn gradient_round_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    let steps = 40;
    for step in 0..steps {
        let t0 = step as f32 / steps as f32;
        let t1 = (step + 1) as f32 / steps as f32;
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1;
        let inset = corner_inset(rect, radius, y0).max(corner_inset(rect, radius, y1));
        let band = Rect::from_min_max(
            Pos2::new(rect.left() + inset, y0),
            Pos2::new(rect.right() - inset, y1),
        );
        painter.rect_filled(band, CornerRadius::ZERO, theme::mix(top, bottom, t0));
    }
}

fn gradient_cover(painter: &egui::Painter, rect: Rect, seed: &str, radius: f32) {
    let (top, bottom) = demo::cover_colors(seed);
    let steps = 40;
    for step in 0..steps {
        let t0 = step as f32 / steps as f32;
        let t1 = (step + 1) as f32 / steps as f32;
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1;
        let inset = corner_inset(rect, radius, y0).max(corner_inset(rect, radius, y1));
        let band = Rect::from_min_max(
            Pos2::new(rect.left() + inset, y0),
            Pos2::new(rect.right() - inset, y1),
        );
        painter.rect_filled(band, CornerRadius::ZERO, theme::mix(top, bottom, t0));
    }
}

fn corner_inset(rect: Rect, radius: f32, y: f32) -> f32 {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    if radius <= 0.5 {
        return 0.0;
    }
    let distance = (y - rect.top()).max(0.0).min(rect.bottom() - y).max(0.0);
    if distance >= radius {
        0.0
    } else {
        let leftover = radius - distance;
        radius - (radius * radius - leftover * leftover).max(0.0).sqrt()
    }
}

/// Paint a cover: a network image when there is one, a gradient otherwise.
pub fn paint_cover(
    painter: &egui::Painter,
    rect: Rect,
    url: Option<&str>,
    seed: &str,
    radius: f32,
    ui_for_image: Option<&Ui>,
) {
    match (url, ui_for_image) {
        (Some(url), Some(ui)) if url.starts_with("http") => {
            egui::Image::from_uri(url.to_owned())
                .corner_radius(CornerRadius::same(radius.clamp(0.0, 255.0) as u8))
                .paint_at(ui, rect);
        }
        _ => {
            gradient_cover(painter, rect, seed, radius);
            let initial = seed
                .chars()
                .find(|character| character.is_alphanumeric())
                .map(|character| character.to_uppercase().to_string())
                .unwrap_or_default();
            if rect.width() > 34.0 {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(rect.width() * 0.32),
                    theme::alpha(Color32::WHITE, 0.55),
                );
            }
        }
    }
}

/// Allocate a cover image in the current layout.
pub fn cover(ui: &mut Ui, url: Option<&str>, seed: &str, size: f32, radius: f32) -> Response {
    match url {
        Some(url) if url.starts_with("http") => ui.add(
            egui::Image::from_uri(url.to_owned())
                .fit_to_exact_size(Vec2::splat(size))
                .corner_radius(CornerRadius::same(radius.clamp(0.0, 255.0) as u8)),
        ),
        _ => {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            gradient_cover(ui.painter(), rect, seed, radius);
            if size > 34.0 {
                let initial = seed
                    .chars()
                    .find(|character| character.is_alphanumeric())
                    .map(|character| character.to_uppercase().to_string())
                    .unwrap_or_default();
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(size * 0.3),
                    theme::alpha(Color32::WHITE, 0.5),
                );
            }
            response
        }
    }
}

// --------------------------------------------------------------------- buttons

pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, color: Color32, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = hover_t(ui, &response, response.hovered());
    if t > 0.01 {
        ui.painter().circle_filled(
            rect.center(),
            rect.width() * 0.5,
            theme::alpha(theme::HOVER, t),
        );
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(size * 0.55)),
        icon,
        theme::mix(color, theme::TEXT, t),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

pub fn transport_button(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = hover_t(ui, &response, response.hovered());
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(size * 0.62)),
        icon,
        theme::mix(color, theme::TEXT, t),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The big green circle with a play/pause glyph.
pub fn play_fab(ui: &mut Ui, playing: bool, size: f32) -> Response {
    // A little extra room so the hover scale never clips.
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size + 6.0), Sense::click());
    let t = hover_t(ui, &response, response.hovered());
    let scale = 1.0 + 0.07 * t;
    let radius = size * 0.5 * scale;
    let center = rect.center();
    let color = theme::mix(theme::GREEN, theme::GREEN_BRIGHT, t);
    ui.painter().circle_filled(
        center + Vec2::new(0.0, 2.0 + 2.0 * t),
        radius,
        Color32::from_black_alpha(60 + 50 * t as u8),
    );
    ui.painter().circle_filled(center, radius, color);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(size * 0.42 * scale)),
        if playing { Icon::Pause } else { Icon::Play },
        Color32::BLACK,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn pill(ui: &mut Ui, label: &str, active: bool) -> Response {
    let text = egui::RichText::new(label).size(12.5).color(if active {
        Color32::BLACK
    } else {
        theme::TEXT
    });
    ui.add(
        egui::Button::new(text)
            .fill(if active {
                theme::TEXT
            } else {
                theme::SURFACE_2
            })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(99))
            .min_size(Vec2::new(0.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn green_button(ui: &mut Ui, label: &str, icon: Option<Icon>) -> Response {
    let mut text = String::new();
    if icon.is_some() {
        text.push_str("   ");
    }
    text.push_str(label);

    let button = egui::Button::new(
        egui::RichText::new(text)
            .size(13.5)
            .strong()
            .color(Color32::BLACK),
    )
    .fill(theme::GREEN)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(99))
    .min_size(Vec2::new(120.0, 42.0));

    let response = ui.add(button);
    if let Some(icon) = icon {
        let rect = response.rect;
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.left() + 26.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            icon,
            Color32::BLACK,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn ghost_button(ui: &mut Ui, label: &str) -> Response {
    let button = egui::Button::new(
        egui::RichText::new(label)
            .size(12.5)
            .color(theme::TEXT_MUTED),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::new(1.0, theme::BORDER))
    .corner_radius(CornerRadius::same(99))
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(button)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ navigation

pub fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let hovered = response.hovered();

    if selected || hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            if selected {
                theme::SURFACE_2
            } else {
                theme::SURFACE
            },
        );
    }

    paint_icon(
        ui.painter(),
        Rect::from_min_size(
            Pos2::new(rect.left() + 14.0, rect.center().y - 9.0),
            Vec2::splat(18.0),
        ),
        icon,
        if selected || hovered {
            theme::TEXT
        } else {
            theme::TEXT_MUTED
        },
    );

    paint_text(
        ui.painter(),
        Pos2::new(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(14.0),
        if selected {
            theme::TEXT
        } else {
            theme::TEXT_MUTED
        },
        rect.width() - 54.0,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A playlist / library row in the sidebar.
pub fn sidebar_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    art: Option<&str>,
    seed: &str,
    selected: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::click());
    let hovered = response.hovered();

    if selected || hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            if selected {
                theme::SURFACE_2
            } else {
                theme::SURFACE
            },
        );
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.center().y - 18.0),
        Vec2::splat(36.0),
    );
    paint_cover(ui.painter(), art_rect, art, seed, 4.0, Some(ui));

    let text_left = art_rect.right() + 10.0;
    let max_width = rect.right() - text_left - 8.0;
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        theme::font(13.5),
        if selected { theme::TEXT } else { theme::TEXT },
        max_width,
    );
    if !subtitle.is_empty() {
        paint_text(
            ui.painter(),
            Pos2::new(text_left, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            subtitle,
            theme::font(11.5),
            theme::TEXT_MUTED,
            max_width,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ----------------------------------------------------------------------- cards

pub struct CardResponse {
    /// The card body was clicked (open it).
    pub clicked: bool,
    /// The little play button on the cover was clicked.
    pub play: bool,
}

/// A circular "artist" card, like Spotify's artist shelves.
pub fn artist_card(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    art: Option<&str>,
    seed: &str,
    width: f32,
) -> CardResponse {
    let art_size = width - 24.0;
    let height = art_size + 24.0 + 44.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("card-hover"), hovered, 0.14);

    ui.painter().rect_filled(
        rect,
        CornerRadius::same(8),
        theme::mix(theme::SURFACE, theme::SURFACE_2, t),
    );

    let art_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 12.0 + art_size / 2.0),
        Vec2::splat(art_size),
    );
    paint_cover(ui.painter(), art_rect, art, seed, art_size / 2.0, Some(ui));

    paint_text(
        ui.painter(),
        Pos2::new(rect.center().x, art_rect.bottom() + 20.0),
        Align2::CENTER_CENTER,
        title,
        theme::font(14.0),
        theme::TEXT,
        art_size,
    );
    paint_text(
        ui.painter(),
        Pos2::new(rect.center().x, art_rect.bottom() + 38.0),
        Align2::CENTER_CENTER,
        subtitle,
        theme::font(11.5),
        theme::TEXT_MUTED,
        art_size,
    );

    CardResponse {
        clicked: response.clicked(),
        play: false,
    }
}

pub fn card(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    art: Option<&str>,
    seed: &str,
    width: f32,
) -> CardResponse {
    let art_size = width - 24.0;
    let height = art_size + 24.0 + 44.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("card-hover"), hovered, 0.14);

    ui.painter().rect_filled(
        rect,
        CornerRadius::same(8),
        theme::mix(theme::SURFACE, theme::SURFACE_2, t),
    );

    let art_rect = Rect::from_min_size(rect.min + Vec2::splat(12.0), Vec2::splat(art_size));
    paint_cover(ui.painter(), art_rect, art, seed, 6.0, Some(ui));

    let play_rect = Rect::from_center_size(
        art_rect.right_bottom() + Vec2::new(-26.0, -26.0),
        Vec2::splat(44.0),
    );
    let mut play = false;
    if t > 0.01 {
        let slide = Vec2::new(0.0, 8.0 * (1.0 - t));
        let center = play_rect.center() + slide;
        let green = theme::alpha(theme::GREEN, t);
        ui.painter().circle_filled(
            center + Vec2::new(0.0, 2.0),
            play_rect.width() * 0.5,
            Color32::from_black_alpha((90.0 * t) as u8),
        );
        ui.painter()
            .circle_filled(center, play_rect.width() * 0.5, green);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(center, Vec2::splat(18.0)),
            Icon::Play,
            theme::alpha(Color32::BLACK, t),
        );
    }
    if hovered && response.clicked() {
        if let Some(position) = response.interact_pointer_pos() {
            play = play_rect.contains(position);
        }
    }

    paint_text(
        ui.painter(),
        Pos2::new(rect.left() + 12.0, art_rect.bottom() + 20.0),
        Align2::LEFT_CENTER,
        title,
        theme::font(14.0),
        theme::TEXT,
        art_size,
    );
    paint_text(
        ui.painter(),
        Pos2::new(rect.left() + 12.0, art_rect.bottom() + 38.0),
        Align2::LEFT_CENTER,
        subtitle,
        theme::font(11.5),
        theme::TEXT_MUTED,
        art_size,
    );

    CardResponse {
        clicked: response.clicked() && !play,
        play,
    }
}

// ----------------------------------------------------------------- track table

/// Something the user did to a row of the track table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackAction {
    Play(usize),
    ToggleLike(usize),
    AddToQueue(usize),
    OpenAlbum(usize),
    OpenArtist(usize),
    /// `(row, playlist id)` — "Dodaj do playlisty" from the row menu.
    AddToPlaylist(usize, String),
    /// Drop the row from the playlist we are looking at.
    RemoveFromPlaylist(usize),
    /// Drag & drop: `insert_at` is the slot the row was dropped into (`0..=len`).
    MoveTrack {
        from: usize,
        insert_at: usize,
    },
}

pub struct TrackTable<'a> {
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: &'a std::collections::HashSet<String>,
    pub show_album: bool,
    pub show_added: bool,
    /// ISO timestamps, aligned with `tracks`, for the "added" column.
    pub added: Option<&'a [String]>,
    pub dense: bool,
    /// `(id, name)` of the playlists the user may add to, for the row menu.
    pub playlists: &'a [(String, String)],
    /// Show "Usuń z playlisty" (the open playlist is ours).
    pub own_playlist: bool,
    /// Allow dragging rows to reorder.
    pub reorderable: bool,
}

impl<'a> TrackTable<'a> {
    pub fn new(
        current: Option<&'a str>,
        playing: bool,
        liked: &'a std::collections::HashSet<String>,
    ) -> Self {
        Self {
            current,
            playing,
            liked,
            show_album: true,
            show_added: false,
            added: None,
            dense: false,
            playlists: &[],
            own_playlist: false,
            reorderable: false,
        }
    }

    /// Offer "Dodaj do playlisty" with these `(id, name)` entries.
    pub fn with_playlists(mut self, playlists: &'a [(String, String)]) -> Self {
        self.playlists = playlists;
        self
    }

    /// The playlist on screen belongs to the user: allow removing tracks.
    pub fn own_playlist(mut self, own: bool) -> Self {
        self.own_playlist = own;
        self
    }

    /// Compact rows (44 px instead of 52 px).
    pub fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Allow drag & drop reordering.
    pub fn reorderable(mut self, reorderable: bool) -> Self {
        self.reorderable = reorderable;
        self
    }
}

/// The column header above a track table.
pub fn track_table_header(ui: &mut Ui, table: &TrackTable<'_>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::hover());
    let painter = ui.painter();
    let y = rect.center().y;

    paint_text(
        painter,
        Pos2::new(rect.left() + 40.0, y),
        Align2::RIGHT_CENTER,
        "#",
        theme::font(11.5),
        theme::TEXT_FAINT,
        40.0,
    );
    paint_text(
        painter,
        Pos2::new(rect.left() + 104.0, y),
        Align2::LEFT_CENTER,
        "TYTUŁ",
        theme::font(11.5),
        theme::TEXT_FAINT,
        200.0,
    );

    let mut right = rect.right() - 16.0;
    paint_text(
        painter,
        Pos2::new(right, y),
        Align2::RIGHT_CENTER,
        "CZAS",
        theme::font(11.5),
        theme::TEXT_FAINT,
        60.0,
    );
    right -= 64.0;

    if table.show_added {
        paint_text(
            painter,
            Pos2::new(right, y),
            Align2::RIGHT_CENTER,
            "DODANO",
            theme::font(11.5),
            theme::TEXT_FAINT,
            110.0,
        );
        right -= 120.0;
    }

    if table.show_album {
        let width = (rect.width() * 0.26).clamp(120.0, 260.0);
        paint_text(
            painter,
            Pos2::new(right - width, y),
            Align2::LEFT_CENTER,
            "ALBUM",
            theme::font(11.5),
            theme::TEXT_FAINT,
            width,
        );
    }

    divider(ui);
}

pub fn track_table(ui: &mut Ui, tracks: &[Track], table: &TrackTable<'_>) -> Option<TrackAction> {
    let mut action: Option<TrackAction> = None;
    let width = ui.available_width();
    let row_height = if table.dense { 44.0 } else { 52.0 };
    let art_size = if table.dense { 36.0 } else { 40.0 };

    for (index, track) in tracks.iter().enumerate() {
        // Every row is draggable: dropping one on a playlist in the sidebar adds
        // it there, exactly like Spotify. Reordering additionally needs
        // `table.reorderable`.
        let sense = Sense::click_and_drag();
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_height), sense);
        let hovered = response.hovered();
        let is_current = table
            .current
            .map(|id| track.id.as_deref() == Some(id))
            .unwrap_or(false);
        let is_liked = track
            .id
            .as_ref()
            .map(|id| table.liked.contains(id))
            .unwrap_or(false);

        let row_t = ui.ctx().animate_bool_with_time(
            response.id.with("row-hover"),
            hovered || is_current,
            0.10,
        );
        if row_t > 0.01 {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(4),
                theme::alpha(theme::TEXT, if is_current { 0.07 } else { 0.05 } * row_t),
            );
        }

        // --- number / play / bars ------------------------------------------
        let number_rect = Rect::from_min_size(rect.min, Vec2::new(64.0, row_height));
        if hovered {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(number_rect.center(), Vec2::splat(14.0)),
                Icon::Play,
                theme::TEXT,
            );
        } else if is_current && table.playing {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(number_rect.center(), Vec2::splat(14.0)),
                Icon::Bars,
                theme::GREEN,
            );
        } else {
            paint_text(
                ui.painter(),
                Pos2::new(rect.left() + 56.0, rect.center().y),
                Align2::RIGHT_CENTER,
                &(index + 1).to_string(),
                theme::font(13.5),
                theme::TEXT_MUTED,
                40.0,
            );
        }

        // --- cover + title / artist ----------------------------------------
        let art_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 72.0, rect.center().y - art_size / 2.0),
            Vec2::splat(art_size),
        );
        paint_cover(
            ui.painter(),
            art_rect,
            track.art().as_deref(),
            &track.name,
            3.0,
            Some(ui),
        );

        let title_left = art_rect.right() + 12.0;

        // --- right hand columns --------------------------------------------
        let mut right = rect.right() - 16.0;
        paint_text(
            ui.painter(),
            Pos2::new(right, rect.center().y),
            Align2::RIGHT_CENTER,
            &track.duration_label(),
            theme::font(13.0),
            theme::TEXT_MUTED,
            48.0,
        );
        right -= 60.0;

        let more_rect = Rect::from_min_size(
            Pos2::new(right - 28.0, rect.center().y - 14.0),
            Vec2::splat(28.0),
        );
        let more_response = ui.interact(
            more_rect,
            ui.scope_id().with(("track-more", index)),
            Sense::click(),
        );
        if hovered || more_response.hovered() {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(more_rect.center(), Vec2::splat(16.0)),
                Icon::More,
                theme::TEXT_MUTED,
            );
        }
        right -= 34.0;

        let like_rect = Rect::from_min_size(
            Pos2::new(right - 28.0, rect.center().y - 14.0),
            Vec2::splat(28.0),
        );
        let like_response = ui.interact(
            like_rect,
            ui.scope_id().with(("track-like", index)),
            Sense::click(),
        );
        if is_liked || hovered || like_response.hovered() {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(like_rect.center(), Vec2::splat(16.0)),
                if is_liked {
                    Icon::HeartFilled
                } else {
                    Icon::Heart
                },
                if is_liked {
                    theme::GREEN
                } else {
                    theme::TEXT_MUTED
                },
            );
        }
        right -= 34.0;

        if table.show_added {
            let added = table
                .added
                .and_then(|added| added.get(index))
                .map(|value| crate::spotify::models::format_added(value))
                .unwrap_or_default();
            paint_text(
                ui.painter(),
                Pos2::new(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &added,
                theme::font(12.5),
                theme::TEXT_MUTED,
                110.0,
            );
            right -= 120.0;
        }

        let album_width = if table.show_album {
            (rect.width() * 0.26).clamp(120.0, 260.0)
        } else {
            0.0
        };
        if album_width > 0.0 {
            paint_text(
                ui.painter(),
                Pos2::new(right - album_width, rect.center().y),
                Align2::LEFT_CENTER,
                &track.album_name(),
                theme::font(12.5),
                theme::TEXT_MUTED,
                album_width - 12.0,
            );
            right -= album_width + 8.0;
        }

        let text_width = (right - title_left).max(80.0);
        let title_color = if is_current {
            theme::GREEN
        } else {
            theme::TEXT
        };
        paint_text(
            ui.painter(),
            Pos2::new(title_left, rect.center().y - 9.0),
            Align2::LEFT_CENTER,
            &track.name,
            theme::font(14.0),
            title_color,
            text_width,
        );
        paint_text(
            ui.painter(),
            Pos2::new(title_left, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            &track.artists_line(),
            theme::font(12.0),
            theme::TEXT_MUTED,
            text_width,
        );

        // --- interactions ---------------------------------------------------
        if like_response.clicked() {
            action = Some(TrackAction::ToggleLike(index));
        } else if more_response.clicked() {
            // handled by the popup below
        } else if response.clicked() {
            action = Some(TrackAction::Play(index));
        }

        let menu = |ui: &mut Ui, action: &mut Option<TrackAction>| {
            if ui.button("Odtwarzaj").clicked() {
                *action = Some(TrackAction::Play(index));
                ui.close();
            }
            if ui.button("Dodaj do kolejki").clicked() {
                *action = Some(TrackAction::AddToQueue(index));
                ui.close();
            }
            if ui
                .button(if is_liked {
                    "Usuń z polubionych"
                } else {
                    "Polub"
                })
                .clicked()
            {
                *action = Some(TrackAction::ToggleLike(index));
                ui.close();
            }
            if !table.playlists.is_empty() {
                ui.menu_button("Dodaj do playlisty", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for (id, name) in table.playlists {
                                if ui.button(name).clicked() {
                                    *action = Some(TrackAction::AddToPlaylist(index, id.clone()));
                                    ui.close();
                                }
                            }
                        });
                });
            }
            ui.separator();
            if ui.button("Przejdź do albumu").clicked() {
                *action = Some(TrackAction::OpenAlbum(index));
                ui.close();
            }
            if ui.button("Przejdź do artysty").clicked() {
                *action = Some(TrackAction::OpenArtist(index));
                ui.close();
            }
            ui.separator();
            if !track.uri.is_empty() && ui.button("Kopiuj link do utworu").clicked() {
                ui.ctx().copy_text(track.uri.clone());
                ui.close();
            }
            if table.own_playlist {
                if ui.button("Usuń z playlisty").clicked() {
                    *action = Some(TrackAction::RemoveFromPlaylist(index));
                    ui.close();
                }
            }
        };

        let _ = egui::Popup::menu(&more_response).show(|ui| menu(ui, &mut action));
        let _ = response.context_menu(|ui| menu(ui, &mut action));

        // --- drag & drop ---------------------------------------------------
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedTrack {
                index,
                track: track.clone(),
            });
        }

        if !table.reorderable {
            continue;
        }

        let pointer_y = ui
            .ctx()
            .pointer_interact_pos()
            .map(|position| position.y)
            .unwrap_or(rect.center().y);
        let insert_at = if pointer_y > rect.center().y {
            index + 1
        } else {
            index
        };

        // Where the dragged row would land — draw the same green line Spotify does.
        if let Some(payload) = response.dnd_hover_payload::<DraggedTrack>() {
            let from = payload.index;
            if insert_at != from && insert_at != from + 1 {
                let y = if insert_at > index {
                    rect.bottom()
                } else {
                    rect.top()
                };
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left() + 6.0, y),
                        Pos2::new(rect.right() - 76.0, y),
                    ],
                    Stroke::new(2.0, theme::GREEN),
                );
            }
        }

        if let Some(payload) = response.dnd_release_payload::<DraggedTrack>() {
            let from = payload.index;
            if insert_at != from && insert_at != from + 1 {
                action = Some(TrackAction::MoveTrack { from, insert_at });
            }
        }
    }

    action
}

// ------------------------------------------------------------------- progress

/// A draggable progress bar. The second value is `Some(0..=1)` while dragging.
pub fn progress_bar(
    ui: &mut Ui,
    progress: f32,
    width: f32,
    interactive: bool,
) -> (Response, Option<f32>) {
    let width = width.max(40.0);
    let sense = if interactive {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), sense);
    let active = response.hovered() || response.dragged();
    let height = if active { 5.0 } else { 4.0 };
    let bar = Rect::from_center_size(rect.center(), Vec2::new(width, height));

    ui.painter().rect_filled(
        bar,
        CornerRadius::same(3),
        Color32::from_rgb(0x4d, 0x4d, 0x4d),
    );

    let ratio = progress.clamp(0.0, 1.0);
    let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * ratio, height));
    ui.painter()
        .rect_filled(filled, CornerRadius::same(3), theme::TEXT);

    if active {
        ui.painter().circle_filled(
            bar.min + Vec2::new(bar.width() * ratio, height / 2.0),
            6.0,
            theme::TEXT,
        );
    }

    if !interactive {
        return (response, None);
    }

    let value = if response.dragged() || response.clicked() {
        response
            .interact_pointer_pos()
            .map(|position| ((position.x - bar.left()) / bar.width()).clamp(0.0, 1.0))
    } else {
        None
    };

    (response, value)
}

/// Volume slider; the second value is `Some(0..=1)` while the user drags it.
pub fn volume_bar(ui: &mut Ui, volume: f32, width: f32) -> (Response, Option<f32>) {
    let width = width.max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::click_and_drag());
    let active = response.hovered() || response.dragged();
    let height = if active { 5.0 } else { 4.0 };
    let bar = Rect::from_center_size(rect.center(), Vec2::new(width, height));

    ui.painter().rect_filled(
        bar,
        CornerRadius::same(3),
        Color32::from_rgb(0x4d, 0x4d, 0x4d),
    );

    let ratio = volume.clamp(0.0, 1.0);
    let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * ratio, height));
    ui.painter().rect_filled(
        filled,
        CornerRadius::same(3),
        if active { theme::GREEN } else { theme::TEXT },
    );

    if active {
        ui.painter().circle_filled(
            bar.min + Vec2::new(bar.width() * ratio, height / 2.0),
            6.0,
            theme::GREEN,
        );
    }

    let value = if response.dragged() || response.clicked() {
        response
            .interact_pointer_pos()
            .map(|position| ((position.x - bar.left()) / bar.width()).clamp(0.0, 1.0))
    } else {
        None
    };

    (response, value)
}

// ------------------------------------------------------------------- misc bits

pub fn section_header(ui: &mut Ui, title: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .size(20.0)
                .strong()
                .color(theme::TEXT),
        );
        if let Some(action) = action {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let response = ui.add(
                    egui::Button::new(
                        egui::RichText::new(action)
                            .size(11.5)
                            .strong()
                            .color(theme::TEXT_MUTED),
                    )
                    .frame(false),
                );
                clicked = response.clicked();
            });
        }
    });
    clicked
}

pub fn avatar(ui: &mut Ui, url: Option<&str>, size: f32, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    match url {
        Some(url) if url.starts_with("http") => {
            egui::Image::from_uri(url.to_owned())
                .corner_radius(CornerRadius::same((size / 2.0) as u8))
                .paint_at(ui, rect);
        }
        _ => {
            ui.painter()
                .circle_filled(rect.center(), size / 2.0, theme::SURFACE_2);
            let initial = name
                .chars()
                .next()
                .map(|character| character.to_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                initial,
                FontId::proportional(size * 0.42),
                theme::TEXT_MUTED,
            );
        }
    }
    response
}

pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
        paint_icon(ui.painter(), rect.shrink(6.0), icon, theme::TEXT_FAINT);
        ui.add_space(14.0);
        ui.label(
            egui::RichText::new(title)
                .size(19.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(subtitle)
                .size(13.0)
                .color(theme::TEXT_MUTED),
        );
    });
}

/// Small muted line used when a library filter has nothing to show yet.
pub fn sidebar_hint(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(text)
            .size(11.5)
            .color(theme::TEXT_FAINT),
    );
}

pub fn loading_rows(ui: &mut Ui, rows: usize) {
    for _ in 0..rows {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(0.0, 6.0)),
            CornerRadius::same(6),
            theme::SURFACE,
        );
    }
}

pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, theme::BORDER);
}

// --------------------------------------------------------------- shared bits

/// A rounded "card" panel, like Spotify's rounded sections.
pub fn panel_frame(fill: Color32, radius: u8) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::symmetric(14, 12))
}

pub fn icon_text_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let width = 34.0 + label.chars().count() as f32 * 7.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let hovered = response.hovered();
    let color = if hovered {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    };
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 14.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        icon,
        color,
    );
    paint_text(
        ui.painter(),
        Pos2::new(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::font(13.0),
        color,
        rect.width() - 32.0,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row in the library sidebar (playlist cover, or a round artist photo).
pub fn library_item(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    art: Option<&str>,
    seed: &str,
    circular: bool,
    selected: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 56.0), Sense::click());
    let hovered = response.hovered();

    let t =
        ui.ctx()
            .animate_bool_with_time(response.id.with("row-hover"), selected || hovered, 0.10);
    if t > 0.01 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            theme::alpha(theme::TEXT, if selected { 0.1 } else { 0.05 } * t),
        );
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 22.0),
        Vec2::splat(44.0),
    );
    paint_cover(
        ui.painter(),
        art_rect,
        art,
        seed,
        if circular { 22.0 } else { 4.0 },
        Some(ui),
    );

    let text_left = art_rect.right() + 12.0;
    let max_width = (rect.right() - text_left - 8.0).max(40.0);
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        theme::font(13.5),
        theme::TEXT,
        max_width,
    );
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        subtitle,
        theme::font(11.5),
        theme::TEXT_MUTED,
        max_width,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// -------------------------------------------------------------------- heroes

pub struct Hero<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub meta: String,
    pub art: Option<&'a str>,
    pub seed: &'a str,
    pub circular: bool,
}

/// The big header at the top of a playlist / album / artist page.
pub fn hero(ui: &mut Ui, data: &Hero<'_>) {
    let width = ui.available_width();
    let height = 214.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    let art_size = 184.0;
    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 4.0, rect.bottom() - art_size - 10.0),
        Vec2::splat(art_size),
    );
    paint_cover(
        ui.painter(),
        art_rect,
        data.art,
        data.seed,
        if data.circular { art_size / 2.0 } else { 6.0 },
        Some(ui),
    );

    let painter = ui.painter();
    let text_left = art_rect.right() + 22.0;
    let max_width = (rect.right() - text_left - 8.0).max(160.0);
    let mut y = art_rect.top() + 2.0;

    let kind = fitted_text(
        painter,
        &data.kind.to_uppercase(),
        theme::font(11.5),
        theme::TEXT,
        max_width,
    );
    painter.galley(Pos2::new(text_left, y), kind.clone(), theme::TEXT);
    y += kind.size().y + 6.0;

    let title = painter.layout(
        data.title.to_owned(),
        theme::font(38.0),
        theme::TEXT,
        max_width,
    );
    let title_height = title.size().y.min(100.0);
    painter.galley(Pos2::new(text_left, y), title, theme::TEXT);
    y += title_height + 10.0;

    if let Some(description) = data.description {
        if !description.trim().is_empty() {
            let description = painter.layout(
                description.to_owned(),
                theme::font(12.5),
                theme::TEXT_MUTED,
                max_width,
            );
            let height = description.size().y.min(40.0);
            painter.galley(Pos2::new(text_left, y), description, theme::TEXT_MUTED);
            y += height + 8.0;
        }
    }

    let meta = fitted_text(
        painter,
        &data.meta,
        theme::font(12.5),
        theme::TEXT_MUTED,
        max_width,
    );
    painter.galley(Pos2::new(text_left, y), meta, theme::TEXT_MUTED);
}

// ------------------------------------------------------------- browse tiles

/// A coloured "Browse all" tile from the search page.
pub fn browse_tile(ui: &mut Ui, label: &str, seed: &str, width: f32) -> Response {
    let height = (width * 0.62).max(72.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    let (top, bottom) = crate::demo::cover_colors(seed);
    gradient_round_rect(
        ui.painter(),
        rect,
        8.0,
        theme::mix(top, theme::TEXT, 0.12),
        bottom,
    );

    paint_text(
        ui.painter(),
        Pos2::new(rect.left() + 14.0, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        label,
        theme::font(17.0),
        theme::TEXT,
        rect.width() - 28.0,
    );

    let initial = label
        .chars()
        .next()
        .map(|character| character.to_uppercase().to_string())
        .unwrap_or_default();
    ui.painter().text(
        Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
        Align2::RIGHT_BOTTOM,
        initial,
        FontId::proportional(rect.height() * 0.42),
        theme::alpha(Color32::WHITE, 0.22),
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ------------------------------------------------------------- queue / rows

/// A compact row for the "Next in queue" list in the now-playing panel.
pub fn queue_row(ui: &mut Ui, track: &Track, is_current: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 52.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme::alpha(theme::TEXT, 0.06));
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 4.0, rect.center().y - 20.0),
        Vec2::splat(40.0),
    );
    paint_cover(
        ui.painter(),
        art_rect,
        track.art().as_deref(),
        &track.name,
        4.0,
        Some(ui),
    );

    let text_left = art_rect.right() + 10.0;
    let max_width = (rect.right() - text_left - 8.0).max(40.0);
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &track.name,
        theme::font(13.0),
        if is_current {
            theme::GREEN
        } else {
            theme::TEXT
        },
        max_width,
    );
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &track.artists_line(),
        theme::font(11.5),
        theme::TEXT_MUTED,
        max_width,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------------------------------------------------------- episodes

/// One episode row of a podcast page (title, blurb, date, duration).
pub fn episode_row(
    ui: &mut Ui,
    episode: &Episode,
    current: Option<&str>,
    playing: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 76.0), Sense::click());
    let hovered = response.hovered();
    let is_current = current
        .map(|id| episode.id.as_deref() == Some(id))
        .unwrap_or(false);

    if hovered || is_current {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            theme::alpha(theme::TEXT, if is_current { 0.07 } else { 0.05 }),
        );
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 28.0),
        Vec2::splat(56.0),
    );
    paint_cover(
        ui.painter(),
        art_rect,
        episode.art().as_deref(),
        &episode.name,
        6.0,
        Some(ui),
    );

    // play / pause badge over the artwork on hover
    if hovered {
        ui.painter()
            .circle_filled(art_rect.center(), 16.0, theme::alpha(Color32::BLACK, 0.55));
        paint_icon(
            ui.painter(),
            Rect::from_center_size(art_rect.center(), Vec2::splat(12.0)),
            if is_current && playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            theme::TEXT,
        );
    }

    let text_left = art_rect.right() + 14.0;
    let right_width = 96.0;
    let max_width = (rect.right() - text_left - right_width - 12.0).max(80.0);

    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y - 18.0),
        Align2::LEFT_CENTER,
        &episode.name,
        theme::font(14.0),
        if is_current {
            theme::GREEN
        } else {
            theme::TEXT
        },
        max_width,
    );

    let blurb = episode
        .description
        .as_deref()
        .map(|text| text.replace('\n', " "))
        .unwrap_or_else(|| episode.show_name());
    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y + 2.0),
        Align2::LEFT_CENTER,
        &blurb,
        theme::font(11.5),
        theme::TEXT_MUTED,
        max_width,
    );

    paint_text(
        ui.painter(),
        Pos2::new(text_left, rect.center().y + 20.0),
        Align2::LEFT_CENTER,
        &episode.released(),
        theme::font(11.0),
        theme::TEXT_FAINT,
        max_width,
    );

    paint_text(
        ui.painter(),
        Pos2::new(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        &episode.duration_label(),
        theme::font(12.0),
        theme::TEXT_MUTED,
        64.0,
    );

    // Spotify draws a thin green line for partly listened episodes.
    if let Some(progress) = episode.progress() {
        if progress > 0.0 {
            let line = Rect::from_min_size(
                Pos2::new(rect.left() + 8.0, rect.bottom() - 5.0),
                Vec2::new(width - 16.0, 2.0),
            );
            ui.painter()
                .rect_filled(line, CornerRadius::same(1), theme::alpha(theme::TEXT, 0.14));
            let filled = Rect::from_min_size(
                line.min,
                Vec2::new(line.width() * progress.clamp(0.0, 1.0), 2.0),
            );
            ui.painter().rect_filled(
                filled,
                CornerRadius::same(1),
                if episode.is_finished() {
                    theme::TEXT_FAINT
                } else {
                    theme::GREEN
                },
            );
        }
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
