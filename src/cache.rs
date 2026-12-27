//! A tiny on-disk cache of Spotify Web API responses.
//!
//! Spotify's desktop client keeps your library around when the network dies, and
//! so does Rustify: every successful `GET` is written to the cache directory and
//! replayed when a request fails (or when "tryb offline" is on in the settings).
//! Only the last answer per request is kept, which is exactly what the UI needs.

use std::path::{Path, PathBuf};

/// One cached response bigger than this is not worth keeping around.
const MAX_ENTRY: usize = 8 * 1024 * 1024;

/// Stable cache key for a URL (FNV-1a, so it never depends on `RandomState`).
pub fn key(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn directory() -> PathBuf {
    crate::config::cache_dir().join("api")
}

pub fn entry_path(key: &str) -> PathBuf {
    directory().join(format!("{key}.json"))
}

/// Store one response body. Best effort: a full disk must not break playback.
pub fn store(key: &str, body: &str) {
    store_at(&directory(), key, body);
}

pub fn load(key: &str) -> Option<String> {
    load_from(&directory(), key)
}

pub fn store_at(directory: &Path, key: &str, body: &str) {
    if body.len() > MAX_ENTRY {
        return;
    }
    if std::fs::create_dir_all(directory).is_err() {
        return;
    }
    let _ = std::fs::write(directory.join(format!("{key}.json")), body);
}

pub fn load_from(directory: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(directory.join(format!("{key}.json"))).ok()
}

/// How much we have cached, for the settings screen (`None` when empty).
pub fn size() -> Option<(usize, u64)> {
    let entries = std::fs::read_dir(directory()).ok()?;
    let mut count = 0;
    let mut bytes = 0_u64;
    for entry in entries.flatten() {
        if let Ok(metadata) = entry.metadata() {
            count += 1;
            bytes += metadata.len();
        }
    }
    Some((count, bytes))
}

pub fn clear() {
    let _ = std::fs::remove_dir_all(directory());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustify-cache-test-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn keys_are_stable_and_short() {
        let first = key("https://api.spotify.com/v1/me/top/tracks?limit=10");
        let second = key("https://api.spotify.com/v1/me/top/tracks?limit=10");
        assert_eq!(first, second);
        assert_eq!(first.len(), 16);
        assert_ne!(first, key("https://api.spotify.com/v1/me"));
    }

    #[test]
    fn stores_and_reads_back() {
        let dir = temp_dir("roundtrip");
        store_at(&dir, "abc", "{\"items\":[]}");
        assert_eq!(load_from(&dir, "abc").as_deref(), Some("{\"items\":[]}"));
        assert!(load_from(&dir, "missing").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_oversized_bodies() {
        let dir = temp_dir("oversized");
        let body = "x".repeat(MAX_ENTRY + 1);
        store_at(&dir, "big", &body);
        assert!(load_from(&dir, "big").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
