//! An artist page: top tracks, discography and a short "about" block.

use std::collections::HashSet;

use eframe::egui::{self, RichText};

use crate::spotify::models::{Album, Artist, Track};
use crate::state::{DiscographySort, DiscographyTab};
use crate::ui::theme;
use crate::ui::widgets::{self, Hero, Icon, TrackAction, TrackTable};

pub struct ArtistData<'a> {
    pub artist: &'a Artist,
    pub followed: bool,
    pub top_tracks: &'a [Track],
    pub albums: &'a [Album],
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: &'a HashSet<String>,
    /// Playlists the user may add a track to: `(id, name)`.
    pub playlists: &'a [(String, String)],
    /// "Albumy / Single i EP-ki / Kompilacje" filter.
    pub tab: DiscographyTab,
    pub sort: DiscographySort,
}

pub enum ArtistAction {
    PlayTop,
    PlayTopAt(usize),
    ToggleLike(usize),
    AddToQueue(usize),
    OpenAlbum(String),
    ToggleFollow(String),
    AddToPlaylist(usize, String),
    SetTab(DiscographyTab),
    SetSort(DiscographySort),
}

pub fn show(ui: &mut egui::Ui, data: ArtistData<'_>) -> Option<ArtistAction> {
    let mut action = None;

    let followers = data
        .artist
        .followers
        .as_ref()
        .map(|followers| format!("{} obserwujących", format_count(followers.total)))
        .unwrap_or_else(|| "Artysta".to_string());
    let genres = data.artist.genres_line();
    let meta = if genres.is_empty() {
        followers
    } else {
        format!("{followers}  •  {genres}")
    };

    widgets::hero(
        ui,
        &Hero {
            kind: "Artysta",
            title: &data.artist.name,
            description: None,
            meta: meta.clone(),
            art: data.artist.art().as_deref(),
            seed: &data.artist.name,
            circular: true,
        },
    );

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if widgets::play_fab(ui, data.playing && data.current.is_some(), 56.0).clicked() {
            action = Some(ArtistAction::PlayTop);
        }
        ui.add_space(6.0);
        let follow = widgets::icon_button(
            ui,
            if data.followed {
                Icon::Check
            } else {
                Icon::Plus
            },
            34.0,
            if data.followed {
                theme::GREEN
            } else {
                theme::TEXT_MUTED
            },
            if data.followed {
                "Przestań obserwować"
            } else {
                "Obserwuj"
            },
        );
        let more = widgets::icon_button(ui, Icon::More, 34.0, theme::TEXT_MUTED, "Więcej");

        let uri = data.artist.play_uri();
        if follow.clicked() {
            if let Some(id) = data.artist.id.clone() {
                action = Some(ArtistAction::ToggleFollow(id));
            }
        }

        let followed = data.followed;
        let artist_id = data.artist.id.clone();
        let _ = egui::Popup::menu(&more).show(|ui| {
            if ui
                .button(if followed {
                    "Przestań obserwować"
                } else {
                    "Obserwuj artystę"
                })
                .clicked()
            {
                if let Some(id) = artist_id.clone() {
                    action = Some(ArtistAction::ToggleFollow(id));
                }
                ui.close();
            }
            ui.separator();
            if ui.button("Odtwarzaj popularne").clicked() {
                action = Some(ArtistAction::PlayTop);
                ui.close();
            }
            ui.separator();
            if ui.button("Kopiuj link do artysty").clicked() {
                ui.ctx().copy_text(uri);
                ui.close();
            }
        });
    });

    // ------------------------------------------------------- popular tracks
    if !data.top_tracks.is_empty() {
        ui.add_space(16.0);
        widgets::section_header(ui, "Popularne", None);
        ui.add_space(6.0);

        let top: Vec<Track> = data.top_tracks.iter().take(5).cloned().collect();
        let table = TrackTable {
            current: data.current,
            playing: data.playing,
            liked: data.liked,
            show_album: true,
            show_added: false,
            added: None,
            dense: true,
            playlists: data.playlists,
            own_playlist: false,
            reorderable: false,
        };

        if let Some(track_action) = widgets::track_table(ui, &top, &table) {
            action = Some(match track_action {
                TrackAction::Play(index) => ArtistAction::PlayTopAt(index),
                TrackAction::ToggleLike(index) => ArtistAction::ToggleLike(index),
                TrackAction::AddToQueue(index) => ArtistAction::AddToQueue(index),
                TrackAction::OpenAlbum(index) => ArtistAction::OpenAlbum(
                    top.get(index)
                        .and_then(|track| track.album.as_ref())
                        .and_then(|album| album.id.clone())
                        .unwrap_or_default(),
                ),
                TrackAction::OpenArtist(index) => {
                    let _ = index;
                    ArtistAction::PlayTop
                }
                TrackAction::AddToPlaylist(index, playlist_id) => {
                    ArtistAction::AddToPlaylist(index, playlist_id)
                }
                TrackAction::RemoveFromPlaylist(_) | TrackAction::MoveTrack { .. } => {
                    return action;
                }
            });
        }
    }

    // -------------------------------------------------------- discography
    if !data.albums.is_empty() {
        ui.add_space(24.0);
        widgets::section_header(ui, "Dyskografia", None);
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            for tab in DiscographyTab::ALL {
                if widgets::pill(ui, tab.label(), data.tab == tab).clicked() {
                    action = Some(ArtistAction::SetTab(tab));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = format!("↕ {}", data.sort.label());
                let sort = widgets::pill(ui, &label, data.sort != DiscographySort::Newest);
                let _ = egui::Popup::menu(&sort).show(|ui| {
                    for option in DiscographySort::ALL {
                        if ui
                            .button(if option == data.sort {
                                format!("• {}", option.label())
                            } else {
                                option.label().to_string()
                            })
                            .clicked()
                        {
                            action = Some(ArtistAction::SetSort(option));
                            ui.close();
                        }
                    }
                });
            });
        });
        ui.add_space(10.0);

        let mut releases: Vec<&Album> = data
            .albums
            .iter()
            .filter(|album| data.tab.matches(album.album_type.as_deref()))
            .collect();
        match data.sort {
            DiscographySort::Newest => releases.sort_by(|a, b| b.release_date.cmp(&a.release_date)),
            DiscographySort::Oldest => releases.sort_by(|a, b| a.release_date.cmp(&b.release_date)),
            DiscographySort::Alphabetical => {
                releases.sort_by_key(|album| album.name.to_lowercase())
            }
        }

        if releases.is_empty() {
            ui.label(
                RichText::new("Ten artysta nie ma tu nic w tej kategorii.")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        }

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for album in releases.into_iter().take(18) {
                let card = widgets::card(
                    ui,
                    &album.name,
                    &format!(
                        "{} • {}",
                        album.kind_label(),
                        album.year().unwrap_or_default()
                    ),
                    album.art().as_deref(),
                    &album.name,
                    168.0,
                );
                if card.clicked || card.play {
                    if let Some(id) = &album.id {
                        action = Some(ArtistAction::OpenAlbum(id.clone()));
                    }
                }
            }
        });
    }

    // --------------------------------------------------------------- about
    ui.add_space(24.0);
    widgets::section_header(ui, "O artyście", None);
    ui.add_space(8.0);

    let width = ui.available_width().min(520.0);
    egui::Frame::new()
        .fill(theme::SURFACE)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                widgets::avatar(ui, data.artist.art().as_deref(), 56.0, &data.artist.name);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&data.artist.name)
                            .size(15.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.label(RichText::new(&meta).size(11.5).color(theme::TEXT_MUTED));
                });
            });
        });

    ui.add_space(24.0);
    action
}

fn format_count(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1} mln", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1} tys.", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}
