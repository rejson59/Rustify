//! JSON models for the bits of the Spotify Web API that Rustify uses.
//!
//! Spotify likes to omit fields (especially in playlists and search results),
//! so almost everything is optional or `#[serde(default)]`.

use serde::Deserialize;

/// A single album cover / artist picture, in one of several sizes.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Image {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

impl Image {
    /// The best looking URL: Spotify returns images biggest first.
    pub fn best(images: &[Image]) -> Option<String> {
        images
            .iter()
            .find(|image| !image.url.is_empty())
            .map(|image| image.url.clone())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Artist {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub followers: Option<Followers>,
    #[serde(default)]
    pub popularity: Option<u32>,
    /// Only present on `/artists/{id}/top-tracks`.
    #[serde(default)]
    pub uri: String,
}

impl Artist {
    pub fn play_uri(&self) -> String {
        if !self.uri.is_empty() {
            self.uri.clone()
        } else {
            format!("spotify:artist:{}", self.id.clone().unwrap_or_default())
        }
    }

    pub fn genres_line(&self) -> String {
        self.genres
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

impl Artist {
    pub fn art(&self) -> Option<String> {
        Image::best(&self.images)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Album {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub artists: Vec<Artist>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub total_tracks: Option<u32>,
    #[serde(default)]
    pub album_type: Option<String>,
    #[serde(default)]
    pub uri: String,
    /// Only present on `/albums/{id}`.
    #[serde(default)]
    pub tracks: Option<Page<Track>>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub copyrights: Vec<Copyright>,
    #[serde(default)]
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Copyright {
    #[serde(default)]
    pub text: String,
}

impl Album {
    pub fn art(&self) -> Option<String> {
        Image::best(&self.images)
    }

    pub fn artists_line(&self) -> String {
        self.artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `spotify:album:<id>` (Spotify does not always include `uri`)
    pub fn play_uri(&self) -> String {
        if !self.uri.is_empty() {
            self.uri.clone()
        } else {
            format!("spotify:album:{}", self.id.clone().unwrap_or_default())
        }
    }

    /// The track list of `/albums/{id}`, with the album attached to each track
    /// so the UI can render covers and album names.
    pub fn track_list(&self) -> Vec<Track> {
        let Some(tracks) = &self.tracks else {
            return Vec::new();
        };
        tracks
            .items
            .iter()
            .cloned()
            .map(|mut track| {
                if track.album.is_none() {
                    track.album = Some(Album {
                        id: self.id.clone(),
                        name: self.name.clone(),
                        images: self.images.clone(),
                        artists: self.artists.clone(),
                        release_date: self.release_date.clone(),
                        total_tracks: self.total_tracks,
                        album_type: self.album_type.clone(),
                        uri: self.play_uri(),
                        tracks: None,
                        label: None,
                        copyrights: Vec::new(),
                        genres: Vec::new(),
                    });
                }
                if track.artists.is_empty() {
                    track.artists = self.artists.clone();
                }
                track
            })
            .collect()
    }

    pub fn kind_label(&self) -> &'static str {
        match self.album_type.as_deref() {
            Some("single") => "Singel",
            Some("compilation") => "Kompilacja",
            _ => "Album",
        }
    }

    pub fn year(&self) -> Option<String> {
        self.release_date
            .as_ref()
            .and_then(|date| date.get(0..4).map(|year| year.to_string()))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub artists: Vec<Artist>,
    #[serde(default)]
    pub album: Option<Album>,
    #[serde(default)]
    pub track_number: u32,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub is_playable: Option<bool>,
}

impl Track {
    /// `"Artist A, Artist B"`
    pub fn artists_line(&self) -> String {
        if self.artists.is_empty() {
            String::new()
        } else {
            self.artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    pub fn art(&self) -> Option<String> {
        self.album.as_ref().and_then(|album| album.art())
    }

    pub fn album_name(&self) -> String {
        self.album
            .as_ref()
            .map(|album| album.name.clone())
            .unwrap_or_default()
    }

    /// `"3:45"`
    pub fn duration_label(&self) -> String {
        format_duration(self.duration_ms)
    }
}

/// `330_000` -> `"5:30"`, `3_723_000` -> `"1:02:03"`
pub fn format_duration(ms: u64) -> String {
    let total = ms / 1000;
    let seconds = total % 60;
    let minutes = (total / 60) % 60;
    let hours = total / 3600;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// `4_320_000` -> `"1 godz. 12 min"`, `217_000` -> `"3 min 37 s"`
pub fn format_total(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours} godz. {minutes} min")
    } else if minutes > 0 {
        format!("{minutes} min {} s", total_seconds % 60)
    } else {
        format!("{} s", total_seconds)
    }
}

/// `"2026-03-14T10:12:00Z"` -> `"14 mar 2026"`
pub fn format_added(value: &str) -> String {
    const MONTHS: [&str; 12] = [
        "sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru",
    ];
    let date = value.get(0..10).unwrap_or("");
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    let Ok(month_index) = month.parse::<usize>() else {
        return String::new();
    };
    let Ok(day) = day.parse::<u32>() else {
        return String::new();
    };
    let month_name = MONTHS
        .get(month_index.saturating_sub(1))
        .copied()
        .unwrap_or("");
    format!("{day} {month_name} {year}")
}

/// Spotify's cursor/offset paging wrapper.
///
/// The explicit `bound` matters: serde's derive adds a `T: Default` bound on
/// its own (because of the `#[serde(default)]` field attributes), which then
/// leaks into `DeserializeOwned` and breaks generic callers.
#[derive(Debug, Clone, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct Page<T> {
    #[serde(default)]
    pub items: Vec<T>,
    #[serde(default)]
    pub total: Option<u32>,
    #[serde(default)]
    pub next: Option<String>,
}

// Hand-written so `Page<T>` stays `Default` without forcing `T: Default`
// (which would otherwise leak into the `Deserialize` impl).
impl<T> Default for Page<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: None,
            next: None,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Owner {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl Owner {
    pub fn name(&self) -> String {
        self.display_name
            .clone()
            .or_else(|| self.id.clone())
            .unwrap_or_else(|| "Spotify".to_string())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlaylistTrack {
    #[serde(default)]
    pub track: Option<Track>,
    #[serde(default)]
    pub added_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlaylistTracks {
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub items: Vec<PlaylistTrack>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Playlist {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub owner: Owner,
    #[serde(default)]
    pub tracks: Option<PlaylistTracks>,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub snapshot_id: Option<String>,
    /// `None` when Spotify does not say (e.g. playlists you do not own).
    #[serde(default)]
    pub public: Option<bool>,
}

impl Playlist {
    pub fn art(&self) -> Option<String> {
        Image::best(&self.images)
    }

    pub fn track_count(&self) -> u32 {
        self.tracks.as_ref().map(|tracks| tracks.total).unwrap_or(0)
    }

    /// The tracks that actually exist (playlists can contain removed items).
    pub fn tracks(&self) -> Vec<Track> {
        self.tracks
            .as_ref()
            .map(|tracks| {
                tracks
                    .items
                    .iter()
                    .filter_map(|item| item.track.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn uri(&self) -> String {
        if self.uri.is_empty() {
            format!("spotify:playlist:{}", self.id)
        } else {
            self.uri.clone()
        }
    }

    /// Tracks together with the "added at" timestamps Spotify sends with them.
    pub fn track_rows(&self) -> Vec<(Track, Option<String>)> {
        self.tracks
            .as_ref()
            .map(|tracks| {
                tracks
                    .items
                    .iter()
                    .filter_map(|item| {
                        item.track
                            .clone()
                            .map(|track| (track, item.added_at.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Followers {
    #[serde(default)]
    pub total: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct UserProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub product: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub followers: Followers,
}

impl UserProfile {
    pub fn name(&self) -> String {
        self.display_name
            .clone()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| self.id.clone())
    }

    pub fn art(&self) -> Option<String> {
        Image::best(&self.images)
    }

    pub fn is_premium(&self) -> bool {
        self.product
            .as_deref()
            .map(|product| product.eq_ignore_ascii_case("premium"))
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Device {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub volume_percent: Option<u32>,
}

impl Device {
    /// A small unicode-free icon hint used by the UI.
    pub fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            "Computer" => "Komputer",
            "Smartphone" => "Telefon",
            "Speaker" => "Głośnik",
            "TV" => "Telewizor",
            "Tablet" => "Tablet",
            "Game Console" => "Konsola",
            "CastAudio" | "CastVideo" => "Chromecast",
            "Automobile" => "Samochód",
            _ => "Urządzenie",
        }
    }
}

/// `/v1/me/player` — what is currently playing, and where.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlaybackState {
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default)]
    pub progress_ms: u64,
    #[serde(default)]
    pub item: Option<Track>,
    #[serde(default)]
    pub device: Option<Device>,
    #[serde(default)]
    pub shuffle_state: bool,
    #[serde(default)]
    pub repeat_state: String,
    #[serde(default)]
    pub currently_playing_type: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchResults {
    #[serde(default)]
    pub tracks: Option<Page<Track>>,
    #[serde(default)]
    pub playlists: Option<Page<Playlist>>,
    #[serde(default)]
    pub albums: Option<Page<Album>>,
    #[serde(default)]
    pub artists: Option<Page<Artist>>,
    #[serde(default)]
    pub shows: Option<Page<Show>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NewReleases {
    #[serde(default)]
    pub albums: Page<Album>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlayHistory {
    #[serde(default)]
    pub track: Track,
    #[serde(default)]
    pub played_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RecentlyPlayed {
    #[serde(default)]
    pub items: Vec<PlayHistory>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SavedAlbum {
    #[serde(default)]
    pub added_at: Option<String>,
    #[serde(default)]
    pub album: Option<Album>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FollowedArtists {
    #[serde(default)]
    pub artists: Option<Page<Artist>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TopTracks {
    #[serde(default)]
    pub tracks: Vec<Track>,
}

/// `/me/player/queue`
#[derive(Debug, Clone, Default, Deserialize)]
pub struct QueueState {
    #[serde(default)]
    pub currently_playing: Option<Track>,
    #[serde(default)]
    pub queue: Vec<Track>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SavedTrack {
    #[serde(default)]
    pub added_at: Option<String>,
    #[serde(default)]
    pub track: Track,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_formatted_like_spotify() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(59_000), "0:59");
        assert_eq!(format_duration(217_000), "3:37");
        assert_eq!(format_duration(3_723_000), "1:02:03");
    }

    #[test]
    fn a_playlist_summary_still_knows_its_track_count() {
        let playlist: Playlist =
            serde_json::from_str(r#"{"id":"x","name":"X","tracks":{"total":7}}"#).unwrap();
        assert_eq!(playlist.track_count(), 7);
        assert!(playlist.tracks().is_empty());
    }

    #[test]
    fn removed_tracks_inside_a_playlist_are_skipped() {
        let playlist: Playlist = serde_json::from_str(
            r#"{"id":"x","name":"X","tracks":{"total":2,"items":[{"track":null},{"track":{"name":"A"}}]}}"#,
        )
        .unwrap();
        let tracks = playlist.tracks();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].name, "A");
    }

    #[test]
    fn search_results_tolerate_missing_sections() {
        let results: SearchResults = serde_json::from_str(r#"{"tracks":{"items":[]}}"#).unwrap();
        assert!(results.albums.is_none());
        assert!(results.tracks.unwrap().items.is_empty());
    }

    #[test]
    fn profile_falls_back_to_the_spotify_id() {
        let profile: UserProfile =
            serde_json::from_str(r#"{"id":"abc","product":"premium"}"#).unwrap();
        assert_eq!(profile.name(), "abc");
        assert!(profile.is_premium());
    }
}

// ------------------------------------------------------------------- podcasts

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SavedEpisode {
    #[serde(default)]
    pub episode: Option<Episode>,
    #[serde(default)]
    pub added_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SavedShow {
    #[serde(default)]
    pub added_at: Option<String>,
    #[serde(default)]
    pub show: Option<Show>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Show {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub total_episodes: Option<u32>,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub media_type: Option<String>,
    #[serde(default)]
    pub episodes: Option<Page<Episode>>,
}

impl Show {
    pub fn art(&self) -> Option<String> {
        Image::best(&self.images)
    }

    pub fn play_uri(&self) -> String {
        if self.uri.is_empty() {
            format!("spotify:show:{}", self.id.clone().unwrap_or_default())
        } else {
            self.uri.clone()
        }
    }

    pub fn episodes_list(&self) -> Vec<Episode> {
        self.episodes
            .as_ref()
            .map(|page| page.items.clone())
            .unwrap_or_default()
    }

    pub fn kind_label(&self) -> &'static str {
        match self.media_type.as_deref() {
            Some("audio") | None => "Podcast",
            Some("mixed") => "Podcast",
            _ => "Podcast",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ResumePoint {
    #[serde(default)]
    pub fully_played: bool,
    #[serde(default)]
    pub resume_position_ms: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Episode {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub images: Vec<Image>,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub episode_number: Option<u32>,
    #[serde(default)]
    pub show: Option<Box<Show>>,
    #[serde(default)]
    pub resume_point: Option<ResumePoint>,
}

impl Episode {
    /// How much of the episode is already listened to (`0.0..=1.0`), if any.
    pub fn progress(&self) -> Option<f32> {
        let resume = self.resume_point.as_ref()?;
        if resume.resume_position_ms == 0 || self.duration_ms == 0 {
            return Some(if resume.fully_played { 1.0 } else { 0.0 });
        }
        Some((resume.resume_position_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0))
    }

    /// Where playback should start: the resume point, or the beginning.
    pub fn start_position_ms(&self) -> u64 {
        match self.resume_point.as_ref() {
            Some(resume) if !resume.fully_played => resume.resume_position_ms,
            _ => 0,
        }
    }

    pub fn is_partially_played(&self) -> bool {
        self.resume_point
            .as_ref()
            .map(|resume| !resume.fully_played && resume.resume_position_ms > 0)
            .unwrap_or(false)
    }

    pub fn is_finished(&self) -> bool {
        self.resume_point
            .as_ref()
            .map(|resume| resume.fully_played)
            .unwrap_or(false)
    }

    pub fn art(&self) -> Option<String> {
        Image::best(&self.images).or_else(|| self.show.as_ref().and_then(|show| show.art()))
    }

    pub fn duration_label(&self) -> String {
        format_duration(self.duration_ms)
    }

    pub fn show_name(&self) -> String {
        self.show
            .as_ref()
            .map(|show| show.name.clone())
            .unwrap_or_default()
    }

    pub fn released(&self) -> String {
        self.release_date
            .as_deref()
            .map(format_added)
            .unwrap_or_default()
    }
}
