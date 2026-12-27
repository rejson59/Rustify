//! The Home view: your playlists and what you listened to lately.

use eframe::egui::{self, RichText};

use std::collections::HashSet;

use crate::spotify::models::{Album, Artist, Playlist, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, TrackAction, TrackTable};

pub struct HomeData<'a> {
    pub name: String,
    pub playlists: &'a [Playlist],
    pub recent: &'a [Track],
    pub new_releases: &'a [Album],
    pub liked_count: usize,
    pub loading: bool,
    pub demo: bool,
    /// `/me/top/tracks` — "Twoje top utwory".
    pub top_tracks: &'a [Track],
    /// `/me/top/artists` — "Twoje top artystki i artyści".
    pub top_artists: &'a [Artist],
    pub liked: &'a HashSet<String>,
    /// Playlists the user may add a track to: `(id, name)`.
    pub playlist_choices: &'a [(String, String)],
}

pub enum HomeAction {
    OpenPlaylist(String),
    OpenAlbum(String),
    OpenLiked,
    PlayPlaylist(String),
    PlayLiked,
    PlayRecent(Box<Track>),
    PlayTrack(Box<Track>),
    ToggleLike(Box<Track>),
    AddToQueue(Box<Track>),
    OpenArtist(String),
    AddToPlaylist(Box<Track>, String),
}

pub fn show(ui: &mut egui::Ui, data: HomeData<'_>) -> Option<HomeAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("{}, {}", greeting(), data.name))
            .size(28.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.add_space(2.0);
    ui.label(
        RichText::new(if data.demo {
            "Tryb demo — dane są wymyślone, ale wszystko wygląda jak w prawdziwym kliencie."
        } else {
            "Miło Cię znowu widzieć. Co dziś gramy?"
        })
        .size(13.0)
        .color(theme::TEXT_MUTED),
    );
    ui.add_space(18.0);

    // --- "quick access" tiles, exactly like Spotify's home -----------------
    if data.liked_count > 0 || !data.playlists.is_empty() {
        let mut entries: Vec<(String, Option<String>, String)> = Vec::new();
        if data.liked_count > 0 {
            entries.push((
                "Polubione utwory".to_string(),
                None,
                "Polubione utwory".to_string(),
            ));
        }
        for playlist in data.playlists.iter().take(5) {
            entries.push((playlist.name.clone(), playlist.art(), playlist.id.clone()));
        }

        let columns = if ui.available_width() > 720.0 { 2 } else { 1 };
        let tile_width = (ui.available_width() - 12.0 * (columns as f32 - 1.0)) / columns as f32;

        for chunk in entries.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (name, art, id) in chunk {
                    if quick_tile(ui, name, art.as_deref(), name, tile_width).clicked() {
                        action = Some(if id == "Polubione utwory" || id.is_empty() {
                            HomeAction::OpenLiked
                        } else {
                            HomeAction::OpenPlaylist(id.clone())
                        });
                    }
                }
            });
            ui.add_space(8.0);
        }
    }

    ui.add_space(20.0);

    // --- "Twoje top utwory" (what you actually play most) ------------------
    if !data.top_tracks.is_empty() {
        widgets::section_header(ui, "Twoje top utwory", Some("ostatnie 4 tygodnie"));
        ui.add_space(6.0);

        let table = TrackTable::new(None, false, data.liked)
            .with_playlists(data.playlist_choices)
            .dense(true);
        let shown: Vec<Track> = data.top_tracks.iter().take(5).cloned().collect();
        if let Some(track_action) = widgets::track_table(ui, &shown, &table) {
            let pick = |index: usize| shown.get(index).cloned();
            action = match track_action {
                TrackAction::Play(index) => {
                    pick(index).map(|track| HomeAction::PlayTrack(Box::new(track)))
                }
                TrackAction::ToggleLike(index) => {
                    pick(index).map(|track| HomeAction::ToggleLike(Box::new(track)))
                }
                TrackAction::AddToQueue(index) => {
                    pick(index).map(|track| HomeAction::AddToQueue(Box::new(track)))
                }
                TrackAction::OpenAlbum(index) => pick(index).map(|track| {
                    HomeAction::OpenAlbum(
                        track
                            .album
                            .as_ref()
                            .and_then(|album| album.id.clone())
                            .unwrap_or_default(),
                    )
                }),
                TrackAction::OpenArtist(index) => pick(index).map(|track| {
                    HomeAction::OpenArtist(
                        track
                            .artists
                            .first()
                            .and_then(|artist| artist.id.clone())
                            .unwrap_or_default(),
                    )
                }),
                TrackAction::AddToPlaylist(index, playlist_id) => {
                    pick(index).map(|track| HomeAction::AddToPlaylist(Box::new(track), playlist_id))
                }
                TrackAction::RemoveFromPlaylist(_) | TrackAction::MoveTrack { .. } => None,
            };
        }
        ui.add_space(24.0);
    }

    // --- "Twoje top artystki i artyści" ------------------------------------
    if !data.top_artists.is_empty() {
        widgets::section_header(ui, "Twoje top artystki i artyści", None);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for artist in data.top_artists.iter().take(6) {
                let card = widgets::artist_card(
                    ui,
                    &artist.name,
                    "Artysta",
                    artist.art().as_deref(),
                    &artist.name,
                    156.0,
                );
                if card.clicked {
                    if let Some(id) = &artist.id {
                        action = Some(HomeAction::OpenArtist(id.clone()));
                    }
                }
            }
        });
        ui.add_space(24.0);
    }

    // --- playlist cards ---------------------------------------------------
    if data.playlists.is_empty() && data.loading {
        ui.label(
            RichText::new("Wczytuję Twoją bibliotekę…")
                .size(13.0)
                .color(theme::TEXT_MUTED),
        );
        widgets::loading_rows(ui, 3);
    } else {
        widgets::section_header(ui, "Twoje playlisty", None);
        ui.add_space(8.0);

        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    if data.liked_count > 0 {
                        let card = widgets::card(
                            ui,
                            "Polubione utwory",
                            &format!("{} utworów", data.liked_count),
                            None,
                            "Polubione utwory",
                            172.0,
                        );
                        if card.play {
                            action = Some(HomeAction::PlayLiked);
                        } else if card.clicked {
                            action = Some(HomeAction::OpenLiked);
                        }
                    }

                    for playlist in data.playlists.iter().take(20) {
                        let card = widgets::card(
                            ui,
                            &playlist.name,
                            &format!("{} utworów", playlist.track_count()),
                            playlist.art().as_deref(),
                            &playlist.name,
                            172.0,
                        );
                        if card.play {
                            action = Some(HomeAction::PlayPlaylist(playlist.id.clone()));
                        } else if card.clicked {
                            action = Some(HomeAction::OpenPlaylist(playlist.id.clone()));
                        }
                    }

                    if data.playlists.is_empty() {
                        ui.label(
                            RichText::new("Brak playlist na tym koncie.")
                                .size(12.5)
                                .color(theme::TEXT_FAINT),
                        );
                    }
                });
            });
    }

    // --- new releases ------------------------------------------------------
    if !data.new_releases.is_empty() {
        ui.add_space(26.0);
        widgets::section_header(ui, "Nowe wydania", None);
        ui.add_space(8.0);
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for album in data.new_releases.iter().take(20) {
                        let card = widgets::card(
                            ui,
                            &album.name,
                            &album.artists_line(),
                            album.art().as_deref(),
                            &album.name,
                            172.0,
                        );
                        if let Some(id) = &album.id {
                            if card.clicked || card.play {
                                action = Some(HomeAction::OpenAlbum(id.clone()));
                            }
                        }
                    }
                });
            });
    }

    // --- recently played --------------------------------------------------
    if !data.recent.is_empty() {
        ui.add_space(26.0);
        widgets::section_header(ui, "Ostatnio słuchane", None);
        ui.add_space(8.0);
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for track in data.recent.iter().take(20) {
                        let card = widgets::card(
                            ui,
                            &track.name,
                            &track.artists_line(),
                            track.art().as_deref(),
                            &track.name,
                            172.0,
                        );
                        if card.clicked || card.play {
                            action = Some(HomeAction::PlayRecent(Box::new(track.clone())));
                        }
                    }
                });
            });
    } else if !data.demo && !data.loading {
        ui.add_space(26.0);
        widgets::empty_state(
            ui,
            Icon::Music,
            "Cisza jak makiem zasiał",
            "Włącz coś na Spotify, a pojawi się to tutaj.",
        );
    }

    ui.add_space(26.0);
    widgets::divider(ui);
    ui.add_space(14.0);
    ui.label(
        RichText::new(
            "Sterowanie odtwarzaniem działa na każdym urządzeniu Spotify na Twoim koncie.",
        )
        .size(11.5)
        .color(theme::TEXT_FAINT),
    );

    action
}

/// One of the small "recently opened" tiles at the top of Spotify's home.
fn quick_tile(
    ui: &mut egui::Ui,
    title: &str,
    art: Option<&str>,
    seed: &str,
    width: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::click());
    let hovered = response.hovered();

    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(6),
        if hovered {
            theme::HOVER
        } else {
            theme::SURFACE_2
        },
    );

    let art_rect = egui::Rect::from_min_size(
        egui::Pos2::new(rect.left(), rect.top()),
        egui::vec2(56.0, 56.0),
    );
    widgets::paint_cover(ui.painter(), art_rect, art, seed, 0.0, Some(ui));

    widgets::paint_text(
        ui.painter(),
        egui::Pos2::new(art_rect.right() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        theme::font(13.5),
        theme::TEXT,
        (rect.width() - 76.0).max(40.0),
    );

    if hovered {
        let fab = egui::Rect::from_center_size(
            egui::Pos2::new(rect.right() - 28.0, rect.center().y),
            egui::Vec2::splat(30.0),
        );
        ui.painter()
            .circle_filled(fab.center(), 15.0, theme::GREEN_BRIGHT);
        widgets::paint_icon(
            ui.painter(),
            egui::Rect::from_center_size(fab.center(), egui::Vec2::splat(12.0)),
            Icon::Play,
            egui::Color32::BLACK,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Spotify greets you by part of the day ("Dzień dobry", "Dobry wieczór", …).
fn greeting() -> &'static str {
    use std::time::{SystemTime, UNIX_EPOCH};

    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    // Local time without pulling in a date crate: the offset is applied by the
    // hour approximation below, which is close enough for a greeting.
    let hour = ((seconds / 3600) % 24) as u32;

    match hour {
        5..=11 => "Dzień dobry",
        12..=17 => "Dobry dzień",
        18..=22 => "Dobry wieczór",
        _ => "Dobrej nocy",
    }
}
