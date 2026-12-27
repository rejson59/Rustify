//! The right hand "Now playing" panel, like Spotify's.

use eframe::egui::{self, RichText};

use crate::spotify::models::{Artist, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct NowPlayingData<'a> {
    pub track: Option<&'a Track>,
    pub liked: bool,
    pub artist: Option<&'a Artist>,
    pub queue: &'a [Track],
    pub playing: bool,
}

pub enum NowPlayingAction {
    Close,
    /// Open the full-screen "now playing" view.
    Expand,
    ToggleLike,
    OpenAlbum(String),
    OpenArtist(String),
}

pub fn show(ui: &mut egui::Ui, data: NowPlayingData<'_>) -> Option<NowPlayingAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Teraz odtwarzane")
                .size(15.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Close, 26.0, theme::TEXT_MUTED, "Zamknij").clicked() {
                action = Some(NowPlayingAction::Close);
            }
        });
    });

    ui.add_space(8.0);

    let Some(track) = data.track else {
        widgets::empty_state(
            ui,
            Icon::Music,
            "Nic nie jest odtwarzane",
            "Włącz coś, a zobaczysz tutaj okładkę i kolejkę.",
        );
        return action;
    };

    // ---- big cover -------------------------------------------------------
    let width = ui.available_width();
    let available = (ui.available_height() - 300.0).max(110.0);
    let art_size = width.min(available).max(110.0);
    let (art_rect, art_response) =
        ui.allocate_exact_size(egui::vec2(width, art_size), egui::Sense::click());
    if art_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Pełny widok")
        .clicked()
    {
        action = Some(NowPlayingAction::Expand);
    }
    widgets::paint_cover(
        ui.painter(),
        art_rect,
        track.art().as_deref(),
        &track.name,
        8.0,
        Some(ui),
    );

    ui.add_space(12.0);

    // ---- title / artist / like ------------------------------------------
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&track.name)
                    .size(19.0)
                    .strong()
                    .color(theme::TEXT),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(track.artists_line())
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .frame(false),
                )
                .clicked()
            {
                if let Some(id) = track.artists.first().and_then(|artist| artist.id.clone()) {
                    action = Some(NowPlayingAction::OpenArtist(id));
                }
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(
                ui,
                if data.liked {
                    Icon::HeartFilled
                } else {
                    Icon::Heart
                },
                26.0,
                if data.liked {
                    theme::GREEN
                } else {
                    theme::TEXT_MUTED
                },
                if data.liked {
                    "Usuń z polubionych"
                } else {
                    "Polub"
                },
            )
            .clicked()
            {
                action = Some(NowPlayingAction::ToggleLike);
            }
        });
    });

    // ---- about the artist ------------------------------------------------
    if let Some(artist) = data.artist {
        ui.add_space(14.0);
        ui.label(
            RichText::new("O artyście")
                .size(13.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.add_space(6.0);

        let card = egui::Frame::new()
            .fill(theme::SURFACE)
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 10));
        let response = card
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::avatar(ui, artist.art().as_deref(), 60.0, &artist.name);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&artist.name)
                                .size(14.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        let followers = artist
                            .followers
                            .as_ref()
                            .map(|followers| format!("{} obserwujących", followers.total))
                            .unwrap_or_else(|| artist.genres_line());
                        ui.label(RichText::new(followers).size(11.0).color(theme::TEXT_MUTED));
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Zobacz artystę")
                                        .size(11.0)
                                        .color(theme::TEXT),
                                )
                                .fill(theme::SURFACE_2)
                                .corner_radius(egui::CornerRadius::same(99)),
                            )
                            .clicked()
                        {
                            if let Some(id) = artist.id.clone() {
                                action = Some(NowPlayingAction::OpenArtist(id));
                            }
                        }
                    });
                });
            })
            .response;

        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    // ---- next in queue ---------------------------------------------------
    if !data.queue.is_empty() {
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Następne w kolejce")
                    .size(13.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} utworów", data.queue.len()))
                        .size(11.0)
                        .color(theme::TEXT_FAINT),
                );
            });
        });
        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .id_salt("now-playing-queue")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, item) in data.queue.iter().take(20).enumerate() {
                    let _ = widgets::queue_row(ui, item, index == 0 && data.playing);
                }
            });
    }

    action
}
