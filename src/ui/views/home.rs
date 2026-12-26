//! The Home view: your playlists and what you listened to lately.

use eframe::egui::{self, RichText};

use crate::spotify::models::{Playlist, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct HomeData<'a> {
    pub name: String,
    pub playlists: &'a [Playlist],
    pub recent: &'a [Track],
    pub liked_count: usize,
    pub loading: bool,
    pub demo: bool,
}

pub enum HomeAction {
    OpenPlaylist(String),
    OpenLiked,
    PlayPlaylist(String),
    PlayLiked,
    PlayRecent(Box<Track>),
}

pub fn show(ui: &mut egui::Ui, data: HomeData<'_>) -> Option<HomeAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("Cześć, {}", data.name))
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
    ui.add_space(20.0);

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
