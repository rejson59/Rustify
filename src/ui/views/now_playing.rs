//! The right hand "Now playing" panel, like Spotify's.

use eframe::egui::{self, RichText};

use crate::lyrics::Lyrics;
use crate::spotify::models::{Artist, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct NowPlayingData<'a> {
    pub track: Option<&'a Track>,
    pub liked: bool,
    pub artist: Option<&'a Artist>,
    pub queue: &'a [Track],
    pub playing: bool,
    /// LRCLIB lyrics for the current track, when loaded.
    pub lyrics: Option<&'a Lyrics>,
    pub lyrics_loading: bool,
    pub lyrics_error: Option<&'a str>,
    /// True while the lyrics panel replaces the cover art.
    pub lyrics_visible: bool,
    /// Playback position in seconds (drives the highlighted line).
    pub position: f64,
}

pub enum NowPlayingAction {
    Close,
    /// Open the full-screen "now playing" view.
    Expand,
    ToggleLike,
    OpenAlbum(String),
    OpenArtist(String),
    /// Show/hide the lyrics panel.
    ToggleLyrics,
    /// Jump to a lyrics timestamp (seconds).
    Seek(f64),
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
            let lyrics_colour = if data.lyrics_visible {
                theme::GREEN
            } else {
                theme::TEXT_MUTED
            };
            if widgets::icon_button(
                ui,
                Icon::Lyrics,
                26.0,
                lyrics_colour,
                if data.lyrics_visible {
                    "Ukryj tekst utworu"
                } else {
                    "Tekst utworu"
                },
            )
            .clicked()
            {
                action = Some(NowPlayingAction::ToggleLyrics);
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
    if !data.lyrics_visible {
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
    }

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

    // ---- lyrics ----------------------------------------------------------
    if data.lyrics_visible {
        ui.add_space(12.0);
        lyrics_panel(ui, &data, &mut action);
        return action;
    }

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

/// What the shared lyrics block needs to draw itself.
pub struct LyricsView<'a> {
    pub lyrics: Option<&'a Lyrics>,
    pub loading: bool,
    pub error: Option<&'a str>,
    pub position: f64,
    pub max_height: f32,
    /// Extra salt, so both places keep their own scroll position.
    pub id: &'a str,
}

/// The scrolling lyrics block: synced lines highlight and seek on click.
/// Returns the timestamp (seconds) the user clicked, if any.
pub fn lyrics_block(ui: &mut egui::Ui, view: LyricsView<'_>) -> Option<f64> {
    let mut seek = None;

    if view.loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                RichText::new("Szukam tekstu…")
                    .size(12.5)
                    .color(theme::TEXT_MUTED),
            );
        });
        return seek;
    }

    if let Some(error) = view.error {
        ui.label(RichText::new(error).size(12.5).color(theme::TEXT_MUTED));
        return seek;
    }

    let Some(lyrics) = view.lyrics else {
        return seek;
    };

    if lyrics.instrumental {
        ui.label(
            RichText::new("Utwór instrumentalny — brak tekstu.")
                .size(12.5)
                .color(theme::TEXT_MUTED),
        );
        return seek;
    }

    if lyrics.is_empty() {
        ui.label(
            RichText::new("Nie znaleźliśmy tekstu dla tego utworu.")
                .size(12.5)
                .color(theme::TEXT_MUTED),
        );
        return seek;
    }

    let current = lyrics.current_line(view.position);

    // Follow the music, but only when the highlighted line actually moves:
    // otherwise the user could not scroll around freely.
    let follow_id = egui::Id::new(("rustify-lyrics-follow", view.id));
    let last = ui.ctx().data_mut(|data| {
        let slot = data.get_temp_mut_or(follow_id, usize::MAX);
        let previous = *slot;
        *slot = current.unwrap_or(usize::MAX);
        previous
    });
    let follow = current.filter(|_| current != Some(last));

    egui::ScrollArea::vertical()
        .id_salt(("now-playing-lyrics", view.id))
        .max_height(view.max_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_current = Some(index) == current;
                let size = if is_current { 17.0 } else { 14.5 };
                let colour = if is_current {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                };
                let mut text = RichText::new(&line.text).size(size).color(colour);
                if is_current {
                    text = text.strong();
                }
                let response = ui
                    .add(egui::Label::new(text).wrap().sense(egui::Sense::click()))
                    .on_hover_cursor(if line.at.is_some() {
                        egui::CursorIcon::PointingHand
                    } else {
                        egui::CursorIcon::Default
                    });
                if response.clicked() {
                    if let Some(at) = line.at {
                        seek = Some(at);
                    }
                }
                if is_current && follow == Some(index) {
                    response.scroll_to_me(Some(egui::Align::Center));
                }
                ui.add_space(7.0);
            }
        });

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("Tekst: {}", lyrics.source))
            .size(10.0)
            .color(theme::TEXT_FAINT),
    );

    seek
}

/// The right panel's version: draws the block and turns a click into an action.
fn lyrics_panel(
    ui: &mut egui::Ui,
    data: &NowPlayingData<'_>,
    action: &mut Option<NowPlayingAction>,
) {
    let height = (ui.available_height() - 6.0).max(120.0);
    if let Some(seconds) = lyrics_block(
        ui,
        LyricsView {
            lyrics: data.lyrics,
            loading: data.lyrics_loading,
            error: data.lyrics_error,
            position: data.position,
            max_height: height,
            id: "panel",
        },
    ) {
        *action = Some(NowPlayingAction::Seek(seconds));
    }
}
