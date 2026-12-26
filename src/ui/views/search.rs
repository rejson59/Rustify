//! Search view.

use eframe::egui::{self, CornerRadius, Margin, RichText};

use crate::spotify::models::{Album, Artist, SearchResults, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Tracks,
    Albums,
    Artists,
}

pub struct SearchState<'a> {
    pub query: &'a mut String,
    pub filter: &'a mut Filter,
    pub results: Option<&'a SearchResults>,
    pub loading: bool,
}

pub enum SearchAction {
    Submit(String),
    PlayTrack(Box<Track>),
}

pub fn show(ui: &mut egui::Ui, state: SearchState<'_>) -> Option<SearchAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.label(
        RichText::new("Szukaj")
            .size(28.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.add_space(14.0);

    // Search box -----------------------------------------------------------
    let box_response = egui::Frame::new()
        .fill(theme::SURFACE_2)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                widgets::paint_icon(ui.painter(), icon_rect, Icon::Search, theme::TEXT_MUTED);
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(state.query)
                        .frame(egui::Frame::NONE)
                        .hint_text(
                            RichText::new("Czego chcesz posłuchać?")
                                .size(13.5)
                                .color(theme::TEXT_FAINT),
                        )
                        .desired_width(ui.available_width() - 10.0),
                )
            })
            .inner
        });

    let text_response = box_response.inner;
    let submitted =
        text_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));

    if submitted && !state.query.trim().is_empty() {
        action = Some(SearchAction::Submit(state.query.trim().to_string()));
    }

    ui.add_space(14.0);

    // Filter chips ---------------------------------------------------------
    ui.horizontal(|ui| {
        for (filter, label) in [
            (Filter::All, "Wszystko"),
            (Filter::Tracks, "Utwory"),
            (Filter::Albums, "Albumy"),
            (Filter::Artists, "Artyści"),
        ] {
            if widgets::pill(ui, label, *state.filter == filter).clicked() {
                *state.filter = filter;
            }
        }
    });
    ui.add_space(16.0);

    let Some(results) = state.results else {
        if state.loading {
            widgets::loading_rows(ui, 6);
        } else {
            widgets::empty_state(
                ui,
                Icon::Search,
                "Wpisz coś i naciśnij Enter",
                "Szukamy w utworach, albumach i artystach.",
            );
        }
        return action;
    };

    let tracks: Vec<Track> = results
        .tracks
        .as_ref()
        .map(|page| page.items.clone())
        .unwrap_or_default();
    let albums: Vec<Album> = results
        .albums
        .as_ref()
        .map(|page| page.items.clone())
        .unwrap_or_default();
    let artists: Vec<Artist> = results
        .artists
        .as_ref()
        .map(|page| page.items.clone())
        .unwrap_or_default();

    if matches!(state.filter, Filter::All | Filter::Tracks) && !tracks.is_empty() {
        widgets::section_header(ui, "Utwory", None);
        ui.add_space(4.0);
        let shown: Vec<Track> = tracks.iter().take(10).cloned().collect();
        let response = widgets::track_list(ui, &shown, None, false, false);
        if let Some(index) = response.play {
            if let Some(track) = shown.get(index) {
                action = Some(SearchAction::PlayTrack(Box::new(track.clone())));
            }
        }
        ui.add_space(20.0);
    }

    if matches!(state.filter, Filter::All | Filter::Albums) && !albums.is_empty() {
        widgets::section_header(ui, "Albumy", None);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for album in albums.iter().take(12) {
                let card = widgets::card(
                    ui,
                    &album.name,
                    &album
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    album.art().as_deref(),
                    &album.name,
                    168.0,
                );
                if card.play || card.clicked {
                    action = Some(SearchAction::Submit(album.name.clone()));
                }
            }
        });
        ui.add_space(20.0);
    }

    if matches!(state.filter, Filter::All | Filter::Artists) && !artists.is_empty() {
        widgets::section_header(ui, "Artyści", None);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for artist in artists.iter().take(12) {
                let card = widgets::card(
                    ui,
                    &artist.name,
                    "Artysta",
                    artist.art().as_deref(),
                    &artist.name,
                    168.0,
                );
                if card.play || card.clicked {
                    action = Some(SearchAction::Submit(artist.name.clone()));
                }
            }
        });
    }

    if tracks.is_empty() && albums.is_empty() && artists.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Search,
            "Nic nie znaleziono",
            "Spróbuj innej frazy — bez polskich znaków też działa.",
        );
    }

    action
}
