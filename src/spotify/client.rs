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
}

impl Spotify {
    pub fn new(client_id: String, token: StoredToken, token_path: PathBuf) -> ApiResult<Self> {
        Ok(Self {
            http: build_http()?,
            client_id,
            token: Mutex::new(token),
            token_path,
        })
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
        let token = self.access_token()?;
        let response = self.http.get(Self::url(path)).bearer_auth(&token).send()?;
        decode(response)
    }

    fn send(&self, method: Method, path: &str, body: Option<Value>) -> ApiResult<()> {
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
        let page: Page<Playlist> = self.get("/me/playlists?limit=50")?;
        Ok(page.items)
    }

    pub fn playlist(&self, id: &str) -> ApiResult<Playlist> {
        self.get(&format!("/playlists/{}", auth::encode(id)))
    }

    pub fn liked_songs(&self) -> ApiResult<Vec<Track>> {
        let page: Page<SavedTrack> = self.get("/me/tracks?limit=100")?;
        Ok(page.items.into_iter().map(|saved| saved.track).collect())
    }

    pub fn recently_played(&self) -> ApiResult<Vec<PlayHistory>> {
        let page: RecentlyPlayed = self.get("/me/player/recently-played?limit=20")?;
        Ok(page.items)
    }

    pub fn search(&self, query: &str) -> ApiResult<SearchResults> {
        self.get(&format!(
            "/search?q={}&type=track,album,artist&limit=24",
            auth::encode(query)
        ))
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
        let page: Page<Album> = self.get(&format!(
            "/artists/{}/albums?include_groups=album,single&limit=24",
            auth::encode(id)
        ))?;
        Ok(page.items)
    }

    pub fn saved_albums(&self) -> ApiResult<Vec<Album>> {
        let page: Page<SavedAlbum> = self.get("/me/albums?limit=50")?;
        Ok(page
            .items
            .into_iter()
            .filter_map(|saved| saved.album)
            .collect())
    }

    pub fn followed_artists(&self) -> ApiResult<Vec<Artist>> {
        let followed: FollowedArtists = self.get("/me/following?type=artist&limit=50")?;
        Ok(followed.artists.map(|page| page.items).unwrap_or_default())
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
    pub fn play_context(&self, uri: &str, offset: Option<u32>) -> ApiResult<()> {
        let mut body = json!({ "context_uri": uri });
        if let Some(position) = offset {
            body["offset"] = json!({ "position": position });
        }
        self.send(Method::PUT, "/me/player/play", Some(body))
    }

    /// Start playing an explicit list of tracks.
    pub fn play_uris(&self, uris: &[String], offset: Option<u32>) -> ApiResult<()> {
        let mut body = json!({ "uris": uris });
        if let Some(position) = offset {
            body["offset"] = json!({ "position": position });
        }
        self.send(Method::PUT, "/me/player/play", Some(body))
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

fn status_error(code: u16, body: &str) -> ApiError {
    let spotify_message = serde_json::from_str::<Value>(body).ok().and_then(|value| {
        value
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(|message| message.as_str())
            .map(|message| message.to_string())
    });

    let message = match spotify_message {
        Some(message) => message,
        None => friendly_error(code).to_string(),
    };

    ApiError::status(code, message)
}

fn friendly_error(code: u16) -> &'static str {
    match code {
        400 => "Spotify nie zrozumiało zapytania.",
        401 => "Sesja wygasła — zaloguj się ponownie.",
        403 => "Spotify odmówiło. Sterowanie odtwarzaniem wymaga konta Premium.",
        404 => "Brak aktywnego urządzenia Spotify. Włącz Spotify na telefonie lub komputerze.",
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
