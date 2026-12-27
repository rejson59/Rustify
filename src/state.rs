//! Application state: navigation, the player model and per-view caches.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::lyrics::Lyrics;
use crate::spotify::models::{
    Album, Artist, Device, Episode, PlaybackState, Playlist, SearchResults, Show, Track,
};

// ------------------------------------------------------------------ navigation

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Home,
    Search,
    Library,
    Playlist(String),
    Album(String),
    Artist(String),
    Show(String),
    Liked,
    /// The user's own profile page.
    Profile,
}

impl View {
    pub fn is_playlist(&self, id: &str) -> bool {
        matches!(self, View::Playlist(current) if current == id)
    }

    /// Stable string used to remember the last screen in `config.json`.
    pub fn key(&self) -> String {
        match self {
            View::Home => "home".to_string(),
            View::Search => "search".to_string(),
            View::Library => "library".to_string(),
            View::Liked => "liked".to_string(),
            View::Profile => "profile".to_string(),
            View::Playlist(id) => format!("playlist:{id}"),
            View::Album(id) => format!("album:{id}"),
            View::Artist(id) => format!("artist:{id}"),
            View::Show(id) => format!("show:{id}"),
        }
    }

    /// Inverse of [`View::key`]; unknown values fall back to Home.
    pub fn from_key(key: &str) -> View {
        match key.split_once(':') {
            Some(("playlist", id)) if !id.is_empty() => View::Playlist(id.to_string()),
            Some(("album", id)) if !id.is_empty() => View::Album(id.to_string()),
            Some(("artist", id)) if !id.is_empty() => View::Artist(id.to_string()),
            Some(("show", id)) if !id.is_empty() => View::Show(id.to_string()),
            _ => match key {
                "search" => View::Search,
                "library" => View::Library,
                "liked" => View::Liked,
                "profile" => View::Profile,
                _ => View::Home,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Nav {
    stack: Vec<View>,
    index: usize,
}

impl Default for Nav {
    fn default() -> Self {
        Self {
            stack: vec![View::Home],
            index: 0,
        }
    }
}

impl Nav {
    /// Start history at `view` (used to restore the last screen).
    pub fn start_at(&mut self, view: View) {
        self.stack = vec![view];
        self.index = 0;
    }

    pub fn current(&self) -> View {
        self.stack.get(self.index).cloned().unwrap_or(View::Home)
    }

    pub fn open(&mut self, view: View) {
        if self.current() == view {
            return;
        }
        self.stack.truncate(self.index + 1);
        self.stack.push(view);
        self.index = self.stack.len() - 1;
        if self.stack.len() > 64 {
            self.stack.remove(0);
            self.index = self.index.saturating_sub(1);
        }
    }

    /// Replace the current entry (e.g. switching tabs instead of stacking them).
    pub fn replace(&mut self, view: View) {
        if let Some(slot) = self.stack.get_mut(self.index) {
            *slot = view;
        } else {
            self.stack.push(view);
            self.index = 0;
        }
    }

    pub fn back(&mut self) -> bool {
        if self.index > 0 {
            self.index -= 1;
            true
        } else {
            false
        }
    }

    pub fn forward(&mut self) -> bool {
        if self.index + 1 < self.stack.len() {
            self.index += 1;
            true
        } else {
            false
        }
    }

    pub fn can_back(&self) -> bool {
        self.index > 0
    }

    pub fn can_forward(&self) -> bool {
        self.index + 1 < self.stack.len()
    }
}

// ---------------------------------------------------------------------- player

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Off,
    Context,
    Track,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Repeat::Off => Repeat::Context,
            Repeat::Context => Repeat::Track,
            Repeat::Track => Repeat::Off,
        }
    }

    pub fn as_api(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::Context => "context",
            Repeat::Track => "track",
        }
    }

    pub fn from_api(value: &str) -> Self {
        match value {
            "context" => Repeat::Context,
            "track" => Repeat::Track,
            _ => Repeat::Off,
        }
    }
}

pub struct Player {
    pub track: Option<Track>,
    pub is_playing: bool,
    pub duration_ms: u64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub device: Option<Device>,
    pub volume: f32,
    /// When `anchor_ms` was true: used to interpolate the position smoothly
    /// between the (rare) `/me/player` polls.
    anchor: Instant,
    anchor_ms: u64,
    /// Non-empty while the user drags the seek bar.
    pub scrubbing: Option<f32>,
    pub has_device: bool,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            track: None,
            is_playing: false,
            duration_ms: 0,
            shuffle: false,
            repeat: Repeat::Off,
            device: None,
            volume: 0.7,
            anchor: Instant::now(),
            anchor_ms: 0,
            scrubbing: None,
            has_device: false,
        }
    }
}

impl Player {
    pub fn position_ms(&self) -> u64 {
        let base = self.anchor_ms;
        let elapsed = self.anchor.elapsed().as_millis() as u64;
        let position = if self.is_playing {
            base.saturating_add(elapsed)
        } else {
            base
        };
        if self.duration_ms > 0 {
            position.min(self.duration_ms)
        } else {
            position
        }
    }

    pub fn progress(&self) -> f32 {
        if self.duration_ms == 0 {
            return 0.0;
        }
        (self.position_ms() as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
    }

    pub fn set_position(&mut self, position_ms: u64) {
        self.anchor = Instant::now();
        self.anchor_ms = position_ms.min(self.duration_ms);
    }

    pub fn apply(&mut self, state: Option<PlaybackState>) {
        match state {
            Some(state) => {
                self.has_device = true;
                self.is_playing = state.is_playing;
                self.shuffle = state.shuffle_state;
                self.repeat = Repeat::from_api(&state.repeat_state);

                if let Some(device) = state.device.clone() {
                    if let Some(volume) = device.volume_percent {
                        self.volume = (volume as f32 / 100.0).clamp(0.0, 1.0);
                    }
                    self.device = Some(device);
                }

                if let Some(track) = state.item.clone() {
                    self.duration_ms = track.duration_ms;
                    self.track = Some(track);
                }

                self.anchor = Instant::now();
                self.anchor_ms = state.progress_ms;
            }
            None => {
                self.has_device = false;
                self.is_playing = false;
                self.track = None;
                self.duration_ms = 0;
                self.device = None;
                self.anchor = Instant::now();
                self.anchor_ms = 0;
            }
        }
    }

    pub fn current_track_id(&self) -> Option<String> {
        self.track.as_ref().and_then(|track| track.id.clone())
    }
}

// ---------------------------------------------------------------- view caches

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibraryFilter {
    Playlists,
    Albums,
    Artists,
    Podcasts,
    /// Files from the folders picked in the settings ("Utwory lokalne").
    Local,
}

/// Which releases the artist page shows ("Albumy" / "Single i EP-ki" / "Kompilacje").
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum DiscographyTab {
    #[default]
    All,
    Albums,
    Singles,
    Compilations,
}

impl DiscographyTab {
    pub fn label(self) -> &'static str {
        match self {
            DiscographyTab::All => "Wszystko",
            DiscographyTab::Albums => "Albumy",
            DiscographyTab::Singles => "Single i EP-ki",
            DiscographyTab::Compilations => "Kompilacje",
        }
    }

    pub fn matches(self, album_type: Option<&str>) -> bool {
        let kind = album_type.unwrap_or("album").to_ascii_lowercase();
        match self {
            DiscographyTab::All => true,
            DiscographyTab::Albums => kind == "album",
            DiscographyTab::Singles => kind == "single",
            DiscographyTab::Compilations => kind == "compilation",
        }
    }

    pub const ALL: [DiscographyTab; 4] = [
        DiscographyTab::All,
        DiscographyTab::Albums,
        DiscographyTab::Singles,
        DiscographyTab::Compilations,
    ];
}

/// Order of the artist's releases.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum DiscographySort {
    #[default]
    Newest,
    Oldest,
    Alphabetical,
}

impl DiscographySort {
    pub fn label(self) -> &'static str {
        match self {
            DiscographySort::Newest => "Najnowsze",
            DiscographySort::Oldest => "Najstarsze",
            DiscographySort::Alphabetical => "Alfabetycznie",
        }
    }

    pub const ALL: [DiscographySort; 3] = [
        DiscographySort::Newest,
        DiscographySort::Oldest,
        DiscographySort::Alphabetical,
    ];
}

/// How the rows of a playlist are ordered (Spotify's "Sortuj według").
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaylistSort {
    /// The order Spotify itself stores (drag & drop order).
    #[default]
    Custom,
    Title,
    Artist,
    Album,
    /// Newest addition first.
    Added,
}

impl PlaylistSort {
    pub fn label(self) -> &'static str {
        match self {
            PlaylistSort::Custom => "Własna kolejność",
            PlaylistSort::Title => "Tytuł",
            PlaylistSort::Artist => "Artysta",
            PlaylistSort::Album => "Album",
            PlaylistSort::Added => "Data dodania",
        }
    }

    pub const ALL: [PlaylistSort; 5] = [
        PlaylistSort::Custom,
        PlaylistSort::Title,
        PlaylistSort::Artist,
        PlaylistSort::Album,
        PlaylistSort::Added,
    ];
}

/// How "Twoja biblioteka" is ordered (Spotify's "Ostatnio dodane / Alfabetycznie / Twórca").
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibrarySort {
    Recent,
    Alphabetical,
    Creator,
}

impl Default for LibrarySort {
    fn default() -> Self {
        LibrarySort::Recent
    }
}

impl LibrarySort {
    pub fn label(self) -> &'static str {
        match self {
            LibrarySort::Recent => "Ostatnio dodane",
            LibrarySort::Alphabetical => "Alfabetycznie",
            LibrarySort::Creator => "Twórca",
        }
    }

    pub const ALL: [LibrarySort; 3] = [
        LibrarySort::Recent,
        LibrarySort::Alphabetical,
        LibrarySort::Creator,
    ];
}

impl Default for LibraryFilter {
    fn default() -> Self {
        Self::Playlists
    }
}

#[derive(Default)]
pub struct Library {
    pub playlists: Vec<Playlist>,
    pub details: HashMap<String, Playlist>,
    pub albums: Vec<Album>,
    pub album_details: HashMap<String, Album>,
    pub artists: Vec<Artist>,
    pub artist_details: HashMap<String, Artist>,
    pub artist_top_tracks: HashMap<String, Vec<Track>>,
    pub artist_albums: HashMap<String, Vec<Album>>,
    pub shows: Vec<Show>,
    pub show_details: HashMap<String, Show>,
    pub liked: Option<Vec<Track>>,
    /// Episodes saved to the library ("Zapisane odcinki" in the Podcasty filter).
    pub saved_episodes: Vec<Episode>,
    /// "Utwory lokalne" — scanned from the user's own folders.
    pub local_tracks: Vec<Track>,
    pub local_scanning: bool,
    /// Ids the user follows / has saved, so buttons can show the right state.
    pub followed_ids: HashSet<String>,
    pub saved_album_ids: HashSet<String>,
    /// Podcasts the user follows and episodes saved to the library.
    pub followed_show_ids: HashSet<String>,
    pub saved_episode_ids: HashSet<String>,
    pub filter: LibraryFilter,
    pub sort: LibrarySort,
    pub loading_playlists: bool,
    pub loading_liked: bool,
    pub loading_albums: bool,
    pub loading_artists: bool,
    pub loading_shows: bool,
}

impl Library {
    pub fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.details.get(id)
    }

    pub fn playlist_mut(&mut self, id: &str) -> Option<&mut Playlist> {
        self.details.get_mut(id)
    }

    /// The playlist as the sidebar knows it (used when a detail page is not
    /// loaded yet and we still want to edit it).
    pub fn summary_mut(&mut self, id: &str) -> Option<&mut Playlist> {
        self.playlists.iter_mut().find(|playlist| playlist.id == id)
    }

    pub fn summary(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|playlist| playlist.id == id)
    }

    pub fn album(&self, id: &str) -> Option<&Album> {
        self.album_details.get(id)
    }

    pub fn artist(&self, id: &str) -> Option<&Artist> {
        self.artist_details.get(id)
    }

    pub fn show(&self, id: &str) -> Option<&Show> {
        self.show_details.get(id)
    }

    pub fn is_artist_followed(&self, id: &str) -> bool {
        self.followed_ids.contains(id)
    }

    pub fn is_show_followed(&self, id: &str) -> bool {
        self.followed_show_ids.contains(id)
    }

    pub fn is_episode_saved(&self, id: &str) -> bool {
        self.saved_episode_ids.contains(id)
    }

    pub fn is_album_saved(&self, id: &str) -> bool {
        self.saved_album_ids.contains(id)
    }

    /// Playlists/albums/shows ordered the way the sidebar should show them.
    pub fn ordered_playlists(&self) -> Vec<&Playlist> {
        let mut items: Vec<&Playlist> = self.playlists.iter().collect();
        match self.sort {
            LibrarySort::Recent => {}
            LibrarySort::Alphabetical => {
                items.sort_by_key(|item| item.name.to_lowercase());
            }
            LibrarySort::Creator => {
                items.sort_by_key(|item| item.owner.name().to_lowercase());
            }
        }
        items
    }

    pub fn ordered_albums(&self) -> Vec<&Album> {
        let mut items: Vec<&Album> = self.albums.iter().collect();
        match self.sort {
            LibrarySort::Recent => {}
            LibrarySort::Alphabetical => {
                items.sort_by_key(|item| item.name.to_lowercase());
            }
            LibrarySort::Creator => {
                items.sort_by_key(|item| item.artists_line().to_lowercase());
            }
        }
        items
    }

    pub fn ordered_artists(&self) -> Vec<&Artist> {
        let mut items: Vec<&Artist> = self.artists.iter().collect();
        match self.sort {
            LibrarySort::Recent => {}
            LibrarySort::Alphabetical | LibrarySort::Creator => {
                items.sort_by_key(|item| item.name.to_lowercase());
            }
        }
        items
    }

    pub fn ordered_shows(&self) -> Vec<&Show> {
        let mut items: Vec<&Show> = self.shows.iter().collect();
        match self.sort {
            LibrarySort::Recent => {}
            LibrarySort::Alphabetical | LibrarySort::Creator => {
                items.sort_by_key(|item| item.name.to_lowercase());
            }
        }
        items
    }

    /// Every track we know about that the user liked, as a set of ids.
    pub fn liked_ids(&self) -> std::collections::HashSet<String> {
        self.liked
            .as_ref()
            .map(|tracks| tracks.iter().filter_map(|track| track.id.clone()).collect())
            .unwrap_or_default()
    }

    pub fn is_track_liked(&self, id: &str) -> bool {
        self.liked
            .as_ref()
            .map(|tracks| tracks.iter().any(|track| track.id.as_deref() == Some(id)))
            .unwrap_or(false)
    }
}

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub submitted: String,
    pub results: Option<SearchResults>,
    pub loading: bool,
}

#[derive(Default)]
pub struct Home {
    pub recent: Vec<Track>,
    /// `/me/top/tracks` and `/me/top/artists`, filled once a session.
    pub top_tracks: Vec<Track>,
    pub top_artists: Vec<Artist>,
    pub new_releases: Vec<Album>,
    pub loaded: bool,
}

/// The "Tekst utworu" panel: LRCLIB lyrics for the track that is playing.
#[derive(Default)]
pub struct LyricsState {
    /// Id of the track the current answer belongs to.
    pub track_id: Option<String>,
    pub loading: bool,
    pub data: Option<Lyrics>,
    pub error: Option<String>,
    /// Whether the panel replaces the cover in the now-playing view.
    pub visible: bool,
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub created: Instant,
}

impl Toast {
    pub fn new(text: impl Into<String>, error: bool) -> Self {
        Self {
            text: text.into(),
            error,
            created: Instant::now(),
        }
    }

    pub fn age(&self) -> f32 {
        self.created.elapsed().as_secs_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_remembers_back_and_forward() {
        let mut nav = Nav::default();
        assert_eq!(nav.current(), View::Home);

        nav.open(View::Search);
        nav.open(View::Playlist("abc".to_string()));
        assert!(nav.can_back());

        nav.back();
        assert_eq!(nav.current(), View::Search);
        nav.back();
        assert_eq!(nav.current(), View::Home);
        assert!(!nav.can_back());

        nav.forward();
        assert_eq!(nav.current(), View::Search);
    }

    #[test]
    fn opening_something_new_drops_the_forward_history() {
        let mut nav = Nav::default();
        nav.open(View::Search);
        nav.back();
        assert!(nav.can_forward());

        nav.open(View::Library);
        assert!(!nav.can_forward());
        assert_eq!(nav.current(), View::Library);
    }

    #[test]
    fn repeat_mode_cycles_off_context_track() {
        assert_eq!(Repeat::Off.next(), Repeat::Context);
        assert_eq!(Repeat::Context.next(), Repeat::Track);
        assert_eq!(Repeat::Track.next(), Repeat::Off);
        assert_eq!(Repeat::from_api("context"), Repeat::Context);
        assert_eq!(Repeat::from_api("nonsense"), Repeat::Off);
    }

    #[test]
    fn playback_position_is_interpolated_and_clamped() {
        let mut player = Player::default();
        player.duration_ms = 1_000;
        player.is_playing = true;
        player.set_position(500);

        let position = player.position_ms();
        assert!((500..560).contains(&position));
        assert!((0.5..0.56).contains(&player.progress()));

        player.set_position(5_000);
        assert_eq!(player.position_ms(), 1_000);
        assert_eq!(player.progress(), 1.0);
    }

    #[test]
    fn an_empty_playback_state_clears_the_player() {
        let mut player = Player::default();
        player.is_playing = true;
        player.apply(None);
        assert!(!player.is_playing);
        assert!(player.track.is_none());
        assert_eq!(player.progress(), 0.0);
    }
}
