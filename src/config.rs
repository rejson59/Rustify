//! Settings + token storage. Everything lives in the user's config directory:
//!
//! * Linux: `~/.config/rustify/`
//! * macOS: `~/Library/Application Support/Rustify/`
//! * Windows: `%APPDATA%\\Rustify\\`

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::spotify::auth::StoredToken;

pub const APP_NAME: &str = "Rustify";
pub const DEFAULT_PORT: u16 = 8888;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// The Client ID of *your own* Spotify app (developer dashboard).
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub token: Option<StoredToken>,
    /// Set once the user saw (and dismissed) the welcome screen.
    #[serde(default)]
    pub seen_welcome: bool,
    /// Local playback bitrate: 96 (niska), 160 (normalna) or 320 (bardzo wysoka).
    #[serde(default = "default_bitrate")]
    pub bitrate: u16,
    /// Volume normalisation, like Spotify's "Wyrównywanie głośności".
    #[serde(default = "default_true")]
    pub normalise: bool,
    /// Gapless playback.
    #[serde(default = "default_true")]
    pub gapless: bool,
    /// Last window size (the client remembers it, like Spotify does).
    #[serde(default)]
    pub window: Option<[f32; 2]>,
    /// Last screen, encoded by `View::key` ("home", "playlist:…", …).
    #[serde(default)]
    pub last_view: Option<String>,
    /// Last few search queries, newest first ("Ostatnie wyszukiwania").
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// Folders scanned for "Utwory lokalne" (Spotify's local files).
    #[serde(default)]
    pub local_folders: Vec<String>,
    /// "Tryb offline": show the cached answers, do not touch the network.
    #[serde(default)]
    pub offline: bool,
}

fn default_bitrate() -> u16 {
    160
}

fn default_true() -> bool {
    true
}

fn default_port() -> u16 {
    DEFAULT_PORT
}

fn default_volume() -> f32 {
    0.7
}

impl Default for Config {
    fn default() -> Self {
        Self {
            client_id: None,
            port: DEFAULT_PORT,
            volume: 0.7,
            token: None,
            seen_welcome: false,
            bitrate: 160,
            normalise: true,
            gapless: true,
            window: None,
            last_view: None,
            recent_searches: Vec::new(),
            local_folders: Vec::new(),
            offline: false,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str::<Config>(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&path, text);
        }
    }

    /// Client ID from the config file, or from `RUSTIFY_CLIENT_ID` (handy for devs).
    pub fn client_id(&self) -> Option<String> {
        std::env::var("RUSTIFY_CLIENT_ID")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                self.client_id
                    .clone()
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
    }

    pub fn port(&self) -> u16 {
        std::env::var("RUSTIFY_PORT")
            .ok()
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|port| *port > 1024)
            .unwrap_or(self.port)
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join(APP_NAME);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_NAME);
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("rustify");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".config").join("rustify");
        }
    }

    PathBuf::from(".").join(".rustify")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn token_path() -> PathBuf {
    config_dir().join("token.json")
}

/// Where we unpack things we cannot keep in memory (cover art from ID3 tags).
pub fn cache_dir() -> PathBuf {
    config_dir().join("cache")
}
