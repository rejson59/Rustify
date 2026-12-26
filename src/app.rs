//! The application itself: layout (sidebar / top bar / content / player bar),
//! event handling and every user action.

use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

use crate::config::{self, Config};
use crate::demo;
use crate::net::{Event, Net};
use crate::spotify::auth;
use crate::spotify::models::{format_duration, Track};
use crate::spotify::Spotify;
use crate::state::{Home, Library, Nav, Player, Repeat, Search, Toast, View};
use crate::ui::theme;
use crate::ui::views::{home, library, login, playlist, search};
use crate::ui::widgets::{self, Icon};

pub struct Rustify {
    net: Net,
    events: Receiver<Event>,

    config: Config,
    demo: bool,
    spotify: Option<Arc<Spotify>>,

    login: login::LoginState,
    auth_url: Option<String>,

    profile: Option<crate::spotify::models::UserProfile>,
    library: Library,
    liked_view: Option<crate::spotify::models::Playlist>,
    home: Home,
    search: Search,
    search_filter: search::Filter,
    devices: Vec<crate::spotify::models::Device>,

    player: Player,
    nav: Nav,
    toasts: Vec<Toast>,

    show_settings: bool,
    show_devices: bool,
    settings_client_id: String,
    settings_port: String,

    last_playback_poll: Instant,
    last_volume_push: Instant,

    /// In demo mode there is no Spotify queue, so we keep a tiny one ourselves.
    demo_queue: Vec<Track>,
    demo_index: usize,
}

impl Rustify {
    pub fn new(cc: &eframe::CreationContext<'_>, demo_mode: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::install(&ctx);
        egui_extras::install_image_loaders(&ctx);

        let (net, events) = Net::new(ctx);
        let config = Config::load();

        let mut app = Self {
            net,
            events,
            demo: false,
            spotify: None,
            login: login::LoginState::default(),
            auth_url: None,
            profile: None,
            library: Library::default(),
            liked_view: None,
            home: Home::default(),
            search: Search::default(),
            search_filter: search::Filter::All,
            devices: Vec::new(),
            player: Player::default(),
            nav: Nav::default(),
            toasts: Vec::new(),
            show_settings: false,
            show_devices: false,
            settings_client_id: config.client_id().unwrap_or_default(),
            settings_port: config.port().to_string(),
            last_playback_poll: Instant::now(),
            last_volume_push: Instant::now(),
            demo_queue: Vec::new(),
            demo_index: 0,
            config,
        };

        app.player.volume = app.config.volume;
        app.login.client_id = app.settings_client_id.clone();
        app.login.port = app.settings_port.clone();

        if demo_mode {
            app.start_demo();
        } else if let (Some(client_id), Some(token)) =
            (app.config.client_id(), app.config.token.clone())
        {
            if !token.is_empty() {
                app.connect(client_id, token);
            }
        }

        app
    }

    // ------------------------------------------------------------- lifecycle

    fn connect(&mut self, client_id: String, token: crate::spotify::auth::StoredToken) {
        match Spotify::new(client_id, token, config::token_path()) {
            Ok(spotify) => {
                self.spotify = Some(Arc::new(spotify));
                self.profile = None;
                self.refresh_all();
            }
            Err(error) => self.toast(error.to_string(), true),
        }
    }

    fn refresh_all(&mut self) {
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.library.loading_playlists = true;
        self.library.loading_liked = true;

        let job = spotify.clone();
        self.net.spawn(move |_| match job.me() {
            Ok(profile) => Some(Event::Profile(profile)),
            Err(error) => Some(Event::Error(error.to_string())),
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.my_playlists() {
            Ok(playlists) => Some(Event::Playlists(playlists)),
            Err(error) => Some(Event::Error(error.to_string())),
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.liked_songs() {
            Ok(tracks) => Some(Event::LikedSongs(tracks)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.playback() {
            Ok(state) => Some(Event::Playback(state)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.devices() {
            Ok(devices) => Some(Event::Devices(devices)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.recently_played() {
            Ok(items) => Some(Event::Recent(
                items.into_iter().map(|item| item.track).collect(),
            )),
            Err(_) => None,
        });

        let _ = spotify;
    }

    fn start_demo(&mut self) {
        self.demo = true;
        self.login.waiting = false;
        self.spotify = None;
        self.profile = Some(demo::profile());
        self.library.playlists = demo::playlists();
        self.library.loading_playlists = false;
        self.library.loading_liked = false;
        self.library.liked = Some(demo::liked_songs());
        for playlist in &self.library.playlists {
            if let Some(detail) = demo::playlist(&playlist.id) {
                self.library.details.insert(playlist.id.clone(), detail);
            }
        }
        self.home.recent = demo::recently_played();
        self.home.loaded = true;
        self.devices = demo::devices();
        self.player.apply(Some(demo::now_playing()));
        self.liked_view = Some(playlist::liked_playlist(
            self.library.liked.clone().unwrap_or_default(),
        ));
        self.nav = Nav::default();
        self.toast(
            "Tryb demo: dane są wymyślone, sterowanie działa lokalnie.",
            false,
        );
    }

    fn logout(&mut self) {
        self.config.token = None;
        self.config.save();
        self.spotify = None;
        self.profile = None;
        self.demo = false;
        self.library = Library::default();
        self.liked_view = None;
        self.home = Home::default();
        self.player = Player::default();
        self.devices.clear();
        self.nav = Nav::default();
        self.login.waiting = false;
        self.login.error = None;
        self.login.message = None;
        self.auth_url = None;
        self.show_settings = false;
    }

    fn start_login(&mut self) {
        self.login.error = None;
        self.login.message = None;

        let typed = self.settings_client_id.trim().to_string();
        let client_id = if typed.is_empty() {
            self.config.client_id()
        } else {
            Some(typed)
        };

        let Some(client_id) = client_id else {
            self.login.error = Some("Najpierw wklej Client ID swojej aplikacji Spotify.".into());
            return;
        };

        let port = self
            .settings_port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 1024)
            .unwrap_or(config::DEFAULT_PORT);

        self.config.client_id = Some(client_id.clone());
        self.config.port = port;
        self.config.save();

        self.login.waiting = true;
        self.auth_url = None;

        let net = self.net.clone();
        let token_path = config::token_path();
        net.spawn(move |net| {
            let pkce = auth::new_pkce();
            let url = auth::authorize_url(&client_id, port, &pkce.challenge);
            net.send(Event::AuthUrl(url.clone()));

            if auth::open_browser(&url).is_err() {
                net.send(Event::Error(
                    "Nie udało się otworzyć przeglądarki — otwórz link z ekranu logowania.".into(),
                ));
            }

            let code = match auth::wait_for_code(port, Duration::from_secs(300)) {
                Ok(code) => code,
                Err(error) => return Some(Event::AuthFailed(error.to_string())),
            };

            let http = match crate::spotify::client::build_http() {
                Ok(http) => http,
                Err(error) => return Some(Event::AuthFailed(error.to_string())),
            };

            match auth::exchange_code(&http, &client_id, port, &code, &pkce.verifier) {
                Ok(token) => {
                    let mut profile = crate::spotify::models::UserProfile::default();
                    if let Ok(client) =
                        Spotify::new(client_id.clone(), token.clone(), token_path.clone())
                    {
                        if let Ok(me) = client.me() {
                            profile = me;
                        }
                    }
                    Some(Event::LoggedIn { token, profile })
                }
                Err(error) => Some(Event::AuthFailed(error.to_string())),
            }
        });
    }

    // ----------------------------------------------------------------- events

    fn handle_events(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::AuthUrl(url) => self.auth_url = Some(url),
                Event::AuthFailed(message) => {
                    self.login.waiting = false;
                    self.auth_url = None;
                    self.login.error = Some(message);
                }
                Event::LoggedIn { token, profile } => {
                    self.login.waiting = false;
                    self.login.error = None;
                    self.auth_url = None;
                    self.profile = Some(profile);
                    self.config.token = Some(token.clone());
                    self.config.save();
                    if let Some(client_id) = self.config.client_id() {
                        if let Ok(spotify) = Spotify::new(client_id, token, config::token_path()) {
                            self.spotify = Some(Arc::new(spotify));
                            self.refresh_all();
                        }
                    }
                    self.toast("Zalogowano do Spotify.", false);
                }
                Event::Profile(profile) => {
                    self.settings_client_id = self.config.client_id().unwrap_or_default();
                    self.profile = Some(profile);
                }
                Event::Playlists(playlists) => {
                    self.library.playlists = playlists;
                    self.library.loading_playlists = false;
                }
                Event::Playlist(playlist) => {
                    self.library.details.insert(playlist.id.clone(), *playlist);
                }
                Event::LikedSongs(tracks) => {
                    self.library.loading_liked = false;
                    self.liked_view = Some(playlist::liked_playlist(tracks.clone()));
                    self.library.liked = Some(tracks);
                }
                Event::Recent(tracks) => {
                    self.home.recent = tracks;
                    self.home.loaded = true;
                }
                Event::Search(query, results) => {
                    if query == self.search.submitted {
                        self.search.results = Some(results);
                    }
                    self.search.loading = false;
                }
                Event::Playback(state) => self.player.apply(state),
                Event::Devices(devices) => self.devices = devices,
                Event::Done(message) => self.toast(message, false),
                Event::Error(message) => self.toast(message, true),
            }
        }
    }

    fn maybe_poll_playback(&mut self) {
        if self.demo || self.spotify.is_none() {
            return;
        }
        if self.last_playback_poll.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.last_playback_poll = Instant::now();

        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.net.spawn(move |_| match spotify.playback() {
            Ok(state) => Some(Event::Playback(state)),
            Err(_) => None,
        });
    }

    // ---------------------------------------------------------------- actions

    fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toasts.push(Toast::new(text, error));
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn run_action<F>(&self, job: F)
    where
        F: FnOnce() -> Result<(), crate::spotify::ApiError> + Send + 'static,
    {
        self.net.spawn(move |_| match job() {
            Ok(()) => None,
            Err(error) => Some(Event::Error(error.to_string())),
        });
    }

    fn navigate(&mut self, view: View) {
        self.nav.open(view);
        if let View::Playlist(id) = self.nav.current() {
            self.ensure_playlist(&id);
        }
    }

    fn ensure_playlist(&mut self, id: &str) {
        if self.demo {
            if let Some(playlist) = demo::playlist(id) {
                self.library.details.insert(id.to_string(), playlist);
            }
            return;
        }
        if self.library.details.contains_key(id) {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let wanted = id.to_string();
        self.net.spawn(move |_| match spotify.playlist(&wanted) {
            Ok(playlist) => Some(Event::Playlist(Box::new(playlist))),
            Err(error) => Some(Event::Error(error.to_string())),
        });
    }

    fn toggle_play(&mut self) {
        let playing = self.player.is_playing;
        let position = self.player.position_ms();
        self.player.is_playing = !playing;
        self.player.set_position(position);

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        if playing {
            self.run_action(move || spotify.pause());
        } else {
            self.run_action(move || spotify.resume());
        }
    }

    fn next_track(&mut self) {
        if self.demo {
            self.demo_step(1);
            return;
        }
        self.player.set_position(0);
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.next());
    }

    fn previous_track(&mut self) {
        if self.demo {
            self.demo_step(-1);
            return;
        }
        self.player.set_position(0);
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.previous());
    }

    /// Move through the demo queue (`delta` is +1 or -1) and wrap around.
    fn demo_step(&mut self, delta: isize) {
        if self.demo_queue.is_empty() {
            return;
        }
        let length = self.demo_queue.len() as isize;
        let next = (self.demo_index as isize + delta).rem_euclid(length) as usize;
        self.demo_index = next;

        if let Some(track) = self.demo_queue.get(next).cloned() {
            self.player.duration_ms = track.duration_ms;
            self.player.track = Some(track);
            self.player.is_playing = true;
            self.player.set_position(0);
        }
    }

    fn seek_to(&mut self, position_ms: u64) {
        self.player.set_position(position_ms);
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.seek(position_ms));
    }

    fn toggle_shuffle(&mut self) {
        let shuffle = !self.player.shuffle;
        self.player.shuffle = shuffle;
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.set_shuffle(shuffle));
    }

    fn cycle_repeat(&mut self) {
        let mode = self.player.repeat.next();
        self.player.repeat = mode;
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.set_repeat(mode.as_api()));
    }

    fn set_volume(&mut self, volume: f32) {
        self.player.volume = volume.clamp(0.0, 1.0);
        self.config.volume = self.player.volume;

        if self.demo || self.last_volume_push.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_volume_push = Instant::now();
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let percent = (self.player.volume * 100.0).round() as u8;
        self.run_action(move || spotify.set_volume(percent));
    }

    fn transfer_to(&mut self, device_id: String) {
        self.toast("Przenoszę odtwarzanie…", false);
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.transfer(&device_id));
    }

    fn play_playlist(&mut self, id: &str, offset: Option<usize>) {
        if let Some(playlist) = self.library.playlist(id) {
            let tracks = playlist.tracks();
            let start = offset.unwrap_or(0);
            if let Some(track) = tracks.get(start).cloned() {
                self.demo_queue = tracks;
                self.demo_index = start;
                self.player.duration_ms = track.duration_ms;
                self.player.track = Some(track);
                self.player.is_playing = true;
                self.player.set_position(0);
            }
        }

        if self.demo || id == "liked" {
            return;
        }

        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let uri = format!("spotify:playlist:{id}");
        let offset = offset.map(|value| value as u32);
        self.run_action(move || spotify.play_context(&uri, offset));
    }

    fn play_track(&mut self, track: Track) {
        self.demo_queue = vec![track.clone()];
        self.demo_index = 0;
        self.player.duration_ms = track.duration_ms;
        self.player.track = Some(track.clone());
        self.player.is_playing = true;
        self.player.set_position(0);

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let uri = track.uri.clone();
        self.run_action(move || spotify.play_uris(&[uri], None));
    }

    fn play_liked(&mut self) {
        let Some(tracks) = self.library.liked.clone() else {
            return;
        };
        self.demo_queue = tracks.clone();
        self.demo_index = 0;
        if let Some(first) = tracks.first() {
            self.player.duration_ms = first.duration_ms;
            self.player.track = Some(first.clone());
            self.player.is_playing = true;
            self.player.set_position(0);
        }
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let uris = tracks
            .iter()
            .map(|track| track.uri.clone())
            .filter(|uri| !uri.is_empty())
            .collect::<Vec<_>>();
        if uris.is_empty() {
            return;
        }
        self.run_action(move || spotify.play_uris(&uris, None));
    }

    fn submit_search(&mut self, query: String) {
        if query.trim().is_empty() {
            return;
        }
        self.search.query = query.clone();
        self.search.submitted = query.clone();
        if !matches!(self.nav.current(), View::Search) {
            self.navigate(View::Search);
        }

        if self.demo {
            self.search.results = Some(demo::search(&query));
            self.search.loading = false;
            return;
        }

        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.search.loading = true;
        self.net.spawn(move |_| {
            let wanted = query.clone();
            match spotify.search(&query) {
                Ok(results) => Some(Event::Search(wanted, results)),
                Err(error) => Some(Event::Error(error.to_string())),
            }
        });
    }

    // -------------------------------------------------------------------- UI

    fn login_screen(&mut self, ui: &mut egui::Ui) {
        let auth_url = self.auth_url.clone();
        let action = login::show(ui, &mut self.login, auth_url.as_deref());
        match action {
            login::LoginAction::None => {}
            login::LoginAction::StartLogin => {
                self.settings_client_id = self.login.client_id.trim().to_string();
                self.settings_port = self.login.port.trim().to_string();
                self.start_login();
            }
            login::LoginAction::Demo => self.start_demo(),
            login::LoginAction::Cancel => {
                self.login.waiting = false;
                self.auth_url = None;
            }
            login::LoginAction::Copy(text) => {
                ui.ctx().copy_text(text);
                self.toast("Redirect URI skopiowany do schowka.", false);
            }
            login::LoginAction::OpenUrl(url) => {
                if auth::open_browser(&url).is_err() {
                    ui.ctx().copy_text(url);
                    self.toast("Nie mogę otworzyć przeglądarki — link w schowku.", true);
                }
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let back_color = if self.nav.can_back() {
                theme::TEXT
            } else {
                theme::TEXT_FAINT
            };
            if widgets::icon_button(ui, Icon::Back, 30.0, back_color, "Wstecz").clicked() {
                self.nav.back();
            }
            let forward_color = if self.nav.can_forward() {
                theme::TEXT
            } else {
                theme::TEXT_FAINT
            };
            if widgets::icon_button(ui, Icon::Forward, 30.0, forward_color, "Dalej").clicked() {
                self.nav.forward();
            }

            ui.add_space(6.0);
            if let Some(profile) = &self.profile {
                if self.demo {
                    ui.label(
                        RichText::new("TRYB DEMO")
                            .size(10.0)
                            .strong()
                            .color(theme::GREEN),
                    );
                } else if profile.is_premium() {
                    ui.label(
                        RichText::new("PREMIUM")
                            .size(10.0)
                            .strong()
                            .color(theme::TEXT_FAINT),
                    );
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let name = self
                    .profile
                    .as_ref()
                    .map(|profile| profile.name())
                    .unwrap_or_default();
                let art = self.profile.as_ref().and_then(|profile| profile.art());
                let response = widgets::avatar(ui, art.as_deref(), 30.0, &name);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.show_settings = true;
                }

                ui.add_space(6.0);
                let device_label = self
                    .player
                    .device
                    .as_ref()
                    .map(|device| device.name.clone())
                    .unwrap_or_else(|| "Brak urządzenia".to_string());

                let button = egui::Button::new(
                    RichText::new(device_label)
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                )
                .fill(theme::SURFACE_2)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(99));

                if ui.add(button).clicked() {
                    self.show_devices = true;
                }
                let (icon_rect, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                widgets::paint_icon(ui.painter(), icon_rect, Icon::Device, theme::TEXT_MUTED);
            });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
            widgets::paint_icon(ui.painter(), rect, Icon::Spotify, theme::GREEN);
            ui.add_space(2.0);
            ui.label(
                RichText::new("Rustify")
                    .size(18.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });

        ui.add_space(12.0);

        let current = self.nav.current();

        if widgets::nav_item(ui, Icon::HomeFilled, "Start", current == View::Home).clicked() {
            self.navigate(View::Home);
        }
        if widgets::nav_item(ui, Icon::Search, "Szukaj", current == View::Search).clicked() {
            self.navigate(View::Search);
        }
        if widgets::nav_item(ui, Icon::Library, "Biblioteka", current == View::Library).clicked() {
            self.navigate(View::Library);
        }

        ui.add_space(10.0);
        widgets::divider(ui);
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("TWOJA BIBLIOTEKA")
                    .size(10.5)
                    .strong()
                    .color(theme::TEXT_FAINT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Plus, 24.0, theme::TEXT_MUTED, "Odśwież")
                    .clicked()
                {
                    if self.demo {
                        self.toast("Tryb demo — dane są statyczne.", false);
                    } else {
                        self.refresh_all();
                    }
                }
            });
        });

        let mut open_playlist: Option<String> = None;
        let mut open_liked = false;

        let liked_selected = matches!(current, View::Liked);
        let rows_height = (ui.available_height() - 64.0).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(rows_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if widgets::sidebar_row(
                    ui,
                    "Polubione utwory",
                    "Playlista",
                    None,
                    "Polubione utwory",
                    liked_selected,
                )
                .clicked()
                {
                    open_liked = true;
                }

                for playlist in &self.library.playlists {
                    let selected = current.is_playlist(&playlist.id);
                    let subtitle = format!("Playlista • {}", playlist.owner.name());
                    if widgets::sidebar_row(
                        ui,
                        &playlist.name,
                        &subtitle,
                        playlist.art().as_deref(),
                        &playlist.name,
                        selected,
                    )
                    .clicked()
                    {
                        open_playlist = Some(playlist.id.clone());
                    }
                }
            });

        if open_liked {
            self.navigate(View::Liked);
        }
        if let Some(id) = open_playlist {
            self.navigate(View::Playlist(id));
        }

        // User chip at the very bottom.
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            let name = self
                .profile
                .as_ref()
                .map(|profile| profile.name())
                .unwrap_or_default();
            let art = self.profile.as_ref().and_then(|profile| profile.art());
            let premium = self
                .profile
                .as_ref()
                .map(|profile| profile.is_premium())
                .unwrap_or(false);

            ui.horizontal(|ui| {
                widgets::avatar(ui, art.as_deref(), 30.0, &name);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if name.is_empty() {
                            "Niezalogowany"
                        } else {
                            &name
                        })
                        .size(12.5)
                        .strong()
                        .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(if premium { "Premium" } else { "Darmowe" })
                            .size(10.5)
                            .color(theme::TEXT_FAINT),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::More, 26.0, theme::TEXT_MUTED, "Ustawienia")
                        .clicked()
                    {
                        self.show_settings = true;
                    }
                });
            });
            ui.add_space(4.0);
        });
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        let view = self.nav.current();
        let current_track = self.player.current_track_id();
        let playing = self.player.is_playing;

        let mut playlist_action: Option<playlist::PlaylistAction> = None;
        let mut home_action: Option<home::HomeAction> = None;
        let mut search_action: Option<search::SearchAction> = None;
        let mut library_action: Option<library::LibraryAction> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match &view {
                View::Home => {
                    let name = self
                        .profile
                        .as_ref()
                        .map(|profile| profile.name())
                        .unwrap_or_default();
                    home_action = home::show(
                        ui,
                        home::HomeData {
                            name,
                            playlists: &self.library.playlists,
                            recent: &self.home.recent,
                            liked_count: self
                                .library
                                .liked
                                .as_ref()
                                .map(|tracks| tracks.len())
                                .unwrap_or(0),
                            loading: self.library.loading_playlists,
                            demo: self.demo,
                        },
                    );
                }
                View::Search => {
                    let mut query = std::mem::take(&mut self.search.query);
                    let mut filter = self.search_filter;
                    let results = self.search.results.take();
                    search_action = search::show(
                        ui,
                        search::SearchState {
                            query: &mut query,
                            filter: &mut filter,
                            results: results.as_ref(),
                            loading: self.search.loading,
                        },
                    );
                    self.search.query = query;
                    self.search_filter = filter;
                    self.search.results = results;
                }
                View::Library => {
                    library_action = library::show(
                        ui,
                        library::LibraryData {
                            playlists: &self.library.playlists,
                            liked_count: self
                                .library
                                .liked
                                .as_ref()
                                .map(|tracks| tracks.len())
                                .unwrap_or(0),
                            loading: self.library.loading_playlists,
                        },
                    );
                }
                View::Liked => {
                    let liked = self.liked_view.take();
                    if let Some(liked) = &liked {
                        playlist_action = playlist::show(
                            ui,
                            playlist::PlaylistData {
                                playlist: liked,
                                current: current_track.as_deref(),
                                playing,
                                liked: true,
                            },
                        );
                    } else {
                        widgets::loading_rows(ui, 8);
                    }
                    self.liked_view = liked;
                }
                View::Playlist(id) => {
                    let cached = self.library.playlist(id).cloned();
                    match &cached {
                        Some(item) => {
                            playlist_action = playlist::show(
                                ui,
                                playlist::PlaylistData {
                                    playlist: item,
                                    current: current_track.as_deref(),
                                    playing,
                                    liked: false,
                                },
                            );
                        }
                        None => {
                            widgets::loading_rows(ui, 8);
                        }
                    }
                }
            });

        match playlist_action {
            Some(playlist::PlaylistAction::PlayAll) => match &view {
                View::Liked => self.play_liked(),
                View::Playlist(id) => {
                    let id = id.clone();
                    self.play_playlist(&id, Some(0));
                }
                _ => {}
            },
            Some(playlist::PlaylistAction::PlayAt(index)) => match &view {
                View::Liked => {
                    if let Some(track) = self
                        .library
                        .liked
                        .as_ref()
                        .and_then(|tracks| tracks.get(index))
                        .cloned()
                    {
                        self.play_track(track);
                    }
                }
                View::Playlist(id) => {
                    let id = id.clone();
                    self.play_playlist(&id, Some(index));
                }
                _ => {}
            },
            Some(playlist::PlaylistAction::PlayRandom) => match &view {
                View::Playlist(id) => {
                    let id = id.clone();
                    self.play_playlist(&id, Some(0));
                }
                View::Liked => self.play_liked(),
                _ => {}
            },
            None => {}
        }

        match home_action {
            Some(home::HomeAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(home::HomeAction::OpenLiked) => self.navigate(View::Liked),
            Some(home::HomeAction::PlayPlaylist(id)) => self.play_playlist(&id, Some(0)),
            Some(home::HomeAction::PlayLiked) => self.play_liked(),
            Some(home::HomeAction::PlayRecent(track)) => self.play_track(*track),
            None => {}
        }

        match search_action {
            Some(search::SearchAction::Submit(query)) => self.submit_search(query),
            Some(search::SearchAction::PlayTrack(track)) => self.play_track(*track),
            None => {}
        }

        match library_action {
            Some(library::LibraryAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(library::LibraryAction::OpenLiked) => self.navigate(View::Liked),
            Some(library::LibraryAction::PlayPlaylist(id)) => self.play_playlist(&id, Some(0)),
            Some(library::LibraryAction::PlayLiked) => self.play_liked(),
            None => {}
        }
    }

    fn player_bar(&mut self, ui: &mut egui::Ui) {
        let total_width = ui.available_width();

        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(total_width * 0.3, 66.0),
                Layout::left_to_right(Align::Center),
                |ui| self.now_playing_cell(ui),
            );

            ui.allocate_ui_with_layout(
                egui::vec2(total_width * 0.4, 66.0),
                Layout::top_down(Align::Center),
                |ui| self.transport(ui),
            );

            ui.allocate_ui_with_layout(
                egui::vec2(total_width * 0.3 - 16.0, 66.0),
                Layout::right_to_left(Align::Center),
                |ui| self.right_controls(ui),
            );
        });
    }

    fn now_playing_cell(&mut self, ui: &mut egui::Ui) {
        let Some(track) = self.player.track.clone() else {
            ui.label(
                RichText::new("Nic nie jest odtwarzane")
                    .size(12.5)
                    .color(theme::TEXT_FAINT),
            );
            return;
        };

        widgets::cover(ui, track.art().as_deref(), &track.name, 52.0, 4.0);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new(&track.name)
                    .size(12.5)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(track.artists_line())
                    .size(11.0)
                    .color(theme::TEXT_MUTED),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let saved = self.current_is_saved();
            let (icon, color, tooltip) = if saved {
                (Icon::HeartFilled, theme::GREEN, "Usuń z polubionych")
            } else {
                (Icon::Heart, theme::TEXT_MUTED, "Polub")
            };
            if widgets::icon_button(ui, icon, 26.0, color, tooltip).clicked() {
                self.toggle_saved_current();
            }
        });
    }

    fn current_is_saved(&self) -> bool {
        let Some(track) = &self.player.track else {
            return false;
        };
        let Some(id) = &track.id else {
            return false;
        };
        self.library
            .liked
            .as_ref()
            .map(|tracks| {
                tracks
                    .iter()
                    .any(|liked| liked.id.as_deref() == Some(id.as_str()))
            })
            .unwrap_or(false)
    }

    fn toggle_saved_current(&mut self) {
        let Some(track) = self.player.track.clone() else {
            return;
        };
        let Some(id) = track.id.clone() else {
            return;
        };
        let now_saved = !self.current_is_saved();

        if let Some(liked) = self.library.liked.as_mut() {
            if now_saved {
                if !liked
                    .iter()
                    .any(|item| item.id.as_deref() == Some(id.as_str()))
                {
                    liked.insert(0, track.clone());
                }
            } else {
                liked.retain(|item| item.id.as_deref() != Some(id.as_str()));
            }
        }
        self.liked_view = Some(playlist::liked_playlist(
            self.library.liked.clone().unwrap_or_default(),
        ));

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.set_saved(&id, now_saved));
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(4.0);

            let shuffle_color = if self.player.shuffle {
                theme::GREEN
            } else {
                theme::TEXT_MUTED
            };
            if widgets::transport_button(ui, Icon::Shuffle, 26.0, shuffle_color).clicked() {
                self.toggle_shuffle();
            }

            if widgets::transport_button(ui, Icon::Prev, 28.0, theme::TEXT).clicked() {
                self.previous_track();
            }

            if widgets::play_fab(ui, self.player.is_playing, 36.0).clicked() {
                self.toggle_play();
            }

            if widgets::transport_button(ui, Icon::Next, 28.0, theme::TEXT).clicked() {
                self.next_track();
            }

            let repeat_icon = if self.player.repeat == Repeat::Track {
                Icon::RepeatOne
            } else {
                Icon::Repeat
            };
            let repeat_color = if self.player.repeat == Repeat::Off {
                theme::TEXT_MUTED
            } else {
                theme::GREEN
            };
            if widgets::transport_button(ui, repeat_icon, 26.0, repeat_color).clicked() {
                self.cycle_repeat();
            }
        });

        ui.add_space(1.0);

        let position = self.player.position_ms();
        let total = self.player.duration_ms;
        let progress = self.player.progress();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format_duration(position))
                    .size(10.0)
                    .color(theme::TEXT_MUTED),
            );

            let bar_width = (ui.available_width() - 52.0).max(120.0);
            let (response, scrub) = widgets::progress_bar(ui, progress, bar_width, true);
            let _ = response;

            if let Some(value) = scrub {
                self.player.scrubbing = Some(value);
                if total > 0 {
                    self.player.set_position((total as f32 * value) as u64);
                }
            } else if let Some(value) = self.player.scrubbing.take() {
                if total > 0 {
                    self.seek_to((total as f32 * value) as u64);
                }
            }

            ui.label(
                RichText::new(format_duration(total))
                    .size(10.0)
                    .color(theme::TEXT_MUTED),
            );
        });
    }

    fn right_controls(&mut self, ui: &mut egui::Ui) {
        // Right-to-left layout: the first thing added is the right-most.
        let (volume_response, volume) = widgets::volume_bar(ui, self.player.volume, 92.0);
        let _ = volume_response;

        if let Some(value) = volume {
            self.set_volume(value);
        }

        if widgets::transport_button(ui, Icon::Volume, 24.0, theme::TEXT_MUTED).clicked() {
            let muted = if self.player.volume > 0.01 { 0.0 } else { 0.7 };
            self.set_volume(muted);
        }

        ui.add_space(6.0);
        if widgets::transport_button(ui, Icon::Device, 24.0, theme::TEXT_MUTED).clicked() {
            self.show_devices = true;
        }
    }

    // --------------------------------------------------------------- overlays

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut logout = false;
        let mut demo = false;
        let mut copy: Option<String> = None;

        egui::Window::new("Ustawienia")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Konto Spotify")
                        .size(15.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.add_space(4.0);

                let name = self
                    .profile
                    .as_ref()
                    .map(|profile| profile.name())
                    .unwrap_or_else(|| "—".to_string());
                ui.label(
                    RichText::new(format!("Zalogowany jako: {name}"))
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );

                ui.add_space(12.0);
                ui.label(
                    RichText::new("Client ID")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_client_id)
                        .desired_width(f32::INFINITY)
                        .hint_text("Client ID z developer.spotify.com"),
                );

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Redirect URI (dodaj w dashboardzie)")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                let redirect = auth::redirect_uri(self.config.port());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&redirect)
                            .monospace()
                            .size(11.5)
                            .color(theme::GREEN),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Kopiuj").size(11.0).color(theme::TEXT_MUTED),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        copy = Some(redirect.clone());
                    }
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Port")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                ui.add(egui::TextEdit::singleline(&mut self.settings_port).desired_width(90.0));

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if widgets::ghost_button(ui, "Zapisz").clicked() {
                        self.config.client_id = Some(self.settings_client_id.trim().to_string());
                        if let Ok(port) = self.settings_port.trim().parse::<u16>() {
                            if port > 1024 {
                                self.config.port = port;
                            }
                        }
                        self.config.save();
                    }
                    if widgets::ghost_button(ui, "Wyloguj").clicked() {
                        logout = true;
                    }
                    if widgets::ghost_button(ui, "Tryb demo").clicked() {
                        demo = true;
                    }
                });

                ui.add_space(12.0);
                widgets::divider(ui);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Rustify {} — MIT", env!("CARGO_PKG_VERSION")))
                        .size(10.5)
                        .color(theme::TEXT_FAINT),
                );
            });

        self.show_settings = open;
        if let Some(text) = copy {
            ctx.copy_text(text);
        }
        if logout {
            self.logout();
        }
        if demo {
            self.show_settings = false;
            self.start_demo();
        }
    }

    fn devices_window(&mut self, ctx: &egui::Context) {
        if !self.show_devices {
            return;
        }
        let mut open = self.show_devices;
        let mut transfer: Option<String> = None;

        egui::Window::new("Urządzenia Spotify")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .show(ctx, |ui| {
                if self.devices.is_empty() {
                    ui.label(
                        RichText::new(
                            "Brak urządzeń. Otwórz Spotify na telefonie lub komputerze i spróbuj ponownie.",
                        )
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                    );
                }

                for device in &self.devices {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                        widgets::paint_icon(
                            ui.painter(),
                            rect,
                            Icon::Device,
                            if device.is_active {
                                theme::GREEN
                            } else {
                                theme::TEXT_MUTED
                            },
                        );

                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&device.name)
                                    .size(12.5)
                                    .color(theme::TEXT),
                            );
                            ui.label(
                                RichText::new(device.kind_label())
                                    .size(10.5)
                                    .color(theme::TEXT_FAINT),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if device.is_active {
                                ui.label(
                                    RichText::new("aktywne")
                                        .size(10.5)
                                        .color(theme::GREEN),
                                );
                            } else if let Some(id) = &device.id {
                                if widgets::ghost_button(ui, "Przenieś").clicked() {
                                    transfer = Some(id.clone());
                                }
                            }
                        });
                    });
                    widgets::divider(ui);
                }

                ui.add_space(4.0);
                if widgets::ghost_button(ui, "Odśwież listę").clicked() {
                    if let Some(spotify) = self.spotify.clone() {
                        if self.demo {
                            self.devices = demo::devices();
                        } else {
                            self.net.spawn(move |_| match spotify.devices() {
                                Ok(devices) => Some(Event::Devices(devices)),
                                Err(_) => None,
                            });
                        }
                    } else {
                        self.devices = demo::devices();
                    }
                }
            });

        self.show_devices = open;
        if let Some(id) = transfer {
            self.transfer_to(id);
        }
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|toast| toast.age() < 6.0);
        if self.toasts.is_empty() {
            return;
        }

        egui::Area::new(egui::Id::new("rustify-toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-20.0, -104.0))
            .show(ctx, |ui| {
                for toast in &self.toasts {
                    Frame::new()
                        .fill(if toast.error {
                            Color32::from_rgb(0x3a, 0x14, 0x14)
                        } else {
                            theme::SURFACE_2
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if toast.error {
                                theme::DANGER
                            } else {
                                theme::BORDER
                            },
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(320.0);
                            ui.label(RichText::new(&toast.text).size(11.5).color(theme::TEXT));
                        });
                }
            });
    }
}

impl eframe::App for Rustify {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_events();
        self.maybe_poll_playback();

        if !ctx.egui_wants_keyboard_input()
            && ctx.input(|input| input.key_pressed(egui::Key::Space))
        {
            if self.profile.is_some() {
                self.toggle_play();
            }
        }

        let top_frame = Frame::new()
            .fill(theme::BG)
            .inner_margin(Margin::symmetric(18, 12));
        let player_frame = Frame::new()
            .fill(Color32::from_rgb(0x07, 0x07, 0x07))
            .stroke(Stroke::new(1.0, theme::BORDER))
            .inner_margin(Margin::symmetric(16, 8));
        let sidebar_frame = Frame::new()
            .fill(theme::SIDEBAR)
            .inner_margin(Margin::symmetric(10, 12));
        let content_frame = Frame::new()
            .fill(theme::BG)
            .inner_margin(Margin::symmetric(22, 12));

        if self.profile.is_none() {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(theme::BG))
                .show(ui, |ui| self.login_screen(ui));
        } else {
            egui::Panel::top("rustify-top")
                .exact_size(58.0)
                .frame(top_frame)
                .show(ui, |ui| self.top_bar(ui));

            egui::Panel::bottom("rustify-player")
                .exact_size(84.0)
                .frame(player_frame)
                .show(ui, |ui| self.player_bar(ui));

            egui::Panel::left("rustify-sidebar")
                .exact_size(284.0)
                .resizable(false)
                .frame(sidebar_frame)
                .show(ui, |ui| self.sidebar(ui));

            egui::CentralPanel::default()
                .frame(content_frame)
                .show(ui, |ui| self.content(ui));
        }

        self.settings_window(&ctx);
        self.devices_window(&ctx);
        self.toasts(&ctx);

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
