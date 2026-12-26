//! "Twoja biblioteka" — a grid of every playlist on the account.

use eframe::egui::{self, RichText};

use crate::spotify::models::Playlist;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct LibraryData<'a> {
    pub playlists: &'a [Playlist],
    pub liked_count: usize,
    pub loading: bool,
}

pub enum LibraryAction {
    OpenPlaylist(String),
    OpenLiked,
    PlayPlaylist(String),
    PlayLiked,
}

pub fn show(ui: &mut egui::Ui, data: LibraryData<'_>) -> Option<LibraryAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Twoja biblioteka")
                .size(28.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} playlist", data.playlists.len()))
                    .size(12.0)
                    .color(theme::TEXT_FAINT),
            );
        });
    });
    ui.add_space(16.0);

    if data.playlists.is_empty() && data.loading {
        widgets::loading_rows(ui, 4);
        return action;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);

        // Liked songs tile --------------------------------------------------
        let (tile_rect, tile_response) =
            ui.allocate_exact_size(egui::vec2(168.0, 168.0 + 68.0), egui::Sense::click());
        let hovered = tile_response.hovered();
        ui.painter().rect_filled(
            tile_rect,
            egui::CornerRadius::same(8),
            if hovered {
                theme::SURFACE_2
            } else {
                theme::SURFACE
            },
        );
        let art_rect = egui::Rect::from_min_size(
            tile_rect.min + egui::vec2(12.0, 12.0),
            egui::vec2(144.0, 144.0),
        );
        widgets::paint_cover(
            ui.painter(),
            art_rect,
            None,
            "Polubione utwory",
            6.0,
            Some(ui),
        );
        let center = art_rect.center();
        ui.painter()
            .circle_filled(center, 24.0, theme::alpha(egui::Color32::BLACK, 0.45));
        widgets::paint_icon(
            ui.painter(),
            egui::Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            Icon::HeartFilled,
            theme::TEXT,
        );
        widgets::paint_text(
            ui.painter(),
            egui::Pos2::new(tile_rect.left() + 12.0, art_rect.bottom() + 20.0),
            egui::Align2::LEFT_CENTER,
            "Polubione utwory",
            theme::font(14.0),
            theme::TEXT,
            144.0,
        );
        widgets::paint_text(
            ui.painter(),
            egui::Pos2::new(tile_rect.left() + 12.0, art_rect.bottom() + 38.0),
            egui::Align2::LEFT_CENTER,
            &format!("{} utworów", data.liked_count),
            theme::font(11.5),
            theme::TEXT_MUTED,
            144.0,
        );
        if tile_response.clicked() {
            action = Some(LibraryAction::OpenLiked);
        }

        // Playlists ---------------------------------------------------------
        for playlist in data.playlists {
            let card = widgets::card(
                ui,
                &playlist.name,
                &format!("{} utworów", playlist.track_count()),
                playlist.art().as_deref(),
                &playlist.name,
                168.0,
            );
            if card.play {
                action = Some(LibraryAction::PlayPlaylist(playlist.id.clone()));
            } else if card.clicked {
                action = Some(LibraryAction::OpenPlaylist(playlist.id.clone()));
            }
        }
    });

    ui.add_space(24.0);
    action
}
