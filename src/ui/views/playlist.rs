//! A playlist page — and "Polubione utwory", which is just a playlist we build.

use std::collections::HashSet;

use eframe::egui::{self, RichText};

use crate::spotify::models::{format_total, Playlist};
use crate::state::PlaylistSort;
use crate::ui::theme;
use crate::ui::widgets::{self, Hero, Icon, TrackAction, TrackTable};

pub struct PlaylistData<'a> {
    pub playlist: &'a Playlist,
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: &'a HashSet<String>,
    pub liked_view: bool,
    /// Playlists the user may add a track to: `(id, name)`.
    pub playlists: &'a [(String, String)],
    /// True when this playlist belongs to the user (edit + reorder allowed).
    pub editable: bool,
    /// "Szukaj w playliście" box.
    pub filter: &'a mut String,
    /// "Sortuj według" for the rows.
    pub sort: PlaylistSort,
}

pub enum PlaylistAction {
    PlayAt(usize),
    PlayAll,
    PlayRandom,
    ToggleLike(usize),
    AddToQueue(usize),
    OpenAlbum(String),
    OpenArtist(String),
    /// Add `row` to another playlist (`0` = the id).
    AddToPlaylist(usize, String),
    /// Remove `row` from the playlist we are looking at.
    RemoveTrack(usize),
    /// Drag & drop: move `from` to the `insert_at` slot.
    MoveTrack {
        from: usize,
        insert_at: usize,
    },
    /// Open the "Zmień nazwę" dialog.
    Rename,
    /// Change the row order ("Sortuj według").
    SetSort(PlaylistSort),
}

pub fn show(ui: &mut egui::Ui, data: PlaylistData<'_>) -> Option<PlaylistAction> {
    let mut action = None;
    let rows = data.playlist.track_rows();
    let all: Vec<_> = rows.iter().map(|(track, _)| track.clone()).collect();
    let added_all: Vec<String> = rows
        .iter()
        .filter_map(|(_, added)| added.clone())
        .collect::<Vec<_>>();
    let has_added = added_all.len() == all.len() && !added_all.is_empty();
    let total_ms: u64 = all.iter().map(|track| track.duration_ms).sum();

    // "Szukaj w playliście": rows are filtered but actions keep the original
    // positions, so playing, removing and liking still hit the right track.
    let needle = data.filter.trim().to_lowercase();
    let mut visible: Vec<usize> = if needle.is_empty() {
        (0..all.len()).collect()
    } else {
        all.iter()
            .enumerate()
            .filter(|(_, track)| {
                track.name.to_lowercase().contains(&needle)
                    || track.artists_line().to_lowercase().contains(&needle)
                    || track.album_name().to_lowercase().contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    };
    match data.sort {
        PlaylistSort::Custom => {}
        PlaylistSort::Title => visible.sort_by_cached_key(|index| all[*index].name.to_lowercase()),
        PlaylistSort::Artist => {
            visible.sort_by_cached_key(|index| all[*index].artists_line().to_lowercase())
        }
        PlaylistSort::Album => {
            visible.sort_by_cached_key(|index| all[*index].album_name().to_lowercase())
        }
        PlaylistSort::Added => {
            visible.sort_by(|a, b| added_all[*b].cmp(&added_all[*a]))
        }
    }
    let filtered = needle.is_empty() && data.sort == PlaylistSort::Custom;
    let tracks: Vec<_> = visible.iter().map(|index| all[*index].clone()).collect();
    let added: Vec<String> = visible
        .iter()
        .map(|index| added_all.get(*index).cloned().unwrap_or_default())
        .collect();
    let has_added = has_added && filtered;

    widgets::hero(
        ui,
        &Hero {
            kind: if data.liked_view {
                "Polubione utwory"
            } else {
                "Playlista"
            },
            title: &data.playlist.name,
            description: data.playlist.description.as_deref(),
            meta: format!(
                "{}  •  {} utworów, {}{}",
                data.playlist.owner.name(),
                data.playlist.track_count(),
                format_total(total_ms),
                match data.playlist.public {
                    Some(false) => "  •  🔒 prywatna",
                    _ => "",
                }
            ),
            art: data.playlist.art().as_deref(),
            seed: &data.playlist.name,
            circular: false,
        },
    );

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if widgets::play_fab(ui, data.playing && data.current.is_some(), 56.0).clicked() {
            action = Some(PlaylistAction::PlayAll);
        }
        ui.add_space(6.0);

        if widgets::icon_button(ui, Icon::Shuffle, 40.0, theme::TEXT_MUTED, "Losowo").clicked() {
            action = Some(PlaylistAction::PlayRandom);
        }
        let library = widgets::icon_button(
            ui,
            Icon::Plus,
            34.0,
            theme::TEXT_MUTED,
            "Dodaj do biblioteki",
        );
        let external = widgets::icon_button(
            ui,
            Icon::External,
            34.0,
            theme::TEXT_MUTED,
            "Otwórz w Spotify",
        );
        let more = widgets::icon_button(ui, Icon::More, 34.0, theme::TEXT_MUTED, "Więcej");

        let uri = data.playlist.uri();
        if library.clicked() || external.clicked() {
            ui.ctx().copy_text(uri.clone());
        }

        let _ = egui::Popup::menu(&more).show(|ui| {
            if ui.button("Odtwarzaj").clicked() {
                action = Some(PlaylistAction::PlayAll);
                ui.close();
            }
            if ui.button("Losowo").clicked() {
                action = Some(PlaylistAction::PlayRandom);
                ui.close();
            }
            if data.editable {
                if ui.button("Zmień nazwę i opis").clicked() {
                    action = Some(PlaylistAction::Rename);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Kopiuj link do playlisty").clicked() {
                ui.ctx().copy_text(uri);
                ui.close();
            }
        });
    });

    ui.add_space(10.0);

    if all.len() > 8 || !data.filter.is_empty() {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(data.filter)
                    .hint_text("Szukaj w playliście")
                    .desired_width(260.0),
            );
            ui.add_space(4.0);
            let label = format!("↕ {}", data.sort.label());
            let sort = widgets::pill(ui, &label, data.sort != PlaylistSort::Custom);
            let _ = egui::Popup::menu(&sort).show(|ui| {
                for option in PlaylistSort::ALL {
                    if ui
                        .button(if option == data.sort {
                            format!("• {}", option.label())
                        } else {
                            option.label().to_string()
                        })
                        .clicked()
                    {
                        action = Some(PlaylistAction::SetSort(option));
                        ui.close();
                    }
                }
            });
        });
        ui.add_space(8.0);
    }

    if tracks.is_empty() && !all.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Search,
            "Brak wyników w tej playliście",
            "Zmień frazę albo wyczyść pole szukania.",
        );
        return action;
    }

    if tracks.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Music,
            "Tu jeszcze nic nie ma",
            "Dodaj utwory w Spotify, a pojawią się tutaj.",
        );
        return action;
    }

    let table = TrackTable {
        current: data.current,
        playing: data.playing,
        liked: data.liked,
        show_album: true,
        show_added: has_added,
        added: if has_added {
            Some(added.as_slice())
        } else {
            None
        },
        dense: false,
        playlists: data.playlists,
        own_playlist: data.editable,
        reorderable: data.editable && filtered && data.sort == PlaylistSort::Custom,
    };

    widgets::track_table_header(ui, &table);
    ui.add_space(2.0);

    if let Some(track_action) = widgets::track_table(ui, &tracks, &table) {
        let position = |index: usize| visible.get(index).copied().unwrap_or(index);
        action = Some(match track_action {
            TrackAction::Play(index) => PlaylistAction::PlayAt(position(index)),
            TrackAction::ToggleLike(index) => PlaylistAction::ToggleLike(position(index)),
            TrackAction::AddToQueue(index) => PlaylistAction::AddToQueue(position(index)),
            TrackAction::OpenAlbum(index) => PlaylistAction::OpenAlbum(
                tracks
                    .get(index)
                    .and_then(|track| track.album.as_ref())
                    .and_then(|album| album.id.clone())
                    .unwrap_or_default(),
            ),
            TrackAction::OpenArtist(index) => PlaylistAction::OpenArtist(
                tracks
                    .get(index)
                    .and_then(|track| track.artists.first())
                    .and_then(|artist| artist.id.clone())
                    .unwrap_or_default(),
            ),
            TrackAction::AddToPlaylist(index, playlist_id) => {
                PlaylistAction::AddToPlaylist(position(index), playlist_id)
            }
            TrackAction::RemoveFromPlaylist(index) => PlaylistAction::RemoveTrack(position(index)),
            TrackAction::MoveTrack { from, insert_at } => {
                PlaylistAction::MoveTrack { from, insert_at }
            }
        });
    }

    ui.add_space(24.0);
    ui.label(
        RichText::new(if data.liked_view {
            "Polubione utwory są zsynchronizowane z Twoim kontem Spotify."
        } else if data.editable {
            "Twoja playlista — przeciągnij wiersz, żeby zmienić kolejność, albo usuń go z menu ⋯."
        } else {
            "Playlista jest zsynchronizowana z Twoim kontem Spotify."
        })
        .size(11.0)
        .color(theme::TEXT_FAINT),
    );

    action
}

/// Build a playlist-shaped struct for the "Liked songs" view.
pub fn liked_playlist(
    tracks: Vec<crate::spotify::models::Track>,
) -> crate::spotify::models::Playlist {
    use crate::spotify::models::{Owner, Playlist, PlaylistTrack, PlaylistTracks};
    let items = tracks
        .into_iter()
        .map(|track| PlaylistTrack {
            track: Some(track),
            added_at: None,
        })
        .collect::<Vec<_>>();

    Playlist {
        id: "liked".to_string(),
        name: "Polubione utwory".to_string(),
        description: Some("Wszystko, co dałeś serduszko na Spotify.".to_string()),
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
        public: None,
    }
}
