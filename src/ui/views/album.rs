//! An album page.

use std::collections::HashSet;

use eframe::egui::{self, RichText};

use crate::spotify::models::{format_total, Album};
use crate::ui::theme;
use crate::ui::widgets::{self, Hero, Icon, TrackAction, TrackTable};

pub struct AlbumData<'a> {
    pub album: &'a Album,
    pub saved: bool,
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: &'a HashSet<String>,
    /// Playlists the user may add a track to: `(id, name)`.
    pub playlists: &'a [(String, String)],
    /// Other albums by the same artist ("Więcej od …").
    pub more_albums: &'a [Album],
}

pub enum AlbumAction {
    PlayAll,
    PlayAt(usize),
    ToggleLike(usize),
    AddToQueue(usize),
    OpenArtist(String),
    ToggleSaved(String),
    AddToPlaylist(usize, String),
    OpenAlbum(String),
}

pub fn show(ui: &mut egui::Ui, data: AlbumData<'_>) -> Option<AlbumAction> {
    let mut action = None;
    let tracks = data.album.track_list();
    let total_ms: u64 = tracks.iter().map(|track| track.duration_ms).sum();

    let year = data
        .album
        .year()
        .map(|year| format!(" • {year}"))
        .unwrap_or_default();
    let artists_line = data.album.artists_line();
    let title_meta = format!(
        "{}  •  {} utworów, {}{year}",
        artists_line,
        data.album.total_tracks.unwrap_or(tracks.len() as u32),
        format_total(total_ms)
    );

    widgets::hero(
        ui,
        &Hero {
            kind: data.album.kind_label(),
            title: &data.album.name,
            description: Some(artists_line.as_str()),
            meta: title_meta,
            art: data.album.art().as_deref(),
            seed: &data.album.name,
            circular: false,
        },
    );

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if widgets::play_fab(ui, data.playing && data.current.is_some(), 56.0).clicked() {
            action = Some(AlbumAction::PlayAll);
        }
        ui.add_space(6.0);
        let library = widgets::icon_button(
            ui,
            if data.saved { Icon::Check } else { Icon::Plus },
            34.0,
            if data.saved {
                theme::GREEN
            } else {
                theme::TEXT_MUTED
            },
            if data.saved {
                "Usuń z biblioteki"
            } else {
                "Dodaj do biblioteki"
            },
        );
        let more = widgets::icon_button(ui, Icon::More, 34.0, theme::TEXT_MUTED, "Więcej");

        let uri = data.album.play_uri();
        if library.clicked() {
            if let Some(id) = data.album.id.clone() {
                action = Some(AlbumAction::ToggleSaved(id));
            }
        }

        let artist_id = data
            .album
            .artists
            .first()
            .and_then(|artist| artist.id.clone());

        let saved = data.saved;
        let album_id = data.album.id.clone();
        let _ = egui::Popup::menu(&more).show(|ui| {
            if ui
                .button(if saved {
                    "Usuń album z biblioteki"
                } else {
                    "Zapisz album w bibliotece"
                })
                .clicked()
            {
                if let Some(id) = album_id.clone() {
                    action = Some(AlbumAction::ToggleSaved(id));
                }
                ui.close();
            }
            ui.separator();
            if ui.button("Odtwarzaj").clicked() {
                action = Some(AlbumAction::PlayAll);
                ui.close();
            }
            ui.separator();
            if ui.button("Kopiuj link do albumu").clicked() {
                ui.ctx().copy_text(uri);
                ui.close();
            }
            if ui.button("Przejdź do artysty").clicked() {
                if let Some(id) = artist_id {
                    action = Some(AlbumAction::OpenArtist(id));
                }
                ui.close();
            }
        });
    });

    ui.add_space(10.0);

    if let Some(label) = &data.album.label {
        if !label.trim().is_empty() {
            ui.label(
                RichText::new(format!("℗ {label}"))
                    .size(11.0)
                    .color(theme::TEXT_FAINT),
            );
            ui.add_space(4.0);
        }
    }

    let table = TrackTable {
        current: data.current,
        playing: data.playing,
        liked: data.liked,
        show_album: false,
        show_added: false,
        added: None,
        dense: false,
        playlists: data.playlists,
        own_playlist: false,
        reorderable: false,
    };

    widgets::track_table_header(ui, &table);
    ui.add_space(2.0);

    if let Some(track_action) = widgets::track_table(ui, &tracks, &table) {
        action = Some(match track_action {
            TrackAction::Play(index) => AlbumAction::PlayAt(index),
            TrackAction::ToggleLike(index) => AlbumAction::ToggleLike(index),
            TrackAction::AddToQueue(index) => AlbumAction::AddToQueue(index),
            TrackAction::OpenAlbum(index) => {
                let _ = index;
                AlbumAction::PlayAll
            }
            TrackAction::OpenArtist(index) => AlbumAction::OpenArtist(
                tracks
                    .get(index)
                    .and_then(|track| track.artists.first())
                    .and_then(|artist| artist.id.clone())
                    .unwrap_or_default(),
            ),
            TrackAction::AddToPlaylist(index, playlist_id) => {
                AlbumAction::AddToPlaylist(index, playlist_id)
            }
            // Albums are not editable: those menus are never shown here.
            TrackAction::RemoveFromPlaylist(_) | TrackAction::MoveTrack { .. } => {
                return action;
            }
        });
    }

    if !data.more_albums.is_empty() {
        ui.add_space(24.0);
        widgets::section_header(
            ui,
            &format!("Więcej od {}", data.album.artists_line()),
            None,
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for other in data.more_albums.iter().take(8) {
                let card = widgets::card(
                    ui,
                    &other.name,
                    &format!(
                        "{} • {}",
                        other.kind_label(),
                        other.year().unwrap_or_default()
                    ),
                    other.art().as_deref(),
                    &other.name,
                    156.0,
                );
                if let Some(id) = &other.id {
                    if card.clicked || card.play {
                        action = Some(AlbumAction::OpenAlbum(id.clone()));
                    }
                }
            }
        });
    }

    ui.add_space(24.0);
    if let Some(copyright) = data.album.copyrights.first() {
        ui.label(
            RichText::new(&copyright.text)
                .size(10.5)
                .color(theme::TEXT_FAINT),
        );
    }

    action
}
