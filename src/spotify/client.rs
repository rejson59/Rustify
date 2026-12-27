//! A small, blocking Spotify Web API client.
//!
//! It is `blocking` on purpose: every call runs on a background thread and the
//! UI keeps repainting while the request is in flight (see `src/net.rs`).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use super::auth::{self, StoredToken};
use super::models::*;
use super::{ApiError, ApiResult};

const API: &str = "https://api.spotify.com/v1";

/// Spotify caps every offset page at 50 items.
const PAGE_LIMIT: usize = 50;
/// Sanity cap so a huge library never blocks the UI for minutes.
const MAX_ITEMS: usize = 1000;

pub fn build_http() -> ApiResult<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("Rustify/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(ApiError::from)
}

#[derive(Debug, Default, Deserialize)]
struct Devices {
    #[serde(default)]
    devices: Vec<Device>,
}

pub struct Spotify {
    http: reqwest::blocking::Client,
    client_id: String,
    token: Mutex<StoredToken>,
    token_path: PathBuf,
    /// "Tryb offline": serve only the cached answers, send nothing.
    offline: std::sync::atomic::AtomicBool,
}

impl Spotify {
    pub fn new(client_id: String, token: StoredToken, token_path: PathBuf) -> ApiResult<Self> {
        Ok(Self {
            http: build_http()?,
            client_id,
            token: Mutex::new(token),
            token_path,
            offline: std::sync::atomic::AtomicBool::new(false),
        })
    }

    pub fn set_offline(&self, offline: bool) {
        self.offline
            .store(offline, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn offline(&self) -> bool {
        self.offline.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn token(&self) -> StoredToken {
        self.guard().clone()
    }

    fn guard(&self) -> MutexGuard<'_, StoredToken> {
        self.token.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn persist(&self) -> ApiResult<()> {
        let token = self.token();
        write_token(&self.token_path, &token)
    }

    /// A fresh access token for librespot (refreshing it if needed).
    pub fn audio_token(&self) -> ApiResult<String> {
        self.access_token()
    }

    fn access_token(&self) -> ApiResult<String> {
        let now = auth::now_unix();
        {
            let token = self.guard();
            if token.is_fresh(now) {
                return Ok(token.access_token.clone());
            }
        }
        self.refresh()
    }

    /// Force a token refresh (also used when Spotify answers `401`).
    pub fn refresh(&self) -> ApiResult<String> {
        let refresh_token = self.guard().refresh_token.clone();
        let Some(refresh_token) = refresh_token else {
            return Err(ApiError::status(
                401,
                "Sesja wygasła. Zaloguj się do Spotify ponownie.",
            ));
        };

        let mut refreshed = auth::refresh(&self.http, &self.client_id, &refresh_token)?;
        if refreshed.refresh_token.is_none() {
            refreshed.refresh_token = Some(refresh_token);
        }

        {
            let mut token = self.guard();
            *token = refreshed.clone();
        }
        let _ = write_token(&self.token_path, &refreshed);

        Ok(refreshed.access_token)
    }

    fn url(path: &str) -> String {
        format!("{API}{path}")
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        let url = Self::url(path);
        let key = crate::cache::key(&url);

        if self.offline() {
            return crate::cache::load(&key)
                .ok_or_else(|| {
                    ApiError::new(
                        "Tryb offline: tego ekranu nie mamy jeszcze w pamięci podręcznej.",
                    )
                })
                .and_then(|body| Ok(serde_json::from_str(&body)?));
        }

        let token = self.access_token()?;
        let response = match self.http.get(url).bearer_auth(&token).send() {
            Ok(response) => response,
            Err(error) => {
                // No network: replay the last copy instead of an empty screen.
                return match crate::cache::load(&key) {
                    Some(body) => Ok(serde_json::from_str(&body)?),
                    None => Err(error.into()),
                };
            }
        };

        if response.status().is_success() {
            let body = response.text()?;
            crate::cache::store(&key, &body);
            Ok(serde_json::from_str(&body)?)
        } else {
            decode(response)
        }
    }

    /// Walk every offset page of a collection endpoint (Spotify limits each
    /// page to 50 items, so "my library" is never a single request).
    ///
    /// Paging metadata is read from raw JSON so this stays generic — asking for
    /// `Page<T>` in a generic function drags serde's `T: Default` bound in.
    fn get_paged<T: DeserializeOwned>(&self, path: &str) -> ApiResult<Vec<T>> {
        let mut items: Vec<T> = Vec::new();
        let mut offset = 0_usize;

        loop {
            let separator = if path.contains('?') { '&' } else { '?' };
            let value: Value = self.get(&format!(
                "{path}{separator}limit={PAGE_LIMIT}&offset={offset}"
            ))?;

            let batch: Vec<T> = match value.get("items") {
                Some(serde_json::Value::Array(_)) => {
                    serde_json::from_value(value.get("items").cloned().unwrap_or_default())?
                }
                _ => Vec::new(),
            };

            let received = batch.len();
            let more = value
                .get("next")
                .map(|next| !next.is_null())
                .unwrap_or(false);

            items.extend(batch);
            if !more || received == 0 || items.len() >= MAX_ITEMS {
                break;
            }
            offset += received;
        }

        Ok(items)
    }

    fn send(&self, method: Method, path: &str, body: Option<Value>) -> ApiResult<()> {
        if self.offline() {
            return Err(ApiError::new(
                "Tryb offline — zmiany w Spotify są wyłączone.",
            ));
        }
        let token = self.access_token()?;
        let mut request = self
            .http
            .request(method, Self::url(path))
            .bearer_auth(&token);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send()?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let text = response.text().unwrap_or_default();
        Err(status_error(status.as_u16(), &text))
    }

    // ---------------------------------------------------------------- library

    pub fn me(&self) -> ApiResult<UserProfile> {
        self.get("/me")
    }

    pub fn my_playlists(&self) -> ApiResult<Vec<Playlist>> {
        self.get_paged("/me/playlists")
    }

    pub fn playlist(&self, id: &str) -> ApiResult<Playlist> {
        let mut playlist: Playlist = self.get(&format!("/playlists/{}", auth::encode(id)))?;
        self.fill_playlist_tracks(&mut playlist, id);
        Ok(playlist)
    }

    /// `/playlists/{id}` only carries the first 100 tracks; top up the rest.
    fn fill_playlist_tracks(&self, playlist: &mut Playlist, id: &str) {
        let Some(tracks) = playlist.tracks.as_mut() else {
            return;
        };
        let total = tracks.total as usize;
        let mut items: Vec<PlaylistTrack> = std::mem::take(&mut tracks.items);

        while items.len() < total.min(MAX_ITEMS) {
            let offset = items.len();
            let page: Page<PlaylistTrack> = match self.get(&format!(
                "/playlists/{}/tracks?limit=100&offset={offset}",
                auth::encode(id)
            )) {
                Ok(page) => page,
                // The endpoint was renamed to `/items` on some accounts.
                Err(_) => break,
            };
            let received = page.items.len();
            items.extend(page.items);
            if received == 0 {
                break;
            }
        }

        if let Some(tracks) = playlist.tracks.as_mut() {
            tracks.total = items.len().max(total) as u32;
            tracks.items = items;
        }
    }

    pub fn liked_songs(&self) -> ApiResult<Vec<Track>> {
        let saved: Vec<SavedTrack> = self.get_paged("/me/tracks")?;
        Ok(saved.into_iter().map(|item| item.track).collect())
    }

    pub fn recently_played(&self) -> ApiResult<Vec<PlayHistory>> {
        let page: RecentlyPlayed = self.get("/me/player/recently-played?limit=20")?;
        Ok(page.items)
    }

    pub fn search(&self, query: &str) -> ApiResult<SearchResults> {
        self.get(&format!(
            "/search?q={}&type=track,album,artist,playlist,show&limit=24",
            auth::encode(query)
        ))
    }

    /// `/me/top/tracks` — the user's most played tracks (last ~4 weeks).
    pub fn top_tracks(&self, limit: u8) -> ApiResult<Vec<Track>> {
        let top: TopTracks = self.get(&format!(
            "/me/top/tracks?limit={limit}&time_range=short_term"
        ))?;
        Ok(top.tracks)
    }

    /// `/me/top/artists` — the user's most played artists (last ~4 weeks).
    pub fn top_artists(&self, limit: u8) -> ApiResult<Vec<Artist>> {
        let page: Page<Artist> = self.get(&format!(
            "/me/top/artists?limit={limit}&time_range=short_term"
        ))?;
        Ok(page.items)
    }

    pub fn new_releases(&self) -> ApiResult<Vec<Album>> {
        let releases: NewReleases = self.get("/browse/new-releases?limit=20")?;
        Ok(releases.albums.items)
    }

    // ---------------------------------------------------- albums & artists

    pub fn album(&self, id: &str) -> ApiResult<Album> {
        self.get(&format!("/albums/{}", auth::encode(id)))
    }

    pub fn artist(&self, id: &str) -> ApiResult<Artist> {
        self.get(&format!("/artists/{}", auth::encode(id)))
    }

    pub fn artist_top_tracks(&self, id: &str) -> ApiResult<Vec<Track>> {
        let top: TopTracks = self.get(&format!(
            "/artists/{}/top-tracks?market=from_token",
            auth::encode(id)
        ))?;
        Ok(top.tracks)
    }

    pub fn artist_albums(&self, id: &str) -> ApiResult<Vec<Album>> {
        self.get_paged(&format!(
            "/artists/{}/albums?include_groups=album,single",
            auth::encode(id)
        ))
    }

    pub fn saved_albums(&self) -> ApiResult<Vec<Album>> {
        let saved: Vec<SavedAlbum> = self.get_paged("/me/albums")?;
        Ok(saved.into_iter().filter_map(|item| item.album).collect())
    }

    /// Followed artists use a cursor (`after`) instead of an offset.
    pub fn followed_artists(&self) -> ApiResult<Vec<Artist>> {
        let mut items: Vec<Artist> = Vec::new();
        let mut after: Option<String> = None;

        loop {
            let query = match &after {
                Some(cursor) => format!(
                    "/me/following?type=artist&limit={PAGE_LIMIT}&after={}",
                    auth::encode(cursor)
                ),
                None => format!("/me/following?type=artist&limit={PAGE_LIMIT}"),
            };

            let followed: FollowedArtists = self.get(&query)?;
            let Some(page) = followed.artists else {
                break;
            };

            let received = page.items.len();
            let next = page.next.as_deref().and_then(cursor_after);
            items.extend(page.items);

            match next {
                Some(cursor) if received > 0 && items.len() < MAX_ITEMS => after = Some(cursor),
                _ => break,
            }
        }

        Ok(items)
    }

    // -------------------------------------------------------------- podcasts

    pub fn shows(&self) -> ApiResult<Vec<Show>> {
        let saved: Vec<SavedShow> = self.get_paged("/me/shows")?;
        Ok(saved.into_iter().filter_map(|item| item.show).collect())
    }

    /// Follow / unfollow a podcast (`PUT`/`DELETE /me/shows`).
    pub fn set_show_followed(&self, id: &str, followed: bool) -> ApiResult<()> {
        let method = if followed {
            Method::PUT
        } else {
            Method::DELETE
        };
        self.send(method, &format!("/me/shows?ids={}", auth::encode(id)), None)
    }

    /// Save / remove a single episode (`PUT`/`DELETE /me/episodes`).
    pub fn set_episode_saved(&self, id: &str, saved: bool) -> ApiResult<()> {
        let method = if saved { Method::PUT } else { Method::DELETE };
        self.send(
            method,
            &format!("/me/episodes?ids={}", auth::encode(id)),
            None,
        )
    }

    /// Ids of the episodes in "Twoja biblioteka".
    pub fn saved_episode_ids(&self) -> ApiResult<Vec<String>> {
        let episodes: Vec<SavedEpisode> = self.get_paged("/me/episodes")?;
        Ok(episodes
            .into_iter()
            .filter_map(|item| item.episode.and_then(|episode| episode.id))
            .collect())
    }

    pub fn show(&self, id: &str) -> ApiResult<Show> {
        let mut show: Show = self.get(&format!("/shows/{}?market=from_token", auth::encode(id)))?;
        self.fill_show_episodes(&mut show, id);
        Ok(show)
    }

    /// `/shows/{id}` carries the newest 50 episodes; older ones need a second call.
    fn fill_show_episodes(&self, show: &mut Show, id: &str) {
        let Some(episodes) = show.episodes.as_mut() else {
            return;
        };
        let total = episodes.total.unwrap_or(0) as usize;
        let mut items: Vec<Episode> = std::mem::take(&mut episodes.items);

        while items.len() < total.min(MAX_ITEMS) {
            let offset = items.len();
            let value: Value = match self.get(&format!(
                "/shows/{}/episodes?market=from_token&limit={PAGE_LIMIT}&offset={offset}",
                auth::encode(id)
            )) {
                Ok(value) => value,
                Err(_) => break,
            };

            let batch: Vec<Episode> = match value.get("items").cloned() {
                Some(items) => serde_json::from_value(items).unwrap_or_default(),
                None => break,
            };

            let received = batch.len();
            items.extend(batch);
            if received == 0 {
                break;
            }
        }

        if let Some(episodes) = show.episodes.as_mut() {
            episodes.items = items;
        }
    }

    // ------------------------------------------------------------- mutations

    /// `PUT`/`DELETE /me/following?type=artist`.
    pub fn set_follow(&self, artist_id: &str, follow: bool) -> ApiResult<()> {
        let method = if follow { Method::PUT } else { Method::DELETE };
        self.send(
            method,
            &format!("/me/following?type=artist&ids={}", auth::encode(artist_id)),
            None,
        )
    }

    /// `PUT`/`DELETE /me/albums`.
    pub fn set_album_saved(&self, album_id: &str, saved: bool) -> ApiResult<()> {
        let method = if saved { Method::PUT } else { Method::DELETE };
        self.send(
            method,
            &format!("/me/albums?ids={}", auth::encode(album_id)),
            None,
        )
    }

    /// `POST /users/{user_id}/playlists`.
    pub fn create_playlist(&self, user_id: &str, name: &str, public: bool) -> ApiResult<Playlist> {
        let token = self.access_token()?;
        let body = json!({
            "name": name,
            "public": public,
            "description": "Utworzona w Rustify",
        });

        let response = self
            .http
            .post(Self::url(&format!(
                "/users/{}/playlists",
                auth::encode(user_id)
            )))
            .bearer_auth(&token)
            .json(&body)
            .send()?;

        let status = response.status();
        let text = response.text().unwrap_or_default();
        if !status.is_success() {
            return Err(status_error(status.as_u16(), &text));
        }
        Ok(serde_json::from_str::<Playlist>(&text)?)
    }

    // -------------------------------------------------------------- playback

    pub fn playback(&self) -> ApiResult<Option<PlaybackState>> {
        let token = self.access_token()?;
        let response = self
            .http
            .get(Self::url("/me/player"))
            .bearer_auth(&token)
            .send()?;
        let status = response.status();

        // 204: nothing is playing. 404: no active device at all.
        if status.as_u16() == 204 || status.as_u16() == 404 {
            return Ok(None);
        }
        if !status.is_success() {
            let text = response.text().unwrap_or_default();
            return Err(status_error(status.as_u16(), &text));
        }

        let text = response.text().unwrap_or_default();
        if text.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(serde_json::from_str::<PlaybackState>(&text)?))
    }

    pub fn devices(&self) -> ApiResult<Vec<Device>> {
        let devices: Devices = self.get("/me/player/devices")?;
        Ok(devices.devices)
    }

    pub fn resume(&self) -> ApiResult<()> {
        self.send(Method::PUT, "/me/player/play", None)
    }

    pub fn pause(&self) -> ApiResult<()> {
        self.send(Method::PUT, "/me/player/pause", None)
    }

    pub fn next(&self) -> ApiResult<()> {
        self.send(Method::POST, "/me/player/next", None)
    }

    pub fn previous(&self) -> ApiResult<()> {
        self.send(Method::POST, "/me/player/previous", None)
    }

    pub fn seek(&self, position_ms: u64) -> ApiResult<()> {
        self.send(
            Method::PUT,
            &format!("/me/player/seek?position_ms={position_ms}"),
            None,
        )
    }

    pub fn set_volume(&self, percent: u8) -> ApiResult<()> {
        let percent = percent.min(100);
        self.send(
            Method::PUT,
            &format!("/me/player/volume?volume_percent={percent}"),
            None,
        )
    }

    pub fn set_shuffle(&self, enabled: bool) -> ApiResult<()> {
        self.send(
            Method::PUT,
            &format!("/me/player/shuffle?state={enabled}"),
            None,
        )
    }

    pub fn set_repeat(&self, mode: &str) -> ApiResult<()> {
        self.send(
            Method::PUT,
            &format!("/me/player/repeat?state={}", auth::encode(mode)),
            None,
        )
    }

    pub fn transfer(&self, device_id: &str) -> ApiResult<()> {
        self.send(
            Method::PUT,
            "/me/player",
            Some(json!({ "device_ids": [device_id], "play": false })),
        )
    }

    /// Start playing a context (`spotify:playlist:…`, `spotify:album:…`).
    pub fn play_context(
        &self,
        uri: &str,
        offset: Option<u32>,
        device_id: Option<&str>,
    ) -> ApiResult<()> {
        let mut body = json!({ "context_uri": uri });
        if let Some(position) = offset {
            body["offset"] = json!({ "position": position });
        }
        self.send(
            Method::PUT,
            &device_path("/me/player/play", device_id),
            Some(body),
        )
    }

    /// Start playing an explicit list of tracks.
    pub fn play_uris(
        &self,
        uris: &[String],
        offset: Option<u32>,
        position_ms: Option<u64>,
        device_id: Option<&str>,
    ) -> ApiResult<()> {
        let mut body = json!({ "uris": uris });
        if let Some(position) = offset {
            body["offset"] = json!({ "position": position });
        }
        if let Some(position) = position_ms {
            body["position_ms"] = json!(position);
        }
        self.send(
            Method::PUT,
            &device_path("/me/player/play", device_id),
            Some(body),
        )
    }

    /// `POST /playlists/{id}/tracks` — append (or insert at `position`).
    pub fn playlist_add_tracks(
        &self,
        playlist_id: &str,
        uris: &[String],
        position: Option<u32>,
    ) -> ApiResult<()> {
        let mut body = json!({ "uris": uris });
        if let Some(position) = position {
            body["position"] = json!(position);
        }
        self.send(
            Method::POST,
            &format!("/playlists/{}/tracks", auth::encode(playlist_id)),
            Some(body),
        )
    }

    /// `DELETE /playlists/{id}/tracks` — drop one specific occurrence.
    pub fn playlist_remove_track(
        &self,
        playlist_id: &str,
        uri: &str,
        position: usize,
    ) -> ApiResult<()> {
        let body = json!({ "tracks": [{ "uri": uri, "positions": [position] }] });
        self.send(
            Method::DELETE,
            &format!("/playlists/{}/tracks", auth::encode(playlist_id)),
            Some(body),
        )
    }

    /// `PUT /playlists/{id}/tracks` — move a single track (drag & drop).
    ///
    /// `insert_before` is the final index the track should land on: Spotify counts
    /// it in the list *after* the range is taken out, which is exactly the index
    /// the user dropped it at.
    pub fn playlist_move_track(
        &self,
        playlist_id: &str,
        range_start: usize,
        insert_before: usize,
    ) -> ApiResult<()> {
        let body = json!({
            "range_start": range_start,
            "insert_before": insert_before,
            "range_length": 1,
        });
        self.send(
            Method::PUT,
            &format!("/playlists/{}/tracks", auth::encode(playlist_id)),
            Some(body),
        )
    }

    /// `PUT /playlists/{id}` — rename or re-describe a playlist we own.
    pub fn playlist_set_details(
        &self,
        playlist_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        public: Option<bool>,
    ) -> ApiResult<()> {
        let mut body = json!({});
        if let Some(name) = name {
            body["name"] = json!(name);
        }
        if let Some(description) = description {
            body["description"] = json!(description);
        }
        if let Some(public) = public {
            body["public"] = json!(public);
        }
        self.send(
            Method::PUT,
            &format!("/playlists/{}", auth::encode(playlist_id)),
            Some(body),
        )
    }

    /// Add or remove a track from the user's "Liked songs".
    pub fn set_saved(&self, track_id: &str, saved: bool) -> ApiResult<()> {
        let method = if saved { Method::PUT } else { Method::DELETE };
        self.send(
            method,
            &format!("/me/tracks?ids={}", auth::encode(track_id)),
            None,
        )
    }

    pub fn queue(&self) -> ApiResult<QueueState> {
        self.get("/me/player/queue")
    }

    pub fn add_to_queue(&self, uri: &str) -> ApiResult<()> {
        self.send(
            Method::POST,
            &format!("/me/player/queue?uri={}", auth::encode(uri)),
            None,
        )
    }
}

fn decode<T: DeserializeOwned>(response: reqwest::blocking::Response) -> ApiResult<T> {
    let status = response.status();
    let text = response.text().unwrap_or_default();
    if !status.is_success() {
        return Err(status_error(status.as_u16(), &text));
    }
    Ok(serde_json::from_str::<T>(&text)?)
}

/// `/me/player/play?device_id=…` — lets us start playback on our own device
/// even when Spotify has no active device yet.
fn device_path(path: &str, device_id: Option<&str>) -> String {
    match device_id {
        Some(id) if !id.is_empty() => format!("{path}?device_id={}", auth::encode(id)),
        _ => path.to_string(),
    }
}

/// Pull the `after=…` cursor out of a `/me/following` "next" URL.
fn cursor_after(url: &str) -> Option<String> {
    let rest = url.split("after=").nth(1)?;
    let value = rest.split('&').next()?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn status_error(code: u16, body: &str) -> ApiError {
    let spotify_message = serde_json::from_str::<Value>(body).ok().and_then(|value| {
        value
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(|message| message.as_str())
            .map(|message| message.to_string())
    });

    let message = match spotify_message {
        Some(message) if code == 403 && message.to_lowercase().contains("scope") => {
            "Twoje logowanie nie ma tej zgody. Wyloguj się i zaloguj ponownie, żeby zaakceptować \
nowe uprawnienia."
                .to_string()
        }
        Some(message) => message,
        None => friendly_error(code).to_string(),
    };

    ApiError::status(code, message)
}

fn friendly_error(code: u16) -> &'static str {
    match code {
        400 => "Spotify nie zrozumiało zapytania.",
        401 => "Sesja wygasła — zaloguj się ponownie.",
        403 => {
            "Spotify odmówiło. Sterowanie odtwarzaniem wymaga konta Premium, a biblioteka — \
zgody user-library-modify."
        }
        404 => "Nie znaleziono. Przy sterowaniu odtwarzaniem: włącz Spotify na telefonie lub komputerze.",
        429 => "Za dużo zapytań do Spotify — spróbuj za chwilę.",
        _ => "Spotify zwróciło błąd.",
    }
}

fn write_token(path: &Path, token: &StoredToken) -> ApiResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(token)?;
    std::fs::write(path, json)?;

    // Tokens are secrets-ish: keep them readable only by the owner (unix).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_is_read_from_the_following_next_url() {
        let url = "https://api.spotify.com/v1/me/following?type=artist&after=0JPOJ3ll1nUM6ZSlGMhB6n&limit=50";
        assert_eq!(cursor_after(url).as_deref(), Some("0JPOJ3ll1nUM6ZSlGMhB6n"));
        assert_eq!(
            cursor_after("https://api.spotify.com/v1/me/following?type=artist"),
            None
        );
        assert_eq!(
            cursor_after("https://api.spotify.com/v1/me/following?after=&limit=50"),
            None
        );
    }

    #[test]
    fn a_library_page_never_asks_for_more_than_spotify_allows() {
        // Spotify rejects limit > 50 on /me/tracks, so the pager must stay at 50.
        assert!(PAGE_LIMIT <= 50);
    }
}
