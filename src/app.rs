//! The application: Spotify's layout (global nav, library sidebar, content card,
//! now-playing panel, player bar), event handling and every user action.

use std::collections::{HashMap, HashSet};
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
use crate::state::{
    Home, Library, LibraryFilter, LibrarySort, Nav, Player, Repeat, Search, Toast, View,
};
use crate::ui::theme;
use crate::ui::views::{
    album, artist, home, library, login, now_playing, playlist, profile, search, show,
};
use crate::ui::widgets::{self, Icon};

/// "Zmień nazwę i opis" dialog state.
struct RenameState {
    playlist_id: String,
    name: String,
    description: String,
    /// `true` = public playlist, `false` = only you can see it.
    public: bool,
}

/// What our own Connect device is doing (see `src/audio.rs`).
#[derive(Clone, PartialEq, Eq)]
enum LocalAudio {
    Starting,
    Ready(String),
    Failed(String),
}

const SIDEBAR_WIDTH: f32 = 316.0;
const RIGHT_PANEL_WIDTH: f32 = 320.0;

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
    queue: Vec<Track>,

    player: Player,
    nav: Nav,
    toasts: Vec<Toast>,

    /// Accent colours extracted from cover art (same idea as Spotify's palette).
    palettes: HashMap<String, Color32>,
    pending_palettes: HashSet<String>,

    show_settings: bool,
    show_devices: bool,
    show_right_panel: bool,
    /// Text of the "new playlist" popup in the library header.
    new_playlist_name: String,
    show_new_playlist: bool,
    /// Set when Ctrl+F asks the global search box to take focus.
    focus_search: bool,
    /// Local playback status (`None` = not started, e.g. demo mode).
    local_audio: Option<LocalAudio>,
    /// Line to the audio thread (bitrate, normalisation).
    audio: crate::audio::Handle,
    /// When the window size was last written to `config.json`.
    window_saved_at: Instant,
    /// Open rename dialog, if any.
    rename: Option<RenameState>,
    /// "Szukaj w bibliotece" text.
    library_query: String,
    /// "Szukaj w playliście" text (shared by the playlist pages).
    playlist_filter: String,
    /// "Sortuj według" for the playlist rows.
    playlist_sort: crate::state::PlaylistSort,
    /// Dyskografia na stronie artysty: zakładka i kolejność.
    discography_tab: crate::state::DiscographyTab,
    discography_sort: crate::state::DiscographySort,
    /// Help overlay with the keyboard shortcuts.
    show_shortcuts: bool,
    /// Full-screen "now playing" takeover.
    show_full_player: bool,
    /// "Tekst utworu" panel — LRCLIB lyrics for the current track.
    lyrics: crate::state::LyricsState,
    /// Local file playback (own engine, separate from librespot).
    #[cfg(feature = "local-playback")]
    files_audio: Option<crate::local_audio::LocalAudio>,
    /// "Dodaj folder" text in the settings.
    local_folder_input: String,
    /// Live search: query we last asked for, and when the user stopped typing.
    search_last_typed: Option<Instant>,
    search_pending: String,
    settings_client_id: String,
    settings_port: String,
    top_search: String,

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
            queue: Vec::new(),
            player: Player::default(),
            nav: Nav::default(),
            toasts: Vec::new(),
            palettes: HashMap::new(),
            pending_palettes: HashSet::new(),
            show_settings: false,
            show_devices: false,
            show_right_panel: true,
            new_playlist_name: String::new(),
            show_new_playlist: false,
            focus_search: false,
            local_audio: None,
            audio: crate::audio::Handle::default(),
            window_saved_at: Instant::now(),
            rename: None,
            library_query: String::new(),
            playlist_filter: String::new(),
            playlist_sort: crate::state::PlaylistSort::default(),
            discography_tab: crate::state::DiscographyTab::default(),
            discography_sort: crate::state::DiscographySort::default(),
            show_shortcuts: false,
            show_full_player: false,
            lyrics: crate::state::LyricsState::default(),
            #[cfg(feature = "local-playback")]
            files_audio: None,
            local_folder_input: String::new(),
            search_last_typed: None,
            search_pending: String::new(),
            settings_client_id: config.client_id().unwrap_or_default(),
            settings_port: config.port().to_string(),
            top_search: String::new(),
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

        if app.config.local_folders.is_empty() {
            app.config.local_folders = crate::local::default_folders();
        }
        app.rescan_local();

        // Spotify opens where you left off; so do we.
        if !demo_mode {
            if let Some(key) = app.config.last_view.clone() {
                app.nav.start_at(View::from_key(&key));
            }
        }

        app
    }

    /// Remember the current screen in `config.json` (cheap, only on navigation).
    fn remember_view(&mut self) {
        if self.demo {
            return;
        }
        let key = self.nav.current().key();
        if self.config.last_view.as_deref() != Some(key.as_str()) {
            self.config.last_view = Some(key);
            self.config.save();
        }
    }

    /// Keep the window size across restarts, at most every two seconds.
    fn remember_window(&mut self, ctx: &egui::Context) {
        let Some(rect) = ctx.input(|input| input.viewport().inner_rect) else {
            return;
        };
        let size = [rect.width(), rect.height()];
        if size[0] < 320.0 || size[1] < 240.0 {
            return;
        }
        let changed = match self.config.window {
            Some(saved) => (saved[0] - size[0]).abs() > 8.0 || (saved[1] - size[1]).abs() > 8.0,
            None => true,
        };
        if !changed
            || (self.config.window.is_some()
                && self.window_saved_at.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.config.window = Some(size);
        self.window_saved_at = Instant::now();
        self.config.save();
    }

    // ------------------------------------------------------------- lifecycle

    fn connect(&mut self, client_id: String, token: crate::spotify::auth::StoredToken) {
        match Spotify::new(client_id, token, config::token_path()) {
            Ok(spotify) => {
                spotify.set_offline(self.config.offline);
                self.spotify = Some(Arc::new(spotify));
                self.profile = None;
                self.start_local_audio();
                self.refresh_all();
            }
            Err(error) => self.toast(error.to_string(), true),
        }
    }

    /// Boot our own Spotify Connect device (librespot).
    fn start_local_audio(&mut self) {
        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.local_audio = Some(LocalAudio::Starting);
        self.audio = crate::audio::spawn(spotify, self.net.clone(), self.audio_quality());
    }

    fn audio_quality(&self) -> crate::audio::Quality {
        crate::audio::Quality {
            bitrate: self.config.bitrate,
            normalise: self.config.normalise,
            gapless: self.config.gapless,
        }
    }

    /// The device our play commands should target: the active device if there is
    /// one, otherwise our own Connect device (so "play" just works, like Spotify).
    fn preferred_device_id(&self) -> Option<String> {
        if self.player.has_device && self.player.device.is_some() {
            return None;
        }
        self.local_device_id()
    }

    fn local_device_id(&self) -> Option<String> {
        self.devices
            .iter()
            .find(|device| device.name == crate::audio::DEVICE_NAME)
            .and_then(|device| device.id.clone())
    }

    /// Move playback onto our own Connect device ("play here").
    fn transfer_to_self(&mut self) {
        if self.demo {
            self.toast("Tryb demo: odtwarzanie lokalne jest wyłączone.", true);
            return;
        }
        match self.local_device_id() {
            Some(id) => self.transfer_to(id),
            None => self.toast(
                "Urządzenie „Rustify” jeszcze się nie pojawiło na liście — spróbuj za chwilę.",
                true,
            ),
        }
    }

    fn local_audio_ready(&self) -> bool {
        matches!(self.local_audio, Some(LocalAudio::Ready(_)))
    }

    fn refresh_all(&mut self) {
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.library.loading_playlists = true;
        self.library.loading_liked = true;
        self.library.loading_albums = true;
        self.library.loading_artists = true;
        self.library.loading_shows = true;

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
        self.net.spawn(move |_| match job.top_artists(8) {
            Ok(artists) => Some(Event::TopArtists(artists)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.top_tracks(10) {
            Ok(tracks) => Some(Event::TopTracks(tracks)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.saved_episodes() {
            Ok(ids) => Some(Event::SavedEpisodes(ids)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.saved_albums() {
            Ok(albums) => Some(Event::SavedAlbums(albums)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.followed_artists() {
            Ok(artists) => Some(Event::FollowedArtists(artists)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.new_releases() {
            Ok(albums) => Some(Event::NewReleases(albums)),
            Err(_) => None,
        });

        let job = spotify.clone();
        self.net.spawn(move |_| match job.shows() {
            Ok(shows) => Some(Event::Shows(shows)),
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

        let job = spotify;
        self.net.spawn(move |_| match job.queue() {
            Ok(state) => Some(Event::Queue(state.queue)),
            Err(_) => None,
        });
    }

    fn start_demo(&mut self) {
        self.demo = true;
        self.login.waiting = false;
        self.spotify = None;
        self.profile = Some(demo::profile());
        self.library.playlists = demo::playlists();
        self.library.loading_playlists = false;
        self.library.loading_liked = false;
        self.library.loading_albums = false;
        self.library.loading_artists = false;
        self.library.liked = Some(demo::liked_songs());
        self.library.albums = demo::saved_albums();
        self.library.artists = demo::artists();
        self.library.shows = demo::shows();
        self.library.followed_ids = demo::artists()
            .into_iter()
            .filter_map(|artist| artist.id)
            .collect();
        self.library.saved_album_ids = demo::saved_albums()
            .into_iter()
            .filter_map(|album| album.id)
            .collect();
        self.library.followed_show_ids = demo::shows()
            .into_iter()
            .filter_map(|show| show.id)
            .collect();
        self.library.saved_episode_ids = demo::shows()
            .into_iter()
            .flat_map(|show| show.episodes_list())
            .filter_map(|episode| episode.id)
            .take(2)
            .collect();
        for show in demo::shows() {
            if let Some(id) = show.id.clone() {
                self.library.show_details.insert(id, show);
            }
        }
        self.home.recent = demo::recently_played();
        self.home.top_tracks = demo::recently_played().into_iter().take(5).collect();
        self.home.top_artists = demo::artists().into_iter().take(4).collect();
        self.home.new_releases = demo::saved_albums();
        self.home.loaded = true;
        self.devices = demo::devices();
        self.player.apply(Some(demo::now_playing()));
        self.queue = demo::recently_played().into_iter().skip(1).collect();
        self.demo_queue = demo::liked_songs();
        self.demo_index = 0;

        for summary in demo::playlists() {
            if let Some(detail) = demo::playlist(&summary.id) {
                self.library.details.insert(summary.id.clone(), detail);
            }
        }

        for album in demo::albums() {
            if let Some(id) = album.id.clone() {
                self.library.album_details.insert(id, album);
            }
        }

        for artist in demo::artists() {
            if let Some(id) = artist.id.clone() {
                self.library
                    .artist_top_tracks
                    .insert(id.clone(), demo::artist_top_tracks(&id));
                self.library
                    .artist_albums
                    .insert(id.clone(), demo::artist_albums(&id));
                self.library.artist_details.insert(id, artist);
            }
        }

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
        self.queue.clear();
        self.palettes.clear();
        self.pending_palettes.clear();
        self.nav = Nav::default();
        self.login.waiting = false;
        self.login.error = None;
        self.login.message = None;
        self.auth_url = None;
        self.show_settings = false;
        self.local_audio = None;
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
                Event::Album(album) => {
                    if let Some(id) = album.id.clone() {
                        self.library.album_details.insert(id, *album);
                    }
                }
                Event::Artist(artist) => {
                    if let Some(id) = artist.id.clone() {
                        self.library.artist_details.insert(id, *artist);
                    }
                }
                Event::ArtistTopTracks(id, tracks) => {
                    self.library.artist_top_tracks.insert(id, tracks);
                }
                Event::ArtistAlbums(id, albums) => {
                    self.library.artist_albums.insert(id, albums);
                }
                Event::SavedAlbums(albums) => {
                    self.library.saved_album_ids =
                        albums.iter().filter_map(|album| album.id.clone()).collect();
                    self.library.albums = albums;
                    self.library.loading_albums = false;
                }
                Event::FollowedArtists(artists) => {
                    self.library.followed_ids = artists
                        .iter()
                        .filter_map(|artist| artist.id.clone())
                        .collect();
                    self.library.artists = artists;
                    self.library.loading_artists = false;
                }
                Event::NewReleases(albums) => self.home.new_releases = albums,
                Event::Shows(shows) => {
                    self.library.followed_show_ids =
                        shows.iter().filter_map(|show| show.id.clone()).collect();
                    self.library.shows = shows;
                    self.library.loading_shows = false;
                }
                Event::Lyrics(track_id, result) => {
                    // Ignore answers for a track we already skipped past.
                    if self.lyrics.track_id.as_deref() == Some(track_id.as_str()) {
                        self.lyrics.loading = false;
                        match result {
                            Ok(lyrics) => {
                                self.lyrics.data = Some(lyrics);
                                self.lyrics.error = None;
                            }
                            Err(error) => {
                                self.lyrics.data = None;
                                self.lyrics.error = Some(error);
                            }
                        }
                    }
                }
                Event::LocalTracks(tracks) => {
                    self.library.local_scanning = false;
                    if !tracks.is_empty() || self.library.local_tracks.is_empty() {
                        self.library.local_tracks = tracks;
                    }
                }
                Event::TopTracks(tracks) => self.home.top_tracks = tracks,
                Event::TopArtists(artists) => self.home.top_artists = artists,
                Event::SavedEpisodes(episodes) => {
                    self.library.saved_episode_ids = episodes
                        .iter()
                        .filter_map(|episode| episode.id.clone())
                        .collect();
                    self.library.saved_episodes = episodes;
                }
                Event::Show(item) => {
                    if let Some(id) = item.id.clone() {
                        self.library.show_details.insert(id, *item);
                    }
                }
                Event::PlaylistCreated(playlist) => {
                    let id = playlist.id.clone();
                    let name = playlist.name.clone();
                    self.library.playlists.insert(0, *playlist);
                    self.navigate(View::Playlist(id));
                    self.toast(format!("Utworzono playlistę „{name}”."), false);
                }
                Event::Queue(tracks) => self.queue = tracks,
                Event::Palette(url, color) => {
                    self.pending_palettes.remove(&url);
                    self.palettes.insert(url, color);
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
                Event::LocalDevice(Ok(name)) => {
                    self.local_audio = Some(LocalAudio::Ready(name.clone()));
                    self.toast(
                        format!("{name} jest teraz urządzeniem Spotify — możesz grać tutaj."),
                        false,
                    );
                    // The device list now has a new entry; refresh it.
                    if let Some(spotify) = self.spotify.clone() {
                        self.net.spawn(move |_| match spotify.devices() {
                            Ok(devices) => Some(Event::Devices(devices)),
                            Err(_) => None,
                        });
                    }
                }
                Event::LocalDevice(Err(message)) => {
                    let first_time = !matches!(self.local_audio, Some(LocalAudio::Failed(_)));
                    self.local_audio = Some(LocalAudio::Failed(message.clone()));
                    if first_time {
                        self.toast(format!("Lokalne odtwarzanie: {message}"), true);
                    }
                }
                Event::Playback(state) => self.player.apply(state),
                Event::Devices(devices) => self.devices = devices,
                Event::Done(message) => self.toast(message, false),
                Event::Error(message) => self.toast(message, true),
            }
        }
    }

    /// Spotify searches while you type; so do we — with a 350 ms debounce so a
    /// real account does not get rate-limited.
    fn pump_live_search(&mut self) {
        let Some(typed_at) = self.search_last_typed else {
            return;
        };
        if typed_at.elapsed() < Duration::from_millis(350) {
            return;
        }

        let pending = self.search_pending.trim().to_string();
        self.search_last_typed = None;

        if pending.is_empty() || pending == self.search.submitted {
            return;
        }
        self.submit_search(pending);
    }

    /// The shortcuts a Spotify user reaches for without thinking.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.profile.is_none() {
            return;
        }

        // Esc closes overlays even while a text field has focus.
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.show_settings = false;
            self.show_devices = false;
            self.show_shortcuts = false;
            self.show_full_player = false;
        }

        // Ctrl+/ or F1 — the shortcut cheat sheet, like Spotify's.
        let shortcut_help = ctx.input(|input| {
            input.key_pressed(egui::Key::F1)
                || (input.key_pressed(egui::Key::Slash)
                    && (input.modifiers.command || input.modifiers.shift))
        });
        if shortcut_help {
            self.show_shortcuts = !self.show_shortcuts;
        }

        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::F)) {
            self.focus_search = true;
            self.navigate(View::Search);
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let (space, left, right, command, up, down) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::Space),
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
                input.modifiers.command,
                input.key_pressed(egui::Key::ArrowUp),
                input.key_pressed(egui::Key::ArrowDown),
            )
        });

        // Ctrl + ↑ / ↓ — volume, like Spotify.
        if command && (up || down) {
            let step = if up { 0.05 } else { -0.05 };
            let volume = (self.player.volume + step).clamp(0.0, 1.0);
            self.set_volume(volume);
        }

        if space {
            self.toggle_play();
        }

        if command && right {
            self.next_track();
        } else if command && left {
            self.previous_track();
        } else if left {
            let position = self.player.position_ms().saturating_sub(5_000);
            self.seek_to(position);
        } else if right {
            let position = self.player.position_ms().saturating_add(5_000);
            self.seek_to(position);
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
        let job = spotify.clone();
        self.net.spawn(move |_| match job.playback() {
            Ok(state) => Some(Event::Playback(state)),
            Err(_) => None,
        });
        self.net.spawn(move |_| match spotify.queue() {
            Ok(state) => Some(Event::Queue(state.queue)),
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
        let playlist_changed = self.nav.current() != view
            && matches!(view, View::Playlist(_) | View::Liked)
            && !matches!(self.nav.current(), View::Playlist(_) | View::Liked);
        if playlist_changed {
            self.playlist_filter.clear();
            self.playlist_sort = crate::state::PlaylistSort::default();
        }
        let artist_changed =
            !matches!(self.nav.current(), View::Artist(_)) && matches!(view, View::Artist(_));
        if artist_changed {
            self.discography_tab = crate::state::DiscographyTab::default();
            self.discography_sort = crate::state::DiscographySort::default();
        }
        self.nav.open(view);
        self.load_current_view();
        self.remember_view();
    }

    fn load_current_view(&mut self) {
        match self.nav.current() {
            View::Playlist(id) => self.ensure_playlist(&id),
            View::Album(id) => {
                self.ensure_album(&id);
                // Also load the artist so "Więcej od …" has something to show.
                let artist_id = self
                    .library
                    .album(&id)
                    .and_then(|album| album.artists.first())
                    .and_then(|artist| artist.id.clone());
                if let Some(artist_id) = artist_id {
                    self.ensure_artist(&artist_id);
                }
            }
            View::Artist(id) => self.ensure_artist(&id),
            View::Show(id) => self.ensure_show(&id),
            _ => {}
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

    fn ensure_album(&mut self, id: &str) {
        if id.is_empty() || self.library.album_details.contains_key(id) {
            return;
        }
        if self.demo {
            if let Some(album) = demo::album(id) {
                self.library.album_details.insert(id.to_string(), album);
            }
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let wanted = id.to_string();
        self.net.spawn(move |_| match spotify.album(&wanted) {
            Ok(album) => Some(Event::Album(Box::new(album))),
            Err(error) => Some(Event::Error(error.to_string())),
        });
    }

    fn ensure_artist(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if self.demo {
            if let Some(artist) = demo::artist(id) {
                self.library
                    .artist_top_tracks
                    .insert(id.to_string(), demo::artist_top_tracks(id));
                self.library
                    .artist_albums
                    .insert(id.to_string(), demo::artist_albums(id));
                self.library.artist_details.insert(id.to_string(), artist);
            }
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };

        if !self.library.artist_details.contains_key(id) {
            let wanted = id.to_string();
            let job = spotify.clone();
            self.net.spawn(move |_| match job.artist(&wanted) {
                Ok(artist) => Some(Event::Artist(Box::new(artist))),
                Err(error) => Some(Event::Error(error.to_string())),
            });
        }

        if !self.library.artist_top_tracks.contains_key(id) {
            let wanted = id.to_string();
            let job = spotify.clone();
            self.net
                .spawn(move |_| match job.artist_top_tracks(&wanted) {
                    Ok(tracks) => Some(Event::ArtistTopTracks(wanted, tracks)),
                    Err(_) => None,
                });
        }

        if !self.library.artist_albums.contains_key(id) {
            let wanted = id.to_string();
            self.net
                .spawn(move |_| match spotify.artist_albums(&wanted) {
                    Ok(albums) => Some(Event::ArtistAlbums(wanted, albums)),
                    Err(_) => None,
                });
        }
    }

    /// Re-fetch the followed podcasts (the sidebar list).
    fn refresh_shows(&mut self) {
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.library.loading_shows = true;
        self.net.spawn(move |_| match spotify.shows() {
            Ok(shows) => Some(Event::Shows(shows)),
            Err(_) => None,
        });
    }

    fn ensure_show(&mut self, id: &str) {
        if id.is_empty() || self.library.show_details.contains_key(id) {
            return;
        }
        if self.demo {
            if let Some(item) = demo::show(id) {
                self.library.show_details.insert(id.to_string(), item);
            }
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let wanted = id.to_string();
        self.net.spawn(move |_| match spotify.show(&wanted) {
            Ok(item) => Some(Event::Show(Box::new(item))),
            Err(error) => Some(Event::Error(error.to_string())),
        });
    }

    fn open_show(&mut self, id: String) {
        if id.is_empty() {
            return;
        }
        self.navigate(View::Show(id));
    }

    fn open_album(&mut self, id: String) {
        if id.is_empty() {
            return;
        }
        self.navigate(View::Album(id));
    }

    fn open_artist(&mut self, id: String) {
        if id.is_empty() {
            return;
        }
        self.navigate(View::Artist(id));
    }

    /// The accent colour behind a hero header, extracted from the cover.
    fn hero_color(&mut self, art: Option<String>, seed: &str) -> Color32 {
        let Some(url) = art else {
            return crate::palette::fallback(seed);
        };
        if let Some(color) = self.palettes.get(&url) {
            return *color;
        }
        if self.demo || self.pending_palettes.contains(&url) {
            return crate::palette::fallback(seed);
        }

        self.pending_palettes.insert(url.clone());
        let job_url = url.clone();
        self.net.spawn(move |_| {
            let http = crate::spotify::client::build_http().ok()?;
            let bytes = http.get(&job_url).send().ok()?.bytes().ok()?;
            let color = crate::palette::dominant(&bytes)?;
            Some(Event::Palette(job_url, color))
        });

        crate::palette::fallback(seed)
    }

    fn toggle_play(&mut self) {
        if self.is_local_track() {
            let playing = self.player.is_playing;
            self.player.is_playing = !playing;
            #[cfg(feature = "local-playback")]
            if let Some(audio) = self.files_audio.as_ref() {
                if playing {
                    audio.pause();
                } else {
                    audio.play();
                }
            }
            return;
        }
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
        if self.is_local_track() {
            self.local_step(1);
            return;
        }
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
        if self.is_local_track() {
            self.local_step(-1);
            return;
        }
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

    /// Step through the local files we started from (`delta` is +1 or -1).
    fn local_step(&mut self, delta: isize) {
        if self.demo_queue.is_empty() {
            return;
        }
        let length = self.demo_queue.len() as isize;
        let next = (self.demo_index as isize + delta).rem_euclid(length) as usize;
        self.demo_index = next;
        if let Some(track) = self.demo_queue.get(next).cloned() {
            self.play_track(track);
        }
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

    /// Scan the configured folders for "Utwory lokalne" in the background.
    /// Switch "tryb offline" on/off; the client stops (or resumes) talking to Spotify.
    fn toggle_offline(&mut self, offline: bool) {
        self.config.offline = offline;
        self.config.save();
        if let Some(spotify) = self.spotify.as_ref() {
            spotify.set_offline(offline);
        }
        if offline {
            self.toast("Tryb offline — pokazuję ostatnio pobrane dane.", false);
        } else {
            self.toast("Jesteś z powrotem online.", false);
            self.refresh_all();
        }
    }

    fn rescan_local(&mut self) {
        self.library.local_scanning = true;
        let folders = self.config.local_folders.clone();
        self.net
            .spawn(move |_| Some(Event::LocalTracks(crate::local::scan(&folders))));
    }

    /// True while the track in the player is a file from the user's disk.
    fn is_local_track(&self) -> bool {
        self.player
            .track
            .as_ref()
            .and_then(|track| track.id.as_deref())
            .is_some_and(crate::local::is_local_id)
    }

    /// Give the local engine the file and make it the current track.
    fn start_local(&mut self, track: &Track) {
        self.player.duration_ms = track.duration_ms;
        self.player.track = Some(track.clone());
        self.player.is_playing = true;
        self.player.set_position(0);

        // Spotify must not keep playing over the file we are about to start.
        if !self.demo {
            if let Some(spotify) = self.spotify.clone() {
                self.run_action(move || spotify.pause());
            }
        }

        #[cfg(feature = "local-playback")]
        {
            if self.files_audio.is_none() {
                match crate::local_audio::LocalAudio::start() {
                    Some(audio) => self.files_audio = Some(audio),
                    None => {
                        self.toast("Brak urządzenia audio dla utworów lokalnych.", true);
                        self.player.is_playing = false;
                        return;
                    }
                }
            }
            if let (Some(audio), Some(path)) =
                (self.files_audio.as_ref(), crate::local::path_of(track))
            {
                audio.set_volume(self.player.volume);
                audio.load(path, 0.0);
            }
        }
        #[cfg(not(feature = "local-playback"))]
        {
            self.toast(
                "Ta kompilacja nie ma lokalnego odtwarzania (--no-default-features).",
                true,
            );
            self.player.is_playing = false;
        }
    }

    /// Follow the local engine: position, duration and play/pause state.
    fn poll_local(&mut self) {
        #[cfg(feature = "local-playback")]
        {
            if !self.is_local_track() {
                return;
            }
            let Some(audio) = self.files_audio.as_ref() else {
                return;
            };
            let status = audio.status();
            if status.duration > 0.0 {
                self.player.duration_ms = (status.duration * 1000.0).round() as u64;
            }
            if self.player.scrubbing.is_none() {
                self.player
                    .set_position((status.position * 1000.0).round() as u64);
            }
            if status.loaded.is_some() {
                self.player.is_playing = status.playing;
            }
        }
    }

    /// Make sure the lyrics panel has an answer for the track that is playing.
    fn ensure_lyrics(&mut self) {
        if !self.lyrics.visible {
            return;
        }
        let Some(track) = self.player.track.clone() else {
            return;
        };
        let Some(track_id) = track.id.clone().filter(|id| !id.is_empty()) else {
            return;
        };
        if self.lyrics.track_id.as_deref() == Some(track_id.as_str()) {
            return;
        }

        self.lyrics.track_id = Some(track_id.clone());
        self.lyrics.data = None;
        self.lyrics.error = None;
        self.lyrics.loading = true;

        if self.demo {
            // The demo has no internet on purpose; say so instead of hanging.
            self.lyrics.loading = false;
            self.lyrics.error = Some("W trybie demo teksty są wyłączone.".to_string());
            return;
        }

        let artist = track.artists_line();
        let title = track.name.clone();
        let album = track.album.as_ref().map(|album| album.name.clone());
        let duration = if self.player.duration_ms > 0 {
            Some(self.player.duration_ms as f64 / 1000.0)
        } else {
            Some(track.duration_ms as f64 / 1000.0).filter(|seconds| *seconds > 0.0)
        };

        self.net.spawn(move |_| {
            let result = crate::lyrics::fetch(&artist, &title, album.as_deref(), duration);
            Some(Event::Lyrics(track_id, result))
        });
    }

    fn seek_to(&mut self, position_ms: u64) {
        self.player.set_position(position_ms);
        if self.is_local_track() {
            #[cfg(feature = "local-playback")]
            if let Some(audio) = self.files_audio.as_ref() {
                audio.seek(position_ms as f64 / 1000.0);
            }
            return;
        }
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

        #[cfg(feature = "local-playback")]
        if let Some(audio) = self.files_audio.as_ref() {
            audio.set_volume(self.player.volume);
        }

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
        if id == "liked" {
            self.play_liked();
            return;
        }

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

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let uri = format!("spotify:playlist:{id}");
        let offset = offset.map(|value| value as u32);
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_context(&uri, offset, device.as_deref()));
    }

    fn play_album(&mut self, id: &str, offset: Option<usize>) {
        if let Some(album) = self.library.album(id) {
            let tracks = album.track_list();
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

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let uri = format!("spotify:album:{id}");
        let offset = offset.map(|value| value as u32);
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_context(&uri, offset, device.as_deref()));
    }

    fn play_artist_top(&mut self, id: &str) {
        let mut uris: Vec<String> = self
            .library
            .artist_top_tracks
            .get(id)
            .map(|tracks| {
                tracks
                    .iter()
                    .map(|track| track.uri.clone())
                    .filter(|uri| !uri.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        if uris.is_empty() {
            if let Some(tracks) = self.library.artist_top_tracks.get(id) {
                if let Some(first) = tracks.first().cloned() {
                    self.player.duration_ms = first.duration_ms;
                    self.player.track = Some(first);
                    self.player.is_playing = true;
                    self.player.set_position(0);
                }
            }
            return;
        }

        if let Some(tracks) = self.library.artist_top_tracks.get(id) {
            self.demo_queue = tracks.clone();
            self.demo_index = 0;
            if let Some(first) = tracks.first().cloned() {
                self.player.duration_ms = first.duration_ms;
                self.player.track = Some(first);
                self.player.is_playing = true;
                self.player.set_position(0);
            }
        }

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        uris.truncate(20);
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_uris(&uris, None, None, device.as_deref()));
    }

    fn play_track(&mut self, track: Track) {
        if track.id.as_deref().is_some_and(crate::local::is_local_id) {
            self.demo_index = self
                .demo_queue
                .iter()
                .position(|item| item.id == track.id)
                .unwrap_or(0);
            self.start_local(&track);
            return;
        }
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
        let position_ms = None;
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_uris(&[uri], None, position_ms, device.as_deref()));
    }

    /// "Odtwórz od początku" — ignore the resume point.
    fn play_episode_from_start(&mut self, mut episode: crate::spotify::models::Episode) {
        episode.resume_point = None;
        self.play_episode(episode);
    }

    fn play_episode(&mut self, episode: crate::spotify::models::Episode) {
        if self.demo {
            self.toast("Tryb demo — odcinki są tylko do oglądania.", false);
            return;
        }
        let uri = episode.uri.clone();
        if uri.is_empty() {
            return;
        }
        // Podcasts resume where you left off — same as the real client.
        let position_ms = Some(episode.start_position_ms());
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_uris(&[uri], None, position_ms, device.as_deref()));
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
        let device = self.preferred_device_id();
        self.run_action(move || spotify.play_uris(&uris, None, None, device.as_deref()));
    }

    fn toggle_like_track(&mut self, track: &Track) {
        let Some(id) = track.id.clone() else {
            return;
        };
        let now_saved = !self.library.is_track_liked(&id);

        match self.library.liked.as_mut() {
            Some(liked) => {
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
            None => {
                if now_saved {
                    self.library.liked = Some(vec![track.clone()]);
                }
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

    fn toggle_follow_artist(&mut self, artist_id: String) {
        if artist_id.is_empty() {
            return;
        }
        let follow = !self.library.is_artist_followed(&artist_id);
        if follow {
            self.library.followed_ids.insert(artist_id.clone());
            if let Some(artist) = self.library.artist_details.get(&artist_id).cloned() {
                if !self
                    .library
                    .artists
                    .iter()
                    .any(|item| item.id.as_deref() == Some(artist_id.as_str()))
                {
                    self.library.artists.insert(0, artist);
                }
            }
            self.toast("Obserwujesz artystę.", false);
        } else {
            self.library.followed_ids.remove(&artist_id);
            self.library
                .artists
                .retain(|item| item.id.as_deref() != Some(artist_id.as_str()));
            self.toast("Przestałeś obserwować artystę.", false);
        }

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.set_follow(&artist_id, follow));
    }

    /// Follow / unfollow a podcast — the button state is optimistic.
    fn toggle_follow_show(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        let followed = !self.library.is_show_followed(id);
        if followed {
            self.library.followed_show_ids.insert(id.to_string());
        } else {
            self.library.followed_show_ids.remove(id);
            self.library
                .shows
                .retain(|show| show.id.as_deref() != Some(id));
        }

        if self.demo {
            self.toast(
                if followed {
                    "Obserwujesz podcast (tryb demo)."
                } else {
                    "Przestałeś obserwować podcast (tryb demo)."
                },
                false,
            );
            return;
        }
        if followed {
            self.refresh_shows();
        }

        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let id = id.to_string();
        self.net
            .spawn(move |_| match spotify.set_show_followed(&id, followed) {
                Ok(()) => Some(Event::Done(if followed {
                    "Obserwujesz podcast".to_string()
                } else {
                    "Przestałeś obserwować podcast".to_string()
                })),
                Err(error) => Some(Event::Error(error.to_string())),
            });
    }

    /// Save / remove a single episode from the library.
    fn toggle_save_episode(&mut self, episode: crate::spotify::models::Episode) {
        let Some(id) = episode.id.clone() else {
            return;
        };
        let saved = !self.library.is_episode_saved(&id);
        if saved {
            self.library.saved_episode_ids.insert(id.clone());
        } else {
            self.library.saved_episode_ids.remove(&id);
        }

        if self.demo {
            self.toast(
                if saved {
                    "Zapisano odcinek (tryb demo)."
                } else {
                    "Usunięto odcinek z biblioteki (tryb demo)."
                },
                false,
            );
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.net
            .spawn(move |_| match spotify.set_episode_saved(&id, saved) {
                Ok(()) => Some(Event::Done(if saved {
                    "Zapisano odcinek w bibliotece".to_string()
                } else {
                    "Usunięto odcinek z biblioteki".to_string()
                })),
                Err(error) => Some(Event::Error(error.to_string())),
            });
    }

    fn toggle_album_saved(&mut self, album_id: String) {
        if album_id.is_empty() {
            return;
        }
        let saved = !self.library.is_album_saved(&album_id);
        if saved {
            self.library.saved_album_ids.insert(album_id.clone());
            if let Some(album) = self.library.album_details.get(&album_id).cloned() {
                if !self
                    .library
                    .albums
                    .iter()
                    .any(|item| item.id.as_deref() == Some(album_id.as_str()))
                {
                    self.library.albums.insert(0, album);
                }
            }
            self.toast("Dodano album do biblioteki.", false);
        } else {
            self.library.saved_album_ids.remove(&album_id);
            self.library
                .albums
                .retain(|item| item.id.as_deref() != Some(album_id.as_str()));
            self.toast("Usunięto album z biblioteki.", false);
        }

        if self.demo {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.set_album_saved(&album_id, saved));
    }

    fn create_playlist(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }

        if self.demo {
            self.toast("Tryb demo — playlist nie da się utworzyć.", false);
            return;
        }

        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let Some(user_id) = self.profile.as_ref().map(|profile| profile.id.clone()) else {
            return;
        };

        self.net.spawn(
            move |_| match spotify.create_playlist(&user_id, &name, false) {
                Ok(playlist) => Some(Event::PlaylistCreated(Box::new(playlist))),
                Err(error) => Some(Event::Error(error.to_string())),
            },
        );
    }

    fn add_to_queue(&mut self, track: &Track) {
        if self.demo {
            self.queue.push(track.clone());
            self.toast("Dodano do kolejki.", false);
            return;
        }
        let uri = track.uri.clone();
        if uri.is_empty() {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        self.run_action(move || spotify.add_to_queue(&uri));
        self.toast("Dodano do kolejki.", false);
    }

    fn submit_search(&mut self, query: String) {
        if query.trim().is_empty() {
            return;
        }
        self.search.query = query.clone();
        self.search.submitted = query.clone();
        self.top_search = query.clone();

        // Remember the query for "Ostatnie wyszukiwania" (max 8, newest first).
        self.config.recent_searches.retain(|item| item != &query);
        self.config.recent_searches.insert(0, query.clone());
        self.config.recent_searches.truncate(8);
        self.config.save();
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

    fn set_library_filter(&mut self, filter: LibraryFilter) {
        self.library.filter = filter;

        if self.demo || self.spotify.is_none() {
            return;
        }

        let Some(spotify) = self.spotify.clone() else {
            return;
        };

        match filter {
            LibraryFilter::Albums => {
                if self.library.albums.is_empty() && !self.library.loading_albums {
                    self.library.loading_albums = true;
                    self.net.spawn(move |_| match spotify.saved_albums() {
                        Ok(albums) => Some(Event::SavedAlbums(albums)),
                        Err(_) => None,
                    });
                }
            }
            LibraryFilter::Artists => {
                if self.library.artists.is_empty() && !self.library.loading_artists {
                    self.library.loading_artists = true;
                    self.net.spawn(move |_| match spotify.followed_artists() {
                        Ok(artists) => Some(Event::FollowedArtists(artists)),
                        Err(_) => None,
                    });
                }
            }
            LibraryFilter::Podcasts => {
                if self.library.shows.is_empty() && !self.library.loading_shows {
                    self.library.loading_shows = true;
                    self.net.spawn(move |_| match spotify.shows() {
                        Ok(shows) => Some(Event::Shows(shows)),
                        Err(_) => None,
                    });
                }
            }
            LibraryFilter::Local => {}
            LibraryFilter::Playlists => {}
        }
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
        ui.horizontal_centered(|ui| {
            let back_color = if self.nav.can_back() {
                theme::TEXT
            } else {
                theme::TEXT_FAINT
            };
            if widgets::icon_button(ui, Icon::Back, 30.0, back_color, "Wstecz").clicked() {
                if self.nav.back() {
                    self.load_current_view();
                    self.remember_view();
                }
            }
            let forward_color = if self.nav.can_forward() {
                theme::TEXT
            } else {
                theme::TEXT_FAINT
            };
            if widgets::icon_button(ui, Icon::Forward, 30.0, forward_color, "Dalej").clicked() {
                if self.nav.forward() {
                    self.load_current_view();
                    self.remember_view();
                }
            }

            ui.add_space(8.0);

            if self.config.offline {
                let badge = egui::Frame::new()
                    .fill(theme::SURFACE_2)
                    .corner_radius(CornerRadius::same(99))
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Tryb offline")
                                .size(11.5)
                                .strong()
                                .color(theme::WARN),
                        );
                    })
                    .response;
                if badge
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Kliknij, aby wrócić do trybu online")
                    .clicked()
                {
                    self.toggle_offline(false);
                }
                ui.add_space(6.0);
            }

            // --- global search box (like Spotify's) ------------------------
            if self.profile.is_some() {
                let width = (ui.available_width() * 0.42).clamp(220.0, 420.0);
                egui::Frame::new()
                    .fill(theme::SURFACE_2)
                    .corner_radius(CornerRadius::same(99))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) = ui
                                .allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            widgets::paint_icon(
                                ui.painter(),
                                icon_rect,
                                Icon::Search,
                                theme::TEXT_MUTED,
                            );
                            ui.add_space(4.0);
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut self.top_search)
                                    .frame(egui::Frame::NONE)
                                    .hint_text(
                                        RichText::new("Co chcesz odtworzyć?")
                                            .size(13.0)
                                            .color(theme::TEXT_FAINT),
                                    )
                                    .desired_width(width - 60.0),
                            );
                            if self.focus_search {
                                response.request_focus();
                                self.focus_search = false;
                            }

                            if response.changed() {
                                self.search_pending = self.top_search.trim().to_string();
                                self.search_last_typed = Some(Instant::now());
                            }

                            if response.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                            {
                                let query = self.top_search.clone();
                                if !query.trim().is_empty() {
                                    self.submit_search(query);
                                }
                            }
                        });
                    });
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let name = self
                    .profile
                    .as_ref()
                    .map(|profile| profile.name())
                    .unwrap_or_default();
                let art = self.profile.as_ref().and_then(|profile| profile.art());
                let response = widgets::avatar(ui, art.as_deref(), 30.0, &name);
                let response = response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(&name);
                let _ = egui::Popup::menu(&response).show(|ui| {
                    if ui.button("Profil").clicked() {
                        self.navigate(View::Profile);
                        ui.close();
                    }
                    if ui.button("Ustawienia").clicked() {
                        self.show_settings = true;
                        ui.close();
                    }
                    if ui.button("Skróty klawiszowe").clicked() {
                        self.show_shortcuts = true;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Wyloguj").clicked() {
                        self.logout();
                        ui.close();
                    }
                });

                ui.add_space(4.0);

                if self.demo {
                    ui.label(
                        RichText::new("TRYB DEMO")
                            .size(10.0)
                            .strong()
                            .color(theme::GREEN),
                    );
                    ui.add_space(4.0);
                }

                let button = egui::Button::new(
                    RichText::new(
                        self.player
                            .device
                            .as_ref()
                            .map(|device| device.name.clone())
                            .unwrap_or_else(|| "Brak urządzenia".to_string()),
                    )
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
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Twoja biblioteka")
                            .size(15.0)
                            .strong()
                            .color(theme::TEXT),
                    )
                    .frame(false),
                )
                .clicked()
            {
                self.navigate(View::Library);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, Icon::Repeat, 24.0, theme::TEXT_MUTED, "Odśwież")
                    .clicked()
                {
                    if self.demo {
                        self.toast("Tryb demo — dane są statyczne.", false);
                    } else {
                        self.refresh_all();
                    }
                }

                let add = widgets::icon_button(
                    ui,
                    Icon::Plus,
                    24.0,
                    theme::TEXT_MUTED,
                    "Utwórz playlistę",
                );

                // "＋" opens Spotify's little "create playlist" popup.
                let mut create = false;
                let _ = egui::Popup::menu(&add).show(|ui| {
                    ui.set_min_width(230.0);
                    ui.label(
                        RichText::new("Nazwa playlisty")
                            .size(11.5)
                            .color(theme::TEXT_FAINT),
                    );
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.new_playlist_name)
                            .hint_text("Moja playlista")
                            .desired_width(210.0),
                    );
                    let submitted = response.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if ui.button("Utwórz").clicked() || submitted {
                        create = true;
                        ui.close();
                    }
                });
                if create {
                    let name = std::mem::take(&mut self.new_playlist_name);
                    self.create_playlist(name);
                }
            });
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            for (filter, label) in [
                (LibraryFilter::Playlists, "Playlisty"),
                (LibraryFilter::Albums, "Albumy"),
                (LibraryFilter::Artists, "Artyści"),
                (LibraryFilter::Podcasts, "Podcasty"),
            ] {
                if widgets::pill(ui, label, self.library.filter == filter).clicked() {
                    self.set_library_filter(filter);
                }
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.library_query)
                    .hint_text("Szukaj w bibliotece")
                    .desired_width(ui.available_width()),
            );
        });

        ui.add_space(2.0);

        ui.horizontal(|ui| {
            let sort = widgets::pill(ui, &format!("↕ {}", self.library.sort.label()), false);
            let mut chosen: Option<LibrarySort> = None;
            let _ = egui::Popup::menu(&sort).show(|ui| {
                for option in LibrarySort::ALL {
                    let label = if option == self.library.sort {
                        format!("• {}", option.label())
                    } else {
                        option.label().to_string()
                    };
                    if ui.button(label).clicked() {
                        chosen = Some(option);
                        ui.close();
                    }
                }
            });
            if let Some(option) = chosen {
                self.library.sort = option;
            }
        });

        ui.add_space(4.0);

        let current = self.nav.current();
        let mut navigate: Option<View> = None;
        let query = self.library_query.trim().to_lowercase();
        let matches_query = |name: &str| query.is_empty() || name.to_lowercase().contains(&query);

        // Rows dragged out of the content area onto a sidebar playlist.
        let mut drop_on_playlist: Option<(String, Track)> = None;
        let mut drop_on_liked: Option<Track> = None;

        let rows_height = (ui.available_height() - 12.0).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(rows_height)
            .auto_shrink([false, false])
            .show(ui, |ui| match self.library.filter {
                LibraryFilter::Playlists => {
                    let liked_selected = matches!(current, View::Liked);
                    let liked_count = self
                        .library
                        .liked
                        .as_ref()
                        .map(|tracks| tracks.len())
                        .unwrap_or(0);

                    if matches_query("Polubione utwory") {
                        let row = widgets::library_item(
                            ui,
                            "Polubione utwory",
                            &format!("Playlista • {liked_count} utworów"),
                            None,
                            "Polubione utwory",
                            false,
                            liked_selected,
                        );
                        if row.clicked() {
                            navigate = Some(View::Liked);
                        }
                        if row
                            .dnd_hover_payload::<widgets::DraggedTrack>()
                            .is_some()
                        {
                            ui.painter().rect_filled(
                                row.rect,
                                CornerRadius::same(8),
                                theme::alpha(theme::GREEN, 0.22),
                            );
                        }
                        if let Some(payload) = row.dnd_release_payload::<widgets::DraggedTrack>() {
                            drop_on_liked = Some(payload.track.clone());
                        }
                    }

                    for playlist in self
                        .library
                        .ordered_playlists()
                        .into_iter()
                        .filter(|playlist| matches_query(&playlist.name))
                    {
                        let selected = current.is_playlist(&playlist.id);
                        let art = playlist.art();
                        let row = widgets::library_item(
                            ui,
                            &playlist.name,
                            &format!("Playlista • {}", playlist.owner.name()),
                            art.as_deref(),
                            &playlist.name,
                            false,
                            selected,
                        );
                        if row.clicked() {
                            navigate = Some(View::Playlist(playlist.id.clone()));
                        }
                        if row
                            .dnd_hover_payload::<widgets::DraggedTrack>()
                            .is_some()
                        {
                            ui.painter().rect_filled(
                                row.rect,
                                CornerRadius::same(8),
                                theme::alpha(theme::GREEN, 0.22),
                            );
                        }
                        if let Some(payload) = row.dnd_release_payload::<widgets::DraggedTrack>() {
                            drop_on_playlist = Some((playlist.id.clone(), payload.track.clone()));
                        }
                    }

                    if self.library.playlists.is_empty() {
                        if self.library.loading_playlists {
                            widgets::loading_rows(ui, 4);
                        } else {
                            widgets::sidebar_hint(ui, "Nie masz jeszcze playlist.");
                        }
                    }
                }
                LibraryFilter::Albums => {
                    for album in self
                        .library
                        .ordered_albums()
                        .into_iter()
                        .filter(|album| matches_query(&album.name))
                    {
                        let selected =
                            matches!(&current, View::Album(id) if Some(id) == album.id.as_ref());
                        let art = album.art();
                        if widgets::library_item(
                            ui,
                            &album.name,
                            &format!("Album • {}", album.artists_line()),
                            art.as_deref(),
                            &album.name,
                            false,
                            selected,
                        )
                        .clicked()
                        {
                            if let Some(id) = &album.id {
                                navigate = Some(View::Album(id.clone()));
                            }
                        }
                    }
                    if self.library.albums.is_empty() {
                        if self.library.loading_albums {
                            widgets::loading_rows(ui, 3);
                        } else {
                            widgets::sidebar_hint(ui, "Nie masz zapisanych albumów.");
                        }
                    }
                }
                LibraryFilter::Artists => {
                    for artist in self
                        .library
                        .ordered_artists()
                        .into_iter()
                        .filter(|artist| matches_query(&artist.name))
                    {
                        let selected =
                            matches!(&current, View::Artist(id) if Some(id) == artist.id.as_ref());
                        let art = artist.art();
                        if widgets::library_item(
                            ui,
                            &artist.name,
                            "Artysta",
                            art.as_deref(),
                            &artist.name,
                            true,
                            selected,
                        )
                        .clicked()
                        {
                            if let Some(id) = &artist.id {
                                navigate = Some(View::Artist(id.clone()));
                            }
                        }
                    }
                    if self.library.artists.is_empty() {
                        if self.library.loading_artists {
                            widgets::loading_rows(ui, 3);
                        } else {
                            widgets::sidebar_hint(ui, "Nie obserwujesz jeszcze artystów.");
                        }
                    }
                }
                LibraryFilter::Local => {
                    let tracks: Vec<Track> = self
                        .library
                        .local_tracks
                        .iter()
                        .filter(|track| {
                            matches_query(&track.name) || matches_query(&track.artists_line())
                        })
                        .take(60)
                        .cloned()
                        .collect();
                    let selected = matches!(&current, View::Library)
                        && matches!(self.library.filter, LibraryFilter::Local);
                    for (index, track) in tracks.iter().enumerate() {
                        let subtitle = if track.artists_line().is_empty() {
                            "Plik lokalny".to_string()
                        } else {
                            track.artists_line()
                        };
                        if widgets::library_item(
                            ui,
                            &track.name,
                            &subtitle,
                            track.art().as_deref(),
                            &track.name,
                            false,
                            selected && index == 0,
                        )
                        .clicked()
                        {
                            self.demo_queue = self.library.local_tracks.clone();
                            if let Some(position) = self
                                .library
                                .local_tracks
                                .iter()
                                .position(|item| item.id == track.id)
                            {
                                self.demo_index = position;
                            }
                            self.play_track(track.clone());
                        }
                    }
                    if self.library.local_tracks.is_empty() {
                        if self.library.local_scanning {
                            widgets::loading_rows(ui, 3);
                        } else {
                            widgets::sidebar_hint(
                                ui,
                                "Brak plików. Dodaj folder w Ustawieniach → „Foldery lokalne”.",
                            );
                        }
                    }
                }
                LibraryFilter::Podcasts => {
                    for show in self
                        .library
                        .ordered_shows()
                        .into_iter()
                        .filter(|show| matches_query(&show.name))
                    {
                        let selected =
                            matches!(&current, View::Show(id) if Some(id) == show.id.as_ref());
                        let art = show.art();
                        if widgets::library_item(
                            ui,
                            &show.name,
                            &format!(
                                "Podcast • {}",
                                show.publisher.as_deref().unwrap_or("Spotify")
                            ),
                            art.as_deref(),
                            &show.name,
                            false,
                            selected,
                        )
                        .clicked()
                        {
                            if let Some(id) = &show.id {
                                navigate = Some(View::Show(id.clone()));
                            }
                        }
                    }
                    if self.library.shows.is_empty() {
                        if self.library.loading_shows {
                            widgets::loading_rows(ui, 3);
                        } else {
                            widgets::sidebar_hint(ui, "Nie obserwujesz jeszcze podcastów.");
                        }
                    }
                }
            });

        if let Some(track) = drop_on_liked {
            if !self
                .library
                .liked_ids()
                .contains(track.id.as_deref().unwrap_or_default())
            {
                self.toggle_like_track(&track);
            }
        }
        if let Some((playlist_id, track)) = drop_on_playlist {
            self.add_track_to_playlist(&playlist_id, &track);
        }
        if let Some(view) = navigate {
            self.navigate(view);
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        let view = self.nav.current();
        let current_track = self.player.current_track_id();
        let playing = self.player.is_playing;
        let liked = self.library.liked_ids();

        // Accent colour for the header gradient (needs &mut self, so before the UI).
        let hero_color = match &view {
            View::Playlist(id) => {
                let art = self
                    .library
                    .playlist(id)
                    .and_then(|playlist| playlist.art())
                    .or_else(|| self.library.summary(id).and_then(|playlist| playlist.art()));
                let seed = self
                    .library
                    .playlist(id)
                    .map(|playlist| playlist.name.clone())
                    .or_else(|| self.library.summary(id).map(|p| p.name.clone()))
                    .unwrap_or_else(|| "Playlista".to_string());
                Some(self.hero_color(art, &seed))
            }
            View::Album(id) => {
                let art = self.library.album(id).and_then(|album| album.art());
                let seed = self
                    .library
                    .album(id)
                    .map(|album| album.name.clone())
                    .unwrap_or_else(|| "Album".to_string());
                Some(self.hero_color(art, &seed))
            }
            View::Artist(id) => {
                let art = self.library.artist(id).and_then(|artist| artist.art());
                let seed = self
                    .library
                    .artist(id)
                    .map(|artist| artist.name.clone())
                    .unwrap_or_else(|| "Artysta".to_string());
                Some(self.hero_color(art, &seed))
            }
            View::Show(id) => {
                let art = self.library.show(id).and_then(|show| show.art());
                let seed = self
                    .library
                    .show(id)
                    .map(|show| show.name.clone())
                    .unwrap_or_else(|| "Podcast".to_string());
                Some(self.hero_color(art, &seed))
            }
            View::Liked => Some(crate::palette::fallback("Polubione utwory")),
            View::Profile => {
                let art = self.profile.as_ref().and_then(|profile| profile.art());
                let seed = self
                    .profile
                    .as_ref()
                    .map(|profile| profile.name())
                    .unwrap_or_else(|| "Profil".to_string());
                Some(self.hero_color(art, &seed))
            }
            _ => None,
        };

        // Playlists the user may add to (only ours — Spotify rejects the rest).
        let my_id = self
            .profile
            .as_ref()
            .map(|profile| profile.id.clone())
            .unwrap_or_default();
        let my_playlists: Vec<(String, String)> = self
            .library
            .playlists
            .iter()
            .filter(|playlist| {
                self.demo
                    || playlist.owner.id.as_deref().is_none_or(|owner| {
                        owner == my_id.as_str() || my_id.is_empty() || owner == "me"
                    })
            })
            .map(|playlist| (playlist.id.clone(), playlist.name.clone()))
            .collect();

        let mut playlist_action: Option<playlist::PlaylistAction> = None;
        let mut album_action: Option<album::AlbumAction> = None;
        let mut artist_action: Option<artist::ArtistAction> = None;
        let mut home_action: Option<home::HomeAction> = None;
        let mut search_action: Option<search::SearchAction> = None;
        let mut library_action: Option<library::LibraryAction> = None;
        let mut show_action: Option<show::ShowAction> = None;
        let mut profile_action: Option<profile::ProfileAction> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(color) = hero_color {
                    paint_header_gradient(ui, color);
                }

                match &view {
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
                                new_releases: &self.home.new_releases,
                                liked_count: self
                                    .library
                                    .liked
                                    .as_ref()
                                    .map(|tracks| tracks.len())
                                    .unwrap_or(0),
                                loading: self.library.loading_playlists,
                                demo: self.demo,
                                top_tracks: &self.home.top_tracks,
                                top_artists: &self.home.top_artists,
                                liked: &liked,
                                playlist_choices: &my_playlists,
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
                                current: current_track.as_deref(),
                                playing,
                                liked: &liked,
                                playlists: &my_playlists,
                                recent: &self.config.recent_searches,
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
                                filter: self.library.filter,
                                sort: self.library.sort,
                                playlists: &self.library.playlists,
                                albums: &self.library.albums,
                                artists: &self.library.artists,
                                shows: &self.library.shows,
                                liked_count: self
                                    .library
                                    .liked
                                    .as_ref()
                                    .map(|tracks| tracks.len())
                                    .unwrap_or(0),
                                loading: self.library.loading_playlists,
                                saved_episodes: &self.library.saved_episodes,
                                local: &self.library.local_tracks,
                                local_scanning: self.library.local_scanning,
                            },
                        );
                    }
                    View::Liked => {
                        let liked_view = self.liked_view.take();
                        if let Some(item) = &liked_view {
                            playlist_action = playlist::show(
                                ui,
                                playlist::PlaylistData {
                                    playlist: item,
                                    current: current_track.as_deref(),
                                    playing,
                                    liked: &liked,
                                    liked_view: true,
                                    playlists: &my_playlists,
                                    editable: false,
                                    filter: &mut self.playlist_filter,
                                    sort: self.playlist_sort,
                                },
                            );
                        } else {
                            widgets::loading_rows(ui, 8);
                        }
                        self.liked_view = liked_view;
                    }
                    View::Playlist(id) => {
                        let cached = self.library.playlist(id).cloned();
                        let editable = my_playlists
                            .iter()
                            .any(|(playlist_id, _)| playlist_id == id);
                        match &cached {
                            Some(item) => {
                                playlist_action = playlist::show(
                                    ui,
                                    playlist::PlaylistData {
                                        playlist: item,
                                        current: current_track.as_deref(),
                                        playing,
                                        liked: &liked,
                                        liked_view: false,
                                        playlists: &my_playlists,
                                        editable: editable,
                                        filter: &mut self.playlist_filter,
                                        sort: self.playlist_sort,
                                    },
                                );
                            }
                            None => {
                                self.ensure_playlist(id);
                                widgets::loading_rows(ui, 8);
                            }
                        }
                    }
                    View::Album(id) => {
                        let cached = self.library.album(id).cloned();
                        let artist_id = cached
                            .as_ref()
                            .and_then(|album| album.artists.first())
                            .and_then(|artist| artist.id.clone());
                        let more_albums: Vec<crate::spotify::models::Album> = artist_id
                            .as_ref()
                            .and_then(|artist_id| self.library.artist_albums.get(artist_id))
                            .map(|albums| {
                                albums
                                    .iter()
                                    .filter(|album| album.id.as_deref() != Some(id.as_str()))
                                    .cloned()
                                    .collect()
                            })
                            .unwrap_or_default();
                        match &cached {
                            Some(item) => {
                                album_action = album::show(
                                    ui,
                                    album::AlbumData {
                                        album: item,
                                        saved: item
                                            .id
                                            .as_ref()
                                            .map(|id| self.library.is_album_saved(id))
                                            .unwrap_or(false),
                                        current: current_track.as_deref(),
                                        playing,
                                        liked: &liked,
                                        playlists: &my_playlists,
                                        more_albums: &more_albums,
                                    },
                                );
                            }
                            None => {
                                self.ensure_album(id);
                                widgets::loading_rows(ui, 8);
                            }
                        }
                    }
                    View::Profile => {
                        if let Some(user) = &self.profile {
                            profile_action = profile::show(
                                ui,
                                profile::ProfileData {
                                    profile: user,
                                    playlists: &self.library.playlists,
                                    demo: self.demo,
                                },
                            );
                        } else if self.demo {
                            let user = demo::profile();
                            profile_action = profile::show(
                                ui,
                                profile::ProfileData {
                                    profile: &user,
                                    playlists: &self.library.playlists,
                                    demo: true,
                                },
                            );
                        } else {
                            widgets::loading_rows(ui, 4);
                        }
                    }
                    View::Show(id) => {
                        let cached = self.library.show(id).cloned();
                        match &cached {
                            Some(item) => {
                                show_action = show::show(
                                    ui,
                                    show::ShowData {
                                        show: item,
                                        current: current_track.as_deref(),
                                        playing,
                                        followed: item
                                            .id
                                            .as_ref()
                                            .map(|id| self.library.is_show_followed(id))
                                            .unwrap_or(false),
                                        saved_episodes: &self.library.saved_episode_ids,
                                    },
                                );
                            }
                            None => {
                                self.ensure_show(id);
                                widgets::loading_rows(ui, 6);
                            }
                        }
                    }
                    View::Artist(id) => {
                        let cached = self.library.artist(id).cloned();
                        let top = self
                            .library
                            .artist_top_tracks
                            .get(id)
                            .cloned()
                            .unwrap_or_default();
                        let albums = self
                            .library
                            .artist_albums
                            .get(id)
                            .cloned()
                            .unwrap_or_default();
                        match &cached {
                            Some(item) => {
                                artist_action = artist::show(
                                    ui,
                                    artist::ArtistData {
                                        artist: item,
                                        followed: item
                                            .id
                                            .as_ref()
                                            .map(|id| self.library.is_artist_followed(id))
                                            .unwrap_or(false),
                                        top_tracks: &top,
                                        albums: &albums,
                                        current: current_track.as_deref(),
                                        playing,
                                        liked: &liked,
                                        playlists: &my_playlists,
                                        tab: self.discography_tab,
                                        sort: self.discography_sort,
                                    },
                                );
                            }
                            None => {
                                self.ensure_artist(id);
                                widgets::loading_rows(ui, 8);
                            }
                        }
                    }
                }
            });

        // ------------------------------------------------------------ actions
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
            Some(playlist::PlaylistAction::ToggleLike(index)) => {
                if let Some(track) = self.playlist_track(index, &view) {
                    self.toggle_like_track(&track);
                }
            }
            Some(playlist::PlaylistAction::AddToQueue(index)) => {
                if let Some(track) = self.playlist_track(index, &view) {
                    self.add_to_queue(&track);
                }
            }
            Some(playlist::PlaylistAction::OpenAlbum(id)) => self.open_album(id),
            Some(playlist::PlaylistAction::OpenArtist(id)) => self.open_artist(id),
            Some(playlist::PlaylistAction::AddToPlaylist(index, playlist_id)) => {
                if let Some(track) = self.playlist_track(index, &view) {
                    self.add_track_to_playlist(&playlist_id, &track);
                }
            }
            Some(playlist::PlaylistAction::RemoveTrack(index)) => match &view {
                View::Liked => {
                    if let Some(track) = self.playlist_track(index, &view) {
                        self.toggle_like_track(&track);
                    }
                }
                View::Playlist(id) => {
                    let id = id.clone();
                    if let Some(track) = self.playlist_track(index, &view) {
                        self.remove_playlist_track(&id, index, &track);
                    }
                }
                _ => {}
            },
            Some(playlist::PlaylistAction::SetSort(sort)) => self.playlist_sort = sort,
            Some(playlist::PlaylistAction::Rename) => {
                if let View::Playlist(id) = &view {
                    if let Some(playlist) = self.library.playlist(id).cloned() {
                        self.rename = Some(RenameState {
                            playlist_id: id.clone(),
                            public: self
                                .library
                                .playlist(&id)
                                .and_then(|playlist| playlist.public)
                                .unwrap_or(true),
                            name: playlist.name,
                            description: playlist.description.clone().unwrap_or_default(),
                        });
                    }
                }
            }
            Some(playlist::PlaylistAction::MoveTrack { from, insert_at }) => {
                if let View::Playlist(id) = &view {
                    let id = id.clone();
                    self.move_playlist_track(&id, from, insert_at);
                }
            }
            None => {}
        }

        match album_action {
            Some(album::AlbumAction::PlayAll) => {
                if let View::Album(id) = &view {
                    let id = id.clone();
                    self.play_album(&id, Some(0));
                }
            }
            Some(album::AlbumAction::PlayAt(index)) => {
                if let View::Album(id) = &view {
                    let id = id.clone();
                    self.play_album(&id, Some(index));
                }
            }
            Some(album::AlbumAction::ToggleLike(index)) => {
                if let Some(track) = self.album_track(index, &view) {
                    self.toggle_like_track(&track);
                }
            }
            Some(album::AlbumAction::AddToQueue(index)) => {
                if let Some(track) = self.album_track(index, &view) {
                    self.add_to_queue(&track);
                }
            }
            Some(album::AlbumAction::OpenArtist(id)) => self.open_artist(id),
            Some(album::AlbumAction::ToggleSaved(id)) => self.toggle_album_saved(id),
            Some(album::AlbumAction::AddToPlaylist(index, playlist_id)) => {
                if let Some(track) = self.album_track(index, &view) {
                    self.add_track_to_playlist(&playlist_id, &track);
                }
            }
            Some(album::AlbumAction::OpenAlbum(id)) => self.open_album(id),
            None => {}
        }

        match artist_action {
            Some(artist::ArtistAction::PlayTop) => {
                if let View::Artist(id) = &view {
                    let id = id.clone();
                    self.play_artist_top(&id);
                }
            }
            Some(artist::ArtistAction::PlayTopAt(index)) => {
                if let View::Artist(id) = &view {
                    let id = id.clone();
                    if let Some(track) = self
                        .library
                        .artist_top_tracks
                        .get(&id)
                        .and_then(|tracks| tracks.get(index))
                        .cloned()
                    {
                        self.play_track(track);
                    }
                }
            }
            Some(artist::ArtistAction::ToggleLike(index)) => {
                if let View::Artist(id) = &view {
                    if let Some(track) = self
                        .library
                        .artist_top_tracks
                        .get(id)
                        .and_then(|tracks| tracks.get(index))
                        .cloned()
                    {
                        self.toggle_like_track(&track);
                    }
                }
            }
            Some(artist::ArtistAction::AddToQueue(index)) => {
                if let View::Artist(id) = &view {
                    if let Some(track) = self
                        .library
                        .artist_top_tracks
                        .get(id)
                        .and_then(|tracks| tracks.get(index))
                        .cloned()
                    {
                        self.add_to_queue(&track);
                    }
                }
            }
            Some(artist::ArtistAction::OpenAlbum(id)) => self.open_album(id),
            Some(artist::ArtistAction::ToggleFollow(id)) => self.toggle_follow_artist(id),
            Some(artist::ArtistAction::SetTab(tab)) => self.discography_tab = tab,
            Some(artist::ArtistAction::SetSort(sort)) => self.discography_sort = sort,
            Some(artist::ArtistAction::AddToPlaylist(index, playlist_id)) => {
                if let View::Artist(id) = &view {
                    if let Some(track) = self
                        .library
                        .artist_top_tracks
                        .get(id)
                        .and_then(|tracks| tracks.get(index))
                        .cloned()
                    {
                        self.add_track_to_playlist(&playlist_id, &track);
                    }
                }
            }
            None => {}
        }

        match home_action {
            Some(home::HomeAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(home::HomeAction::OpenLiked) => self.navigate(View::Liked),
            Some(home::HomeAction::PlayPlaylist(id)) => self.play_playlist(&id, Some(0)),
            Some(home::HomeAction::PlayLiked) => self.play_liked(),
            Some(home::HomeAction::PlayRecent(track)) => self.play_track(*track),
            Some(home::HomeAction::OpenAlbum(id)) => self.open_album(id),
            Some(home::HomeAction::PlayTrack(track)) => self.play_track(*track),
            Some(home::HomeAction::ToggleLike(track)) => self.toggle_like_track(&track),
            Some(home::HomeAction::AddToQueue(track)) => self.add_to_queue(&track),
            Some(home::HomeAction::OpenArtist(id)) => self.open_artist(id),
            Some(home::HomeAction::AddToPlaylist(track, playlist_id)) => {
                self.add_track_to_playlist(&playlist_id, &track)
            }
            None => {}
        }

        match search_action {
            Some(search::SearchAction::Submit(query)) => self.submit_search(query),
            Some(search::SearchAction::Typing(query)) => {
                self.search_pending = query;
                self.search_last_typed = Some(Instant::now());
            }
            Some(search::SearchAction::PlayTrack(track)) => self.play_track(*track),
            Some(search::SearchAction::ToggleLike(track)) => self.toggle_like_track(&track),
            Some(search::SearchAction::AddToQueue(track)) => self.add_to_queue(&track),
            Some(search::SearchAction::OpenAlbum(id)) => self.open_album(id),
            Some(search::SearchAction::OpenArtist(id)) => self.open_artist(id),
            Some(search::SearchAction::OpenShow(id)) => self.open_show(id),
            Some(search::SearchAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(search::SearchAction::AddToPlaylist(track, playlist_id)) => {
                self.add_track_to_playlist(&playlist_id, &track)
            }
            None => {}
        }

        match library_action {
            Some(library::LibraryAction::SetFilter(filter)) => self.set_library_filter(filter),
            Some(library::LibraryAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(library::LibraryAction::PlayPlaylist(id)) => self.play_playlist(&id, Some(0)),
            Some(library::LibraryAction::OpenAlbum(id)) => self.open_album(id),
            Some(library::LibraryAction::OpenArtist(id)) => self.open_artist(id),
            Some(library::LibraryAction::OpenLiked) => self.navigate(View::Liked),
            Some(library::LibraryAction::PlayLiked) => self.play_liked(),
            Some(library::LibraryAction::SetSort(sort)) => self.library.sort = sort,
            Some(library::LibraryAction::OpenShow(id)) => self.open_show(id),
            Some(library::LibraryAction::PlayLocal(index)) => {
                if let Some(track) = self.library.local_tracks.get(index).cloned() {
                    // Next/previous walk the local list, not the Spotify queue.
                    self.demo_queue = self.library.local_tracks.clone();
                    self.demo_index = index;
                    self.play_track(track);
                }
            }
            Some(library::LibraryAction::RescanLocal) => self.rescan_local(),
            Some(library::LibraryAction::PlayEpisode(index)) => {
                if let Some(episode) = self.library.saved_episodes.get(index).cloned() {
                    self.play_episode(episode);
                }
            }
            None => {}
        }

        match profile_action {
            Some(profile::ProfileAction::OpenPlaylist(id)) => self.navigate(View::Playlist(id)),
            Some(profile::ProfileAction::PlayPlaylist(id)) => self.play_playlist(&id, Some(0)),
            Some(profile::ProfileAction::OpenLiked) => self.navigate(View::Liked),
            None => {}
        }

        match show_action {
            Some(show::ShowAction::PlayLatest) => {
                if let View::Show(id) = &view {
                    let episodes = self
                        .library
                        .show(id)
                        .map(|show| show.episodes_list())
                        .unwrap_or_default();
                    // "Continue listening": the newest partly played episode wins,
                    // otherwise start from the latest one.
                    let resume = episodes
                        .iter()
                        .find(|episode| episode.is_partially_played())
                        .or_else(|| episodes.first())
                        .cloned();
                    if let Some(episode) = resume {
                        self.play_episode(episode);
                    }
                }
            }
            Some(show::ShowAction::PlayAt(index)) => {
                if let View::Show(id) = &view {
                    if let Some(episode) = self
                        .library
                        .show(id)
                        .and_then(|show| show.episodes_list().into_iter().nth(index))
                    {
                        self.play_episode(episode);
                    }
                }
            }
            Some(show::ShowAction::ToggleFollow) => {
                if let View::Show(id) = &view {
                    let id = id.clone();
                    self.toggle_follow_show(&id);
                }
            }
            Some(show::ShowAction::ToggleSaveEpisode(index)) => {
                if let View::Show(id) = &view {
                    if let Some(episode) = self
                        .library
                        .show(id)
                        .and_then(|show| show.episodes_list().into_iter().nth(index))
                    {
                        self.toggle_save_episode(episode);
                    }
                }
            }
            Some(show::ShowAction::Restart(index)) => {
                if let View::Show(id) = &view {
                    if let Some(episode) = self
                        .library
                        .show(id)
                        .and_then(|show| show.episodes_list().into_iter().nth(index))
                    {
                        self.play_episode_from_start(episode);
                    }
                }
            }
            None => {}
        }
    }

    /// "Dodaj do playlisty" — add one track to a playlist of ours.
    fn add_track_to_playlist(&mut self, playlist_id: &str, track: &Track) {
        if track.uri.is_empty() {
            self.toast(
                "Ten utwór nie ma linku do Spotify — nie da się go dodać.",
                true,
            );
            return;
        }
        let name = self
            .library
            .playlist(playlist_id)
            .or_else(|| self.library.summary(playlist_id))
            .map(|playlist| playlist.name.clone())
            .unwrap_or_else(|| "playlista".to_string());

        let cached = if self.library.details.contains_key(playlist_id) {
            self.library.playlist_mut(playlist_id)
        } else {
            self.library.summary_mut(playlist_id)
        };
        if let Some(playlist) = cached {
            if let Some(tracks) = playlist.tracks.as_mut() {
                tracks.total = tracks.total.saturating_add(1);
                tracks.items.push(crate::spotify::models::PlaylistTrack {
                    track: Some(track.clone()),
                    added_at: None,
                });
            }
        }

        if self.demo {
            self.toast(format!("Dodano do „{name}” (tryb demo)."), false);
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let id = playlist_id.to_string();
        let uri = track.uri.clone();
        self.net.spawn(
            move |_| match spotify.playlist_add_tracks(&id, &[uri], None) {
                Ok(()) => Some(Event::Done(format!("Dodano do „{name}”"))),
                Err(error) => Some(Event::Error(error.to_string())),
            },
        );
    }

    /// "Usuń z playlisty" — the row disappears immediately, the API follows.
    fn remove_playlist_track(&mut self, playlist_id: &str, index: usize, track: &Track) {
        let name = self
            .library
            .playlist(playlist_id)
            .map(|playlist| playlist.name.clone())
            .unwrap_or_default();

        if let Some(playlist) = self.library.playlist_mut(playlist_id) {
            if let Some(tracks) = playlist.tracks.as_mut() {
                if index < tracks.items.len() {
                    tracks.items.remove(index);
                    tracks.total = tracks.total.saturating_sub(1);
                }
            }
        }

        if self.demo {
            self.toast(format!("Usunięto z „{name}” (tryb demo)."), false);
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let id = playlist_id.to_string();
        let uri = track.uri.clone();
        self.net.spawn(
            move |_| match spotify.playlist_remove_track(&id, &uri, index) {
                Ok(()) => Some(Event::Done(format!("Usunięto z „{name}”"))),
                Err(error) => Some(Event::Error(error.to_string())),
            },
        );
    }

    /// Drag & drop: `insert_at` is a slot between rows (`0..=len`).
    fn move_playlist_track(&mut self, playlist_id: &str, from: usize, insert_at: usize) {
        let to = if insert_at > from {
            insert_at.saturating_sub(1)
        } else {
            insert_at
        };

        if let Some(playlist) = self.library.playlist_mut(playlist_id) {
            if let Some(tracks) = playlist.tracks.as_mut() {
                if from < tracks.items.len() && to < tracks.items.len() {
                    let item = tracks.items.remove(from);
                    tracks.items.insert(to, item);
                }
            }
        }

        if self.demo || from == to {
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let id = playlist_id.to_string();
        // Spotify counts `insert_before` in the list *after* the range is taken
        // out, so the final index is exactly what we dropped the row on.
        self.net
            .spawn(move |_| match spotify.playlist_move_track(&id, from, to) {
                Ok(()) => None,
                Err(error) => Some(Event::Error(error.to_string())),
            });
    }

    fn playlist_track(&self, index: usize, view: &View) -> Option<Track> {
        match view {
            View::Liked => self
                .library
                .liked
                .as_ref()
                .and_then(|tracks| tracks.get(index))
                .cloned(),
            View::Playlist(id) => self
                .library
                .playlist(id)
                .and_then(|playlist| playlist.track_rows().get(index).map(|(t, _)| t.clone())),
            _ => None,
        }
    }

    fn album_track(&self, index: usize, view: &View) -> Option<Track> {
        match view {
            View::Album(id) => self
                .library
                .album(id)
                .and_then(|album| album.track_list().get(index).cloned()),
            _ => None,
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        let track = self.player.track.clone();
        let artist_id = track
            .as_ref()
            .and_then(|track| track.artists.first())
            .and_then(|artist| artist.id.clone());

        if let Some(id) = &artist_id {
            if self.library.artist(id).is_none() && !self.demo {
                self.ensure_artist(id);
            }
        }

        let liked = track
            .as_ref()
            .and_then(|track| track.id.clone())
            .map(|id| self.library.is_track_liked(&id))
            .unwrap_or(false);

        let artist = artist_id
            .as_ref()
            .and_then(|id| self.library.artist(id).cloned());

        self.ensure_lyrics();
        let lyrics = self.lyrics.data.as_ref();
        let position = self.player.position_ms() as f64 / 1000.0;

        let action = now_playing::show(
            ui,
            now_playing::NowPlayingData {
                track: track.as_ref(),
                liked,
                artist: artist.as_ref(),
                queue: &self.queue,
                playing: self.player.is_playing,
                lyrics,
                lyrics_loading: self.lyrics.loading,
                lyrics_error: self.lyrics.error.as_deref(),
                lyrics_visible: self.lyrics.visible,
                position,
            },
        );

        match action {
            Some(now_playing::NowPlayingAction::Close) => self.show_right_panel = false,
            Some(now_playing::NowPlayingAction::Expand) => self.show_full_player = true,
            Some(now_playing::NowPlayingAction::ToggleLike) => {
                if let Some(track) = self.player.track.clone() {
                    self.toggle_like_track(&track);
                }
            }
            Some(now_playing::NowPlayingAction::OpenAlbum(id)) => self.open_album(id),
            Some(now_playing::NowPlayingAction::OpenArtist(id)) => self.open_artist(id),
            Some(now_playing::NowPlayingAction::ToggleLyrics) => {
                self.lyrics.visible = !self.lyrics.visible;
                if self.lyrics.visible {
                    self.ensure_lyrics();
                }
            }
            Some(now_playing::NowPlayingAction::Seek(seconds)) => {
                self.seek_to((seconds.max(0.0) * 1000.0) as u64)
            }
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

        let mut open_album = false;
        let mut open_artist = false;
        let mut open_player = false;
        let cover = widgets::cover(ui, track.art().as_deref(), &track.name, 52.0, 4.0);
        // Spotify opens the full "now playing" view when you click the cover.
        if cover
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Pełny widok")
            .clicked()
        {
            open_player = true;
        }

        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.add_space(8.0);
            let title = ui.add(
                egui::Label::new(
                    RichText::new(&track.name)
                        .size(12.5)
                        .strong()
                        .color(theme::TEXT),
                )
                .sense(egui::Sense::click()),
            );
            if title
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Przejdź do albumu")
                .clicked()
            {
                open_album = true;
            }
            let artist = ui.add(
                egui::Label::new(
                    RichText::new(track.artists_line())
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                )
                .sense(egui::Sense::click()),
            );
            if artist
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Przejdź do artysty")
                .clicked()
            {
                open_artist = true;
            }
        });

        let liked = track
            .id
            .as_ref()
            .map(|id| self.library.is_track_liked(id))
            .unwrap_or(false);

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(
                ui,
                if liked {
                    Icon::HeartFilled
                } else {
                    Icon::Heart
                },
                26.0,
                if liked {
                    theme::GREEN
                } else {
                    theme::TEXT_MUTED
                },
                if liked {
                    "Usuń z polubionych"
                } else {
                    "Polub"
                },
            )
            .clicked()
            {
                self.toggle_like_track(&track);
            }
        });

        if open_player {
            self.show_full_player = true;
        }
        if open_album {
            if let Some(id) = track.album.as_ref().and_then(|album| album.id.clone()) {
                self.open_album(id);
            }
        }
        if open_artist {
            if let Some(id) = track.artists.first().and_then(|artist| artist.id.clone()) {
                self.open_artist(id);
            }
        }
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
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
            let (_response, scrub) = widgets::progress_bar(ui, progress, bar_width, true);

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
        // Right-to-left: the first widget added is the right-most.
        let (_response, volume) = widgets::volume_bar(ui, self.player.volume, 92.0);
        if let Some(value) = volume {
            self.set_volume(value);
        }

        if widgets::transport_button(ui, Icon::Volume, 24.0, theme::TEXT_MUTED).clicked() {
            let muted = if self.player.volume > 0.01 { 0.0 } else { 0.7 };
            self.set_volume(muted);
        }

        ui.add_space(4.0);
        if widgets::transport_button(ui, Icon::Device, 24.0, theme::TEXT_MUTED).clicked() {
            self.show_devices = true;
        }

        ui.add_space(4.0);
        let queue_color = if self.show_right_panel {
            theme::GREEN
        } else {
            theme::TEXT_MUTED
        };
        if widgets::transport_button(ui, Icon::Queue, 24.0, queue_color).clicked() {
            self.show_right_panel = !self.show_right_panel;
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
        let mut play_here = false;
        let mut retry_audio = false;
        let mut quality_changed = false;
        let mut rescan = false;
        let mut offline_changed: Option<bool> = None;
        let mut clear_cache = false;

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
                ui.label(
                    RichText::new("Tryb offline")
                        .size(15.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(
                        "Bez sieci Rustify pokazuje ostatnio pobrane dane z pamięci podręcznej \
                         (jak Spotify bez internetu). W tym trybie nic nie wysyłamy do Spotify.",
                    )
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let mut offline = self.config.offline;
                    if ui
                        .checkbox(&mut offline, RichText::new("Pracuj offline").size(12.0))
                        .changed()
                    {
                        offline_changed = Some(offline);
                    }
                    if let Some((entries, bytes)) = crate::cache::size() {
                        ui.label(
                            RichText::new(format!(
                                "• pamięć podręczna: {entries} odpowiedzi, {:.1} MB",
                                bytes as f64 / (1024.0 * 1024.0)
                            ))
                            .size(10.5)
                            .color(theme::TEXT_FAINT),
                        );
                    }
                });
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Wyczyść pamięć podręczną")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    clear_cache = true;
                }

                ui.add_space(14.0);
                ui.label(
                    RichText::new("Foldery lokalne")
                        .size(15.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(
                        "Rustify gra twoje pliki (mp3, flac, ogg, wav) z tych folderów — jak \
                         „Local Files” w Spotify.",
                    )
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);

                for (index, folder) in self.config.local_folders.clone().iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(folder)
                                .size(11.5)
                                .color(theme::TEXT),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Usuń").size(11.0).color(theme::TEXT_MUTED),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                self.config.local_folders.remove(index);
                                self.config.save();
                                rescan = true;
                            }
                        });
                    });
                }

                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.local_folder_input)
                            .desired_width(300.0)
                            .hint_text("/home/ty/Muzyka"),
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Dodaj").size(11.5).color(theme::TEXT))
                                .fill(theme::SURFACE_2)
                                .corner_radius(egui::CornerRadius::same(99)),
                        )
                        .clicked()
                    {
                        let folder = self.local_folder_input.trim().to_string();
                        if !folder.is_empty() && !self.config.local_folders.contains(&folder) {
                            self.config.local_folders.push(folder);
                            self.config.save();
                            self.local_folder_input.clear();
                            rescan = true;
                        }
                    }
                });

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
                    RichText::new("Odtwarzanie lokalne")
                        .size(15.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.add_space(4.0);
                match &self.local_audio {
                    Some(LocalAudio::Ready(name)) => {
                        ui.label(
                            RichText::new(format!(
                                "Urządzenie „{name}” jest zarejestrowane w Spotify — dźwięk wychodzi z tej aplikacji."
                            ))
                            .size(11.5)
                            .color(theme::GREEN),
                        );
                        ui.add_space(6.0);
                        if widgets::ghost_button(ui, "Odtwarzaj tutaj").clicked() {
                            play_here = true;
                        }
                    }
                    Some(LocalAudio::Starting) => {
                        ui.label(
                            RichText::new("Rejestruję urządzenie w Spotify…")
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                    Some(LocalAudio::Failed(message)) => {
                        ui.label(
                            RichText::new(message)
                                .size(11.5)
                                .color(theme::DANGER),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Wymagane: konto Premium i sprawne wyjście audio w systemie. Bez tego Rustify działa jak pilot.",
                            )
                            .size(10.5)
                            .color(theme::TEXT_FAINT),
                        );
                        ui.add_space(6.0);
                        if widgets::ghost_button(ui, "Spróbuj ponownie").clicked() {
                            retry_audio = true;
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new("Nieaktywne (tryb demo albo brak logowania).")
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    }
                }

                ui.add_space(10.0);
                ui.label(
                    RichText::new("Jakość dźwięku")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                let mut bitrate = self.config.bitrate;
                ui.horizontal(|ui| {
                    for (value, label) in [
                        (96u16, "Niska 96 kbps"),
                        (160, "Normalna 160"),
                        (320, "Bardzo wysoka 320"),
                    ] {
                        if ui.radio_value(&mut bitrate, value, label).changed() {
                            self.config.bitrate = bitrate;
                            quality_changed = true;
                        }
                    }
                });

                ui.add_space(4.0);
                if ui
                    .checkbox(&mut self.config.normalise, "Wyrównywanie głośności")
                    .changed()
                {
                    quality_changed = true;
                }
                if ui.checkbox(&mut self.config.gapless, "Gapless").changed() {
                    quality_changed = true;
                }

                ui.add_space(12.0);
                widgets::divider(ui);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "Rustify {} — MIT — nieoficjalny klient Spotify",
                        env!("CARGO_PKG_VERSION")
                    ))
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
        if play_here {
            self.show_settings = false;
            self.transfer_to_self();
        }
        if retry_audio {
            self.start_local_audio();
        }
        if quality_changed {
            self.config.save();
            self.audio.set_quality(self.audio_quality());
        }
        if rescan {
            self.rescan_local();
        }
        if let Some(offline) = offline_changed {
            self.toggle_offline(offline);
        }
        if clear_cache {
            crate::cache::clear();
            self.toast("Pamięć podręczna wyczyszczona.", false);
        }
    }

    /// Rename / re-describe a playlist. The header updates before Spotify answers.
    fn rename_window(&mut self, ctx: &egui::Context) {
        let Some(state) = self.rename.take() else {
            return;
        };

        let mut open = true;
        let mut save = false;
        let mut close = false;
        let mut name = state.name.clone();
        let mut description = state.description.clone();
        let mut public = state.public;

        egui::Window::new("Zmień nazwę i opis")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Nazwa")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(f32::INFINITY)
                        .char_limit(100),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Opis")
                        .size(11.5)
                        .strong()
                        .color(theme::TEXT_FAINT),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .char_limit(300),
                );
                ui.add_space(8.0);
                ui.checkbox(&mut public, RichText::new("Publiczna playlista").size(12.0));
                ui.label(
                    RichText::new(if public {
                        "Każdy z linkiem może ją zobaczyć."
                    } else {
                        "Widoczna tylko dla Ciebie."
                    })
                    .size(10.5)
                    .color(theme::TEXT_FAINT),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Zapisz")
                                    .size(12.5)
                                    .strong()
                                    .color(Color32::BLACK),
                            )
                            .fill(theme::GREEN)
                            .corner_radius(CornerRadius::same(99)),
                        )
                        .clicked()
                    {
                        save = true;
                    }
                    if widgets::ghost_button(ui, "Anuluj").clicked() {
                        close = true;
                    }
                });
            });

        if save && !name.trim().is_empty() {
            self.save_playlist_details(
                &state.playlist_id,
                name.trim(),
                description.trim().to_string(),
                public,
            );
        } else if !save && !close && open {
            // Still editing: put the state back.
            self.rename = Some(RenameState {
                name,
                description,
                public,
                ..state
            });
        } else if save && name.trim().is_empty() {
            self.toast("Nazwa playlisty nie może być pusta.", true);
            self.rename = Some(RenameState {
                name,
                description,
                public,
                ..state
            });
        }
    }

    fn save_playlist_details(
        &mut self,
        playlist_id: &str,
        name: &str,
        description: String,
        public: bool,
    ) {
        let description = if description.is_empty() {
            None
        } else {
            Some(description)
        };

        if let Some(playlist) = self.library.playlist_mut(playlist_id) {
            playlist.name = name.to_string();
            playlist.description = description.clone();
            playlist.public = Some(public);
        }
        if let Some(summary) = self.library.summary_mut(playlist_id) {
            summary.name = name.to_string();
        }

        if self.demo {
            self.toast("Zmieniono nazwę playlisty (tryb demo).", false);
            return;
        }
        let Some(spotify) = self.spotify.clone() else {
            return;
        };
        let id = playlist_id.to_string();
        let new_name = name.to_string();
        self.net.spawn(move |_| {
            match spotify.playlist_set_details(
                &id,
                Some(&new_name),
                description.as_deref(),
                Some(public),
            ) {
                Ok(()) => Some(Event::Done(format!("Zapisano „{new_name}”"))),
                Err(error) => Some(Event::Error(error.to_string())),
            }
        });
    }

    /// The full-screen "now playing" view Spotify opens when you click the cover.
    fn full_player(&mut self, ctx: &egui::Context) {
        if !self.show_full_player {
            return;
        }
        let Some(track) = self.player.track.clone() else {
            self.show_full_player = false;
            return;
        };

        let screen = ctx.content_rect();
        let playing = self.player.is_playing;
        let progress = self.player.progress();
        let position = self.player.position_ms();
        let duration = self.player.duration_ms;
        let liked = track
            .id
            .as_ref()
            .map(|id| self.library.is_track_liked(id))
            .unwrap_or(false);
        let artist_id = track.artists.first().and_then(|artist| artist.id.clone());

        let mut close = false;
        let mut toggle = false;
        let mut next = false;
        let mut previous = false;
        let mut like = false;
        let mut seek: Option<u64> = None;
        let mut open_artist = false;
        let mut toggle_lyrics = false;

        if self.lyrics.visible {
            self.ensure_lyrics();
        }
        let lyrics_visible = self.lyrics.visible;
        let lyrics = self.lyrics.data.clone();
        let lyrics_loading = self.lyrics.loading;
        let lyrics_error = self.lyrics.error.clone();
        let song_position = position as f64 / 1000.0;

        #[allow(deprecated)]
        egui::Area::new(egui::Id::new("rustify-full-player"))
            .fixed_pos(screen.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::BG)
                    .inner_margin(Margin::same(36))
                    .show(ui, |ui| {
                        ui.set_width(screen.width() - 72.0);
                        ui.set_height(screen.height() - 72.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Teraz odtwarzane")
                                    .size(15.0)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::icon_button(
                                    ui,
                                    Icon::Close,
                                    30.0,
                                    theme::TEXT_MUTED,
                                    "Zamknij",
                                )
                                .clicked()
                                {
                                    close = true;
                                }
                                let colour = if lyrics_visible {
                                    theme::GREEN
                                } else {
                                    theme::TEXT_MUTED
                                };
                                if widgets::icon_button(
                                    ui,
                                    Icon::Lyrics,
                                    30.0,
                                    colour,
                                    if lyrics_visible {
                                        "Ukryj tekst utworu"
                                    } else {
                                        "Tekst utworu"
                                    },
                                )
                                .clicked()
                                {
                                    toggle_lyrics = true;
                                }
                            });
                        });

                        let art = ((screen.height() - 320.0).max(160.0)).min(screen.width() * 0.55);
                        ui.vertical_centered(|ui| {
                            if lyrics_visible {
                                let height = (screen.height() * 0.42).clamp(140.0, 420.0);
                                ui.set_max_width(560.0);
                                if let Some(seconds) = now_playing::lyrics_block(
                                    ui,
                                    now_playing::LyricsView {
                                        lyrics: lyrics.as_ref(),
                                        loading: lyrics_loading,
                                        error: lyrics_error.as_deref(),
                                        position: song_position,
                                        max_height: height,
                                        id: "full",
                                    },
                                ) {
                                    seek = Some((seconds.max(0.0) * 1000.0) as u64);
                                }
                            } else {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(art, art),
                                    egui::Sense::hover(),
                                );
                                widgets::paint_cover(
                                    ui.painter(),
                                    rect,
                                    track.art().as_deref(),
                                    &track.name,
                                    10.0,
                                    Some(ui),
                                );
                            }

                            ui.add_space(20.0);
                            ui.label(
                                RichText::new(&track.name)
                                    .size(26.0)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(track.artists_line())
                                    .size(15.0)
                                    .color(theme::TEXT_MUTED),
                            );

                            ui.add_space(18.0);
                            let (_, dragged) = widgets::progress_bar(ui, progress, 420.0, true);
                            if let Some(value) = dragged {
                                seek = Some((value as f64 * duration as f64) as u64);
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    format_duration(position),
                                    format_duration(duration)
                                ))
                                .size(11.5)
                                .color(theme::TEXT_FAINT),
                            );

                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                if widgets::icon_button(
                                    ui,
                                    if liked {
                                        Icon::HeartFilled
                                    } else {
                                        Icon::Heart
                                    },
                                    30.0,
                                    if liked {
                                        theme::GREEN
                                    } else {
                                        theme::TEXT_MUTED
                                    },
                                    "Polub",
                                )
                                .clicked()
                                {
                                    like = true;
                                }
                                if widgets::icon_button(
                                    ui,
                                    Icon::Prev,
                                    30.0,
                                    theme::TEXT,
                                    "Poprzedni",
                                )
                                .clicked()
                                {
                                    previous = true;
                                }
                                if widgets::play_fab(ui, playing, 64.0).clicked() {
                                    toggle = true;
                                }
                                if widgets::icon_button(
                                    ui,
                                    Icon::Next,
                                    30.0,
                                    theme::TEXT,
                                    "Następny",
                                )
                                .clicked()
                                {
                                    next = true;
                                }
                                if widgets::ghost_button(ui, "O artyście").clicked()
                                    && artist_id.is_some()
                                {
                                    open_artist = true;
                                }
                            });
                        });
                    });
            });

        if close {
            self.show_full_player = false;
        }
        if toggle_lyrics {
            self.lyrics.visible = !self.lyrics.visible;
            if self.lyrics.visible {
                self.ensure_lyrics();
            }
        }
        if toggle {
            self.toggle_play();
        }
        if next {
            self.next_track();
        }
        if previous {
            self.previous_track();
        }
        if like {
            self.toggle_like_track(&track);
        }
        if let Some(position) = seek {
            self.seek_to(position);
        }
        if open_artist {
            if let Some(id) = artist_id {
                self.open_artist(id);
                self.show_full_player = false;
            }
        }
    }

    /// Spotify's "Skróty klawiszowe" help dialog.
    fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.show_shortcuts {
            return;
        }
        let mut open = true;

        egui::Window::new("Skróty klawiszowe")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                let rows: [(&str, &[(&str, &str)]); 3] = [
                    (
                        "Odtwarzanie",
                        &[
                            ("Spacja", "Pauza / graj"),
                            ("← / →", "Przewiń o 5 sekund"),
                            ("Ctrl + ← / →", "Poprzedni / następny utwór"),
                        ],
                    ),
                    (
                        "Nawigacja",
                        &[
                            ("Ctrl + F", "Szukaj"),
                            ("Esc", "Zamknij okno albo wyszukiwanie"),
                            ("Ctrl + /", "Ta pomoc"),
                        ],
                    ),
                    (
                        "Widok",
                        &[
                            ("Klik w okładkę", "Pełny widok „Teraz odtwarzane”"),
                            ("?", "Ta pomoc"),
                        ],
                    ),
                ];

                for (section, items) in rows {
                    ui.label(
                        RichText::new(section)
                            .size(12.0)
                            .strong()
                            .color(theme::TEXT_FAINT),
                    );
                    ui.add_space(2.0);
                    for (keys, description) in items {
                        ui.horizontal(|ui| {
                            let badge = egui::Button::new(
                                RichText::new(*keys)
                                    .monospace()
                                    .size(11.5)
                                    .color(theme::TEXT),
                            )
                            .fill(theme::SURFACE_2)
                            .stroke(Stroke::new(1.0, theme::BORDER))
                            .corner_radius(CornerRadius::same(5));
                            ui.add(badge);
                            ui.label(
                                RichText::new(*description)
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                        ui.add_space(2.0);
                    }
                    ui.add_space(8.0);
                }
            });

        self.show_shortcuts = open;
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
                                    RichText::new("aktywne").size(10.5).color(theme::GREEN),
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

    #[allow(deprecated)]
    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|toast| toast.age() < 6.0);
        if self.toasts.is_empty() {
            return;
        }

        egui::Area::new(egui::Id::new("rustify-toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-20.0, -108.0))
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

/// The colour wash at the top of a playlist / album / artist page.
fn paint_header_gradient(ui: &mut egui::Ui, color: Color32) {
    let start = ui.cursor().min;
    let width = ui.available_width();
    if width < 1.0 {
        return;
    }
    let rect = egui::Rect::from_min_size(start, egui::vec2(width, 340.0));
    let height = 340.0;
    let steps = 32;
    for step in 0..steps {
        let t0 = step as f32 / steps as f32;
        let t1 = (step + 1) as f32 / steps as f32;
        let band = egui::Rect::from_min_max(
            egui::Pos2::new(rect.left(), rect.top() + height * t0),
            egui::Pos2::new(rect.right(), rect.top() + height * t1),
        );
        ui.painter().rect_filled(
            band,
            CornerRadius::ZERO,
            theme::mix(color, theme::SURFACE, t0),
        );
    }
}

impl eframe::App for Rustify {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.remember_window(&ctx);
        self.handle_events();
        self.maybe_poll_playback();
        self.poll_local();

        if !ctx.egui_wants_keyboard_input()
            && ctx.input(|input| input.key_pressed(egui::Key::Space))
        {
            if self.profile.is_some() {
                self.toggle_play();
            }
        }

        if self.profile.is_none() {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(theme::BG))
                .show(ui, |ui| self.login_screen(ui));
        } else {
            egui::Panel::top("rustify-top")
                .exact_size(60.0)
                .frame(
                    Frame::new()
                        .fill(theme::BG)
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| self.top_bar(ui));

            egui::Panel::bottom("rustify-player")
                .exact_size(88.0)
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(0x05, 0x05, 0x05))
                        .stroke(Stroke::new(1.0, theme::BORDER))
                        .inner_margin(Margin::symmetric(14, 8)),
                )
                .show(ui, |ui| self.player_bar(ui));

            egui::Panel::left("rustify-sidebar")
                .exact_size(SIDEBAR_WIDTH)
                .frame(
                    Frame::new()
                        .fill(theme::SURFACE)
                        .corner_radius(CornerRadius::same(8))
                        .outer_margin(Margin {
                            left: 8,
                            right: 4,
                            top: 0,
                            bottom: 8,
                        })
                        .inner_margin(Margin::symmetric(12, 10)),
                )
                .show(ui, |ui| self.sidebar(ui));

            // The panel slides in and out instead of popping, like Spotify's.
            #[allow(deprecated)]
            let panel_t = ctx.animate_bool_with_time(
                egui::Id::new("rustify-now-playing-slide"),
                self.show_right_panel,
                0.18,
            );
            if panel_t > 0.02 {
                egui::Panel::right("rustify-now-playing")
                    .exact_size((RIGHT_PANEL_WIDTH * panel_t).max(32.0))
                    .resizable(false)
                    .frame(
                        Frame::new()
                            .fill(theme::SURFACE)
                            .corner_radius(CornerRadius::same(8))
                            .outer_margin(Margin {
                                left: 4,
                                right: 8,
                                top: 0,
                                bottom: 8,
                            })
                            .inner_margin(Margin::symmetric(12, 10)),
                    )
                    .show(ui, |ui| {
                        // While sliding, keep the content out of the way.
                        if RIGHT_PANEL_WIDTH * panel_t > 170.0 {
                            self.right_panel(ui);
                        }
                    });
            }

            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(theme::SURFACE)
                        .corner_radius(CornerRadius::same(8))
                        .outer_margin(Margin {
                            left: 4,
                            right: 8,
                            top: 0,
                            bottom: 8,
                        })
                        .inner_margin(Margin::symmetric(18, 0)),
                )
                .show(ui, |ui| self.content(ui));
        }

        self.settings_window(&ctx);
        self.rename_window(&ctx);
        self.shortcuts_window(&ctx);
        self.full_player(&ctx);
        self.devices_window(&ctx);
        self.toasts(&ctx);

        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
