//! A playlist (and "Polubione utwory", which is just a playlist we build).

use eframe::egui::{self, RichText};

use crate::spotify::models::{format_duration, Playlist};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct PlaylistData<'a> {
    pub playlist: &'a Playlist,
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: bool,
}

pub enum PlaylistAction {
    PlayAt(usize),
    PlayAll,
    PlayRandom,
}

pub fn show(ui: &mut egui::Ui, data: PlaylistData<'_>) -> Option<PlaylistAction> {
    let mut action = None;
    let tracks = data.playlist.tracks();
    let total_ms: u64 = tracks.iter().map(|track| track.duration_ms).sum();

    // --- hero -------------------------------------------------------------
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (art_rect, _) = ui.allocate_exact_size(egui::vec2(190.0, 190.0), egui::Sense::hover());
        widgets::paint_cover(
            ui.painter(),
            art_rect,
            data.playlist.art().as_deref(),
            &data.playlist.name,
            8.0,
            Some(ui),
        );

        ui.add_space(18.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(if data.liked {
                    "POLUBIONE UTWORY"
                } else if data.playlist.owner.name() == "Spotify" {
                    "PLAYLISTA SPOTIFY"
                } else {
                    "PLAYLISTA"
                })
                .size(11.0)
                .strong()
                .color(theme::TEXT_MUTED),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(&data.playlist.name)
                    .size(38.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(4.0);

            if let Some(description) = &data.playlist.description {
                if !description.trim().is_empty() {
                    ui.label(
                        RichText::new(description)
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                }
            }

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(data.playlist.owner.name())
                        .size(12.5)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(format!(
                        "•  {} utworów  •  {}",
                        data.playlist.track_count(),
                        format_duration(total_ms)
                    ))
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
                );
            });
        });
    });

    ui.add_space(18.0);

    // --- actions ----------------------------------------------------------
    ui.horizontal(|ui| {
        if widgets::play_fab(ui, data.playing && data.current.is_some(), 54.0).clicked() {
            action = Some(PlaylistAction::PlayAll);
        }
        ui.add_space(4.0);
        if widgets::icon_button(ui, Icon::Shuffle, 40.0, theme::TEXT_MUTED, "Losowo")
            .clicked()
        {
            action = Some(PlaylistAction::PlayRandom);
        }
        ui.add_space(4.0);
        if widgets::icon_button(ui, Icon::More, 40.0, theme::TEXT_MUTED, "Więcej").clicked() {
            action = Some(PlaylistAction::PlayAll);
        }
    });

    ui.add_space(12.0);

    // --- track list -------------------------------------------------------
    if tracks.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Music,
            "Ta playlista jest pusta",
            "Dodaj utwory w Spotify, a pojawią się tutaj.",
        );
        return action;
    }

    // header row
    let width = ui.available_width();
    let (header_rect, _) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::hover());
    let painter = ui.painter();
    widgets::paint_text(
        painter,
        egui::Pos2::new(header_rect.left() + 14.0, header_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "#",
        theme::font(11.0),
        theme::TEXT_FAINT,
        40.0,
    );
    widgets::paint_text(
        painter,
        egui::Pos2::new(header_rect.left() + 60.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "TYTUŁ",
        theme::font(11.0),
        theme::TEXT_FAINT,
        200.0,
    );
    widgets::paint_text(
        painter,
        egui::Pos2::new(header_rect.right() - 12.0, header_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "CZAS",
        theme::font(11.0),
        theme::TEXT_FAINT,
        60.0,
    );
    widgets::divider(ui);

    let response = widgets::track_list(ui, &tracks, data.current, data.playing, true);
    if let Some(index) = response.play {
        action = Some(PlaylistAction::PlayAt(index));
    }

    ui.add_space(24.0);
    if data.liked {
        ui.label(
            RichText::new("Polubione utwory są synchronizowane z Twoim kontem Spotify.")
                .size(11.0)
                .color(theme::TEXT_FAINT),
        );
    }

    action
}

/// Build a playlist-shaped struct for the "Liked songs" view.
pub fn liked_playlist(tracks: Vec<crate::spotify::models::Track>) -> Playlist {
    use crate::spotify::models::{Owner, PlaylistTracks};
    let items = tracks
        .into_iter()
        .map(|track| crate::spotify::models::PlaylistTrack {
            track: Some(track),
            added_at: None,
        })
        .collect::<Vec<_>>();

    Playlist {
        id: "liked".to_string(),
        name: "Polubione utwory".to_string(),
        description: Some("Wszystko, co dałeś ♥ na Spotify.".to_string()),
        images: Vec::new(),
        owner: Owner {
            id: Some("me".to_string()),
            display_name: Some("Ty".to_string()),
        },
        tracks: Some(PlaylistTracks {
            total: items.len() as u32,
            items,
        }),
        uri: String::new(),
        snapshot_id: None,
    }
}
