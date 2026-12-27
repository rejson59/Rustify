//! Song lyrics for the "Tekst utworu" panel.
//!
//! Spotify shows lyrics in the now-playing view; the Web API no longer exposes
//! them, so we use [LRCLIB](https://lrclib.net) — a free, keyless, community
//! database that returns both plain and time-synced (`.lrc`) lyrics. Synced
//! lines let us highlight the line that is playing right now and seek on click.

use std::time::Duration;

use serde::Deserialize;

const LRCLIB: &str = "https://lrclib.net/api";
/// LRCLIB asks clients to identify themselves.
const USER_AGENT: &str = concat!(
    "Rustify/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/rejson59/Rustify)"
);

/// One line of lyrics, optionally stamped with the second it starts at.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: Option<f64>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    /// True when `lines` carry timestamps (LRC), false for plain text.
    pub synced: bool,
    pub lines: Vec<Line>,
    /// LRCLIB flagged the track as instrumental (no lyrics at all).
    pub instrumental: bool,
    /// Shown above the lyrics ("Tekst: …").
    pub source: String,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Index of the line that is currently playing, for `position` seconds.
    pub fn current_line(&self, position: f64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        // A tiny lead-in so lines light up right when they are audible.
        let position = position + 0.15;
        self.lines
            .iter()
            .rposition(|line| line.at.is_some_and(|at| at <= position))
    }
}

#[derive(Debug, Default, Deserialize)]
struct Record {
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

impl Record {
    fn into_lyrics(self) -> Lyrics {
        if self.instrumental {
            return Lyrics {
                synced: false,
                lines: Vec::new(),
                instrumental: true,
                source: "LRCLIB".to_string(),
            };
        }
        if let Some(synced) = self.synced_lyrics.as_deref() {
            let mut lines = parse_lrc(synced);
            if !lines.is_empty() {
                return Lyrics {
                    synced: true,
                    lines,
                    instrumental: false,
                    source: "LRCLIB".to_string(),
                };
            }
        }
        let lines = plain(self.plain_lyrics.as_deref().unwrap_or_default());
        Lyrics {
            synced: false,
            lines,
            instrumental: false,
            source: "LRCLIB".to_string(),
        }
    }
}

/// Parse an `.lrc` document into timestamped lines.
///
/// Handles several timestamps on one line (`[00:12.00][00:47.00] same text`),
/// ignores metadata tags (`[ar:…]`, `[ti:…]`) and sorts the result, because
/// real-world files are not always in order.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim_start();
        let mut stamps: Vec<f64> = Vec::new();
        // Read every `[mm:ss.xx]` / `[mm:ss:xx]` prefix.
        loop {
            let Some(open) = rest.find('[') else { break };
            if open != 0 {
                break;
            }
            let Some(close) = rest.find(']') else { break };
            let tag = &rest[1..close];
            match timestamp(tag) {
                Some(time) => stamps.push(time),
                // `[ar:…]` and friends: drop the tag, keep scanning.
                None => {}
            }
            rest = &rest[close + 1..];
        }
        let text = rest.trim().to_string();
        if text.is_empty() {
            continue;
        }
        if stamps.is_empty() {
            lines.push(Line { at: None, text });
        } else {
            for at in stamps {
                lines.push(Line {
                    at: Some(at),
                    text: text.clone(),
                });
            }
        }
    }
    // Keep the parse order stable for equal timestamps.
    lines.sort_by(|a, b| {
        a.at.unwrap_or(f64::MAX)
            .partial_cmp(&b.at.unwrap_or(f64::MAX))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    lines
}

/// `mm:ss`, `mm:ss.xx` or `mm:ss:xx` → seconds.
fn timestamp(tag: &str) -> Option<f64> {
    let (minutes, rest) = tag.split_once(':')?;
    let minutes: u32 = minutes.trim().parse().ok()?;
    // `.` and `:` are both used as the fraction separator in the wild.
    let (seconds, fraction) = match rest.split_once(['.', ':']) {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (rest, None),
    };
    let seconds: f64 = seconds.trim().parse().ok()?;
    if seconds >= 60.0 {
        return None;
    }
    let fraction = fraction
        .map(|fraction| {
            let digits: String = fraction.chars().filter(char::is_ascii_digit).collect();
            let value: f64 = digits.parse().unwrap_or(0.0);
            let scale = 10f64.powi(digits.len() as i32);
            if scale == 0.0 {
                0.0
            } else {
                value / scale
            }
        })
        .unwrap_or(0.0);
    Some(minutes as f64 * 60.0 + seconds + fraction)
}

/// Plain lyrics: one entry per non-empty line.
pub fn plain(text: &str) -> Vec<Line> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Line {
            at: None,
            text: line.to_string(),
        })
        .collect()
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| error.to_string())
}

/// Look the track up on LRCLIB.
///
/// `Ok(Lyrics)` may be empty (no entry), `Err` means the lookup itself failed
/// (offline, LRCLIB down) so the UI can tell the two apart.
pub fn fetch(
    artist: &str,
    title: &str,
    album: Option<&str>,
    duration: Option<f64>,
) -> Result<Lyrics, String> {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return Ok(Lyrics::default());
    }

    let http = client()?;

    // 1. Exact-ish lookup: artist + title (+ album/duration when we know them).
    let mut query: Vec<(&str, String)> = vec![
        ("artist_name", artist.to_string()),
        ("track_name", title.to_string()),
    ];
    if let Some(album) = album.filter(|album| !album.trim().is_empty()) {
        query.push(("album_name", album.to_string()));
    }
    if let Some(duration) = duration.filter(|duration| *duration > 0.0) {
        query.push(("duration", format!("{duration:.0}")));
    }

    let response = http
        .get(format!("{LRCLIB}/get"))
        .query(&query)
        .send()
        .map_err(|error| error.to_string())?;

    if response.status().is_success() {
        let record: Record = response.json().map_err(|error| error.to_string())?;
        return Ok(record.into_lyrics());
    }
    if response.status() != reqwest::StatusCode::NOT_FOUND {
        return Err(format!("LRCLIB: HTTP {}", response.status()));
    }

    // 2. Fallback: free search, pick the best (ideally synced) match.
    let response = http
        .get(format!("{LRCLIB}/search"))
        .query(&[
            ("track_name", title.to_string()),
            ("artist_name", artist.to_string()),
        ])
        .send()
        .map_err(|error| error.to_string())?;

    if !response.status().is_success() {
        return Err(format!("LRCLIB: HTTP {}", response.status()));
    }

    let records: Vec<Record> = response.json().map_err(|error| error.to_string())?;
    let best = records
        .into_iter()
        .map(Record::into_lyrics)
        .filter(|lyrics| !lyrics.is_empty())
        .max_by_key(|lyrics| lyrics.synced);
    Ok(best.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lines() {
        let lrc = "[ar:Someone]\n[00:12.30]first line\n[00:15.00]second line\n";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "first line");
        assert!((lines[0].at.unwrap() - 12.3).abs() < 1e-6);
        assert!((lines[1].at.unwrap() - 15.0).abs() < 1e-6);
    }

    #[test]
    fn expands_repeated_timestamps_and_sorts() {
        let lrc = "[00:30.00][00:05.00]chorus\n[00:10.00]verse\n";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "chorus");
        assert!((lines[0].at.unwrap() - 5.0).abs() < 1e-6);
        assert_eq!(lines[2].text, "chorus");
        assert!((lines[2].at.unwrap() - 30.0).abs() < 1e-6);
    }

    #[test]
    fn accepts_colon_fractions() {
        let lines = parse_lrc("[01:02:50]text\n");
        assert!((lines[0].at.unwrap() - 62.5).abs() < 1e-6);
    }

    #[test]
    fn plain_lines_have_no_timestamps() {
        let lines = plain("\n  one  \n\ntwo\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "one");
        assert!(lines[0].at.is_none());
    }

    #[test]
    fn current_line_tracks_the_position() {
        let lyrics = Lyrics {
            synced: true,
            lines: parse_lrc("[00:00.00]a\n[00:10.00]b\n[00:20.00]c\n"),
            instrumental: false,
            source: String::new(),
        };
        assert_eq!(lyrics.current_line(0.0), Some(0));
        assert_eq!(lyrics.current_line(9.0), Some(0));
        assert_eq!(lyrics.current_line(10.0), Some(1));
        assert_eq!(lyrics.current_line(1000.0), Some(2));
    }

    #[test]
    fn unsynced_lyrics_never_highlight() {
        let lyrics = Lyrics {
            synced: false,
            lines: plain("a\nb\n"),
            instrumental: false,
            source: String::new(),
        };
        assert_eq!(lyrics.current_line(5.0), None);
    }
}
