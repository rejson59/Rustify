//! Search: "Browse all" tiles when the box is empty, results when it is not.

use std::collections::HashSet;

use eframe::egui::{self, CornerRadius, Margin, RichText};

use crate::spotify::models::{Album, Artist, Playlist, SearchResults, Show, Track};
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, TrackAction, TrackTable};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Tracks,
    Playlists,
    Albums,
    Artists,
    Podcasts,
}

pub struct SearchState<'a> {
    pub query: &'a mut String,
    pub filter: &'a mut Filter,
    pub results: Option<&'a SearchResults>,
    pub loading: bool,
    pub current: Option<&'a str>,
    pub playing: bool,
    pub liked: &'a HashSet<String>,
    /// Playlists the user may add a track to: `(id, name)`.
    pub playlists: &'a [(String, String)],
    /// "Ostatnie wyszukiwania", newest first.
    pub recent: &'a [String],
}

pub enum SearchAction {
    Submit(String),
    /// The user is still typing — the app debounces these into a search.
    Typing(String),
    PlayTrack(Box<Track>),
    ToggleLike(Box<Track>),
    AddToQueue(Box<Track>),
    OpenAlbum(String),
    OpenArtist(String),
    OpenShow(String),
    OpenPlaylist(String),
    AddToPlaylist(Box<Track>, String),
}

const BROWSE: &[&str] = &[
    "Pop",
    "Hip-Hop",
    "Rock",
    "Muzyka polska",
    "Electronic",
    "Jazz",
    "Lo-fi",
    "Indie",
    "Rap",
    "Klasyka",
    "Metal",
    "Chill",
];

pub fn show(ui: &mut egui::Ui, state: SearchState<'_>) -> Option<SearchAction> {
    let mut action = None;

    ui.add_space(4.0);
    ui.label(
        RichText::new("Szukaj")
            .size(26.0)
            .strong()
            .color(theme::TEXT),
    );
    ui.add_space(12.0);

    let text_response = egui::Frame::new()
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
                            RichText::new("Co chcesz odtworzyć?")
                                .size(13.5)
                                .color(theme::TEXT_FAINT),
                        )
                        .desired_width(ui.available_width() - 10.0),
                )
            })
            .inner
        })
        .inner;

    if text_response.changed() {
        action = Some(SearchAction::Typing(state.query.trim().to_string()));
    }

    if text_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        let query = state.query.trim().to_string();
        if !query.is_empty() {
            action = Some(SearchAction::Submit(query));
        }
    }

    ui.add_space(14.0);

    ui.horizontal(|ui| {
        for (filter, label) in [
            (Filter::All, "Wszystko"),
            (Filter::Tracks, "Utwory"),
            (Filter::Playlists, "Playlisty"),
            (Filter::Albums, "Albumy"),
            (Filter::Artists, "Artyści"),
            (Filter::Podcasts, "Podcasty i programy"),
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
            if !state.recent.is_empty() {
                widgets::section_header(ui, "Ostatnie wyszukiwania", None);
                ui.add_space(4.0);
                for query in state.recent.iter().take(8) {
                    let row = widgets::library_item(
                        ui,
                        query,
                        "Wyszukiwanie",
                        None,
                        query,
                        true,
                        false,
                    );
                    if row.clicked() {
                        action = Some(SearchAction::Submit(query.clone()));
                    }
                }
                ui.add_space(20.0);
            }
            browse_all(ui, &mut action);
        }
        return action;
    };

    if results.tracks.is_none()
        && results.playlists.is_none()
        && results.albums.is_none()
        && results.artists.is_none()
        && results.shows.is_none()
    {
        widgets::loading_rows(ui, 6);
        return action;
    }

    let tracks: Vec<Track> = results
        .tracks
        .as_ref()
        .map(|page| page.items.clone())
        .unwrap_or_default();
    let playlists: Vec<Playlist> = results
        .playlists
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
    let shows: Vec<Show> = results
        .shows
        .as_ref()
        .map(|page| page.items.clone())
        .unwrap_or_default();

    // Spotify's "top result" card, shown above the sections.
    if matches!(state.filter, Filter::All) {
        if let Some(best) = tracks.first() {
            widgets::section_header(ui, "Najtrafniejsze", None);
            ui.add_space(6.0);

            let (card_rect, response) =
                ui.allocate_exact_size(egui::vec2(320.0, 132.0), egui::Sense::click());
            if response.hovered() {
                ui.painter()
                    .rect_filled(card_rect, CornerRadius::same(8), theme::SURFACE_2);
            }

            let art_rect = egui::Rect::from_min_size(
                card_rect.min + egui::vec2(16.0, 16.0),
                egui::Vec2::splat(84.0),
            );
            widgets::paint_cover(
                ui.painter(),
                art_rect,
                best.art().as_deref(),
                &best.name,
                6.0,
                Some(ui),
            );

            widgets::paint_text(
                ui.painter(),
                egui::Pos2::new(art_rect.left(), art_rect.bottom() + 18.0),
                egui::Align2::LEFT_CENTER,
                &best.name,
                theme::font(22.0),
                theme::TEXT,
                card_rect.width() - 120.0,
            );
            widgets::paint_text(
                ui.painter(),
                egui::Pos2::new(art_rect.left(), art_rect.bottom() + 40.0),
                egui::Align2::LEFT_CENTER,
                &format!("Utwór • {}", best.artists_line()),
                theme::font(12.0),
                theme::TEXT_MUTED,
                card_rect.width() - 120.0,
            );

            let fab_center = egui::Pos2::new(card_rect.right() - 34.0, card_rect.bottom() - 34.0);
            ui.painter().circle_filled(fab_center, 22.0, theme::GREEN);
            widgets::paint_icon(
                ui.painter(),
                egui::Rect::from_center_size(fab_center, egui::Vec2::splat(16.0)),
                Icon::Play,
                egui::Color32::BLACK,
            );

            if response.clicked() {
                action = Some(SearchAction::PlayTrack(Box::new(best.clone())));
            }

            ui.add_space(18.0);
        }
    }

    if matches!(state.filter, Filter::All | Filter::Tracks) && !tracks.is_empty() {
        widgets::section_header(ui, "Utwory", None);
        ui.add_space(4.0);

        let shown: Vec<Track> = tracks.iter().take(10).cloned().collect();
        let table = TrackTable {
            current: state.current,
            playing: state.playing,
            liked: state.liked,
            show_album: true,
            show_added: false,
            added: None,
            dense: false,
            playlists: state.playlists,
            own_playlist: false,
            reorderable: false,
        };

        if let Some(track_action) = widgets::track_table(ui, &shown, &table) {
            action = Some(match track_action {
                TrackAction::Play(index) => SearchAction::PlayTrack(Box::new(shown[index].clone())),
                TrackAction::ToggleLike(index) => {
                    SearchAction::ToggleLike(Box::new(shown[index].clone()))
                }
                TrackAction::AddToQueue(index) => {
                    SearchAction::AddToQueue(Box::new(shown[index].clone()))
                }
                TrackAction::OpenAlbum(index) => SearchAction::OpenAlbum(
                    shown[index]
                        .album
                        .as_ref()
                        .and_then(|album| album.id.clone())
                        .unwrap_or_default(),
                ),
                TrackAction::OpenArtist(index) => SearchAction::OpenArtist(
                    shown[index]
                        .artists
                        .first()
                        .and_then(|artist| artist.id.clone())
                        .unwrap_or_default(),
                ),
                TrackAction::AddToPlaylist(index, playlist_id) => {
                    SearchAction::AddToPlaylist(Box::new(shown[index].clone()), playlist_id)
                }
                TrackAction::RemoveFromPlaylist(_) | TrackAction::MoveTrack { .. } => {
                    return action;
                }
            });
        }
        ui.add_space(20.0);
    }

    if matches!(state.filter, Filter::All | Filter::Playlists) && !playlists.is_empty() {
        widgets::section_header(ui, "Playlisty", None);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for playlist in playlists.iter().take(12) {
                let card = widgets::card(
                    ui,
                    &playlist.name,
                    &format!("Playlista • {}", playlist.owner.name()),
                    playlist.art().as_deref(),
                    &playlist.name,
                    168.0,
                );
                if card.clicked || card.play {
                    action = Some(SearchAction::OpenPlaylist(playlist.id.clone()));
                }
            }
        });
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
                    &album.artists_line(),
                    album.art().as_deref(),
                    &album.name,
                    168.0,
                );
                if let Some(id) = &album.id {
                    if card.clicked || card.play {
                        action = Some(SearchAction::OpenAlbum(id.clone()));
                    }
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
                if let Some(id) = &artist.id {
                    if card.clicked || card.play {
                        action = Some(SearchAction::OpenArtist(id.clone()));
                    }
                }
            }
        });
    }

    if matches!(state.filter, Filter::All | Filter::Podcasts) && !shows.is_empty() {
        widgets::section_header(ui, "Podcasty i programy", None);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for show in shows.iter().take(12) {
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
                        action = Some(SearchAction::OpenShow(id.clone()));
                    }
                }
            }
        });
        ui.add_space(20.0);
    }

    if tracks.is_empty()
        && playlists.is_empty()
        && albums.is_empty()
        && artists.is_empty()
        && shows.is_empty()
    {
        widgets::empty_state(
            ui,
            Icon::Search,
            "Nic nie znaleziono",
            "Spróbuj innej frazy — bez polskich znaków też działa.",
        );
    }

    action
}

fn browse_all(ui: &mut egui::Ui, action: &mut Option<SearchAction>) {
    widgets::section_header(ui, "Przeglądaj wszystko", None);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
        for category in BROWSE {
            if widgets::browse_tile(ui, category, category, 200.0).clicked() {
                *action = Some(SearchAction::Submit(category.to_string()));
            }
        }
    });
}
