//! "Twoja biblioteka" — playlists, albums and artists, with Spotify's filter pills.

use eframe::egui::{self, RichText};

use crate::spotify::models::{format_total, Album, Artist, Episode, Playlist, Show, Track};
use crate::state::{LibraryFilter, LibrarySort};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct LibraryData<'a> {
    pub filter: LibraryFilter,
    pub sort: LibrarySort,
    pub playlists: &'a [Playlist],
    pub albums: &'a [Album],
    pub artists: &'a [Artist],
    pub shows: &'a [Show],
    pub liked_count: usize,
    pub loading: bool,
    /// Episodes saved to the library ("Zapisane odcinki").
    pub saved_episodes: &'a [Episode],
    /// "Utwory lokalne" from the folders picked in the settings.
    pub local: &'a [Track],
    pub local_scanning: bool,
}

pub enum LibraryAction {
    SetFilter(LibraryFilter),
    SetSort(LibrarySort),
    OpenShow(String),
    OpenPlaylist(String),
    PlayPlaylist(String),
    OpenAlbum(String),
    OpenArtist(String),
    OpenLiked,
    PlayLiked,
    /// Play the n-th local file.
    PlayLocal(usize),
    /// Scan the local folders again.
    RescanLocal,
    /// Play the n-th saved episode.
    PlayEpisode(usize),
}

pub fn show(ui: &mut egui::Ui, data: LibraryData<'_>) -> Option<LibraryAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Twoja biblioteka")
                .size(26.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count = match data.filter {
                LibraryFilter::Playlists => data.playlists.len(),
                LibraryFilter::Albums => data.albums.len(),
                LibraryFilter::Artists => data.artists.len(),
                LibraryFilter::Podcasts => data.shows.len(),
                LibraryFilter::Local => data.local.len(),
            };
            ui.label(
                RichText::new(format!("{count}"))
                    .size(12.0)
                    .color(theme::TEXT_FAINT),
            );
        });
    });

    ui.add_space(12.0);

    ui.horizontal(|ui| {
        for (filter, label) in [
            (LibraryFilter::Playlists, "Playlisty"),
            (LibraryFilter::Albums, "Albumy"),
            (LibraryFilter::Artists, "Artyści"),
            (LibraryFilter::Podcasts, "Podcasty"),
            (LibraryFilter::Local, "Lokalne"),
        ] {
            if widgets::pill(ui, label, data.filter == filter).clicked() {
                action = Some(LibraryAction::SetFilter(filter));
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let sort = widgets::pill(ui, &format!("↕ {}", data.sort.label()), false);
            let _ = egui::Popup::menu(&sort).show(|ui| {
                for option in LibrarySort::ALL {
                    if ui
                        .button(if option == data.sort {
                            format!("• {}", option.label())
                        } else {
                            option.label().to_string()
                        })
                        .clicked()
                    {
                        action = Some(LibraryAction::SetSort(option));
                        ui.close();
                    }
                }
            });
        });
    });

    ui.add_space(16.0);

    if data.loading {
        widgets::loading_rows(ui, 4);
        return action;
    }

    if data.filter == LibraryFilter::Podcasts && !data.saved_episodes.is_empty() {
        widgets::section_header(
            ui,
            "Zapisane odcinki",
            Some(&format!("{}", data.saved_episodes.len())),
        );
        ui.add_space(6.0);
        let height = (ui.available_height() * 0.42).clamp(120.0, 360.0);
        egui::ScrollArea::vertical()
            .id_salt("saved-episodes")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, episode) in data.saved_episodes.iter().enumerate() {
                    let response = widgets::episode_row(ui, episode, None, false);
                    if response.clicked() {
                        action = Some(LibraryAction::PlayEpisode(index));
                    }
                }
            });
        ui.add_space(18.0);
        widgets::section_header(ui, "Obserwowane podcasty", None);
        ui.add_space(8.0);
    }

    if data.filter == LibraryFilter::Local {
        return local_list(ui, action, data);
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);

        match data.filter {
            LibraryFilter::Playlists => {
                if data.liked_count > 0 {
                    if let Some(next) = liked_tile(ui, data.liked_count) {
                        action = Some(next);
                    }
                }
                for playlist in data.playlists {
                    let card = widgets::card(
                        ui,
                        &playlist.name,
                        &format!("Playlista • {}", playlist.owner.name()),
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
            }
            LibraryFilter::Albums => {
                for album in data.albums {
                    let card = widgets::card(
                        ui,
                        &album.name,
                        &album.artists_line(),
                        album.art().as_deref(),
                        &album.name,
                        168.0,
                    );
                    if let Some(id) = &album.id {
                        if card.clicked || card.play {
                            action = Some(LibraryAction::OpenAlbum(id.clone()));
                        }
                    }
                }
            }
            LibraryFilter::Podcasts => {
                for show in data.shows {
                    let card = widgets::card(
                        ui,
                        &show.name,
                        show.publisher.as_deref().unwrap_or("Podcast"),
                        show.art().as_deref(),
                        &show.name,
                        168.0,
                    );
                    if let Some(id) = &show.id {
                        if card.clicked || card.play {
                            action = Some(LibraryAction::OpenShow(id.clone()));
                        }
                    }
                }
            }
            LibraryFilter::Artists => {
                for artist in data.artists {
                    let card = widgets::card(
                        ui,
                        &artist.name,
                        "Artysta",
                        artist.art().as_deref(),
                        &artist.name,
                        168.0,
                    );
                    if let Some(id) = &artist.id {
                        if card.clicked || card.play {
                            action = Some(LibraryAction::OpenArtist(id.clone()));
                        }
                    }
                }
            }
            LibraryFilter::Local => {}
        }
    });

    ui.add_space(24.0);
    action
}

/// "Utwory lokalne": a plain list, because files have no grid-worthy artwork.
fn local_list(
    ui: &mut egui::Ui,
    mut action: Option<LibraryAction>,
    data: LibraryData<'_>,
) -> Option<LibraryAction> {
    if data.local_scanning {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                RichText::new("Skanuję foldery…")
                    .size(12.5)
                    .color(theme::TEXT_MUTED),
            );
        });
        return action;
    }

    if data.local.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Music,
            "Nie ma tu jeszcze żadnych plików",
            "Dodaj folder z muzyką w Ustawieniach → „Foldery lokalne”, a Rustify zeskanuje go tak jak Spotify.",
        );
        return action;
    }

    ui.horizontal(|ui| {
        let total_ms: u64 = data.local.iter().map(|track| track.duration_ms).sum();
        ui.label(
            RichText::new(format!(
                "{} utworów • {}",
                data.local.len(),
                format_total(total_ms)
            ))
            .size(12.0)
            .color(theme::TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Zeskanuj ponownie")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .fill(theme::SURFACE)
                    .corner_radius(egui::CornerRadius::same(99)),
                )
                .clicked()
            {
                action = Some(LibraryAction::RescanLocal);
            }
        });
    });
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .id_salt("local-tracks")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, track) in data.local.iter().enumerate() {
                let response = widgets::queue_row(ui, track, false);
                if response.clicked() {
                    action = Some(LibraryAction::PlayLocal(index));
                }
            }
        });

    action
}

fn liked_tile(ui: &mut egui::Ui, count: usize) -> Option<LibraryAction> {
    let mut action = None;
    let (tile_rect, response) =
        ui.allocate_exact_size(egui::vec2(168.0, 212.0), egui::Sense::click());
    let hovered = response.hovered();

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
        &format!("{count} utworów"),
        theme::font(11.5),
        theme::TEXT_MUTED,
        144.0,
    );

    if response.clicked() {
        action = Some(LibraryAction::OpenLiked);
    }
    action
}
