//! "Utwory lokalne" — the user's own audio files, like Spotify's local files.
//!
//! Rustify walks the folders the user picked, reads the basic tags (a small
//! ID3v2 reader; everything else falls back to the file name) and turns every
//! supported file into a normal [`Track`], so it shows up everywhere the UI
//! already knows how to draw tracks. Playing one uses [`crate::local_audio`].

use std::path::{Path, PathBuf};

use crate::spotify::models::{Album, Artist, Image, Track};

/// Local tracks are identified by this prefix everywhere in the app.
pub const ID_PREFIX: &str = "local:";

/// Formats rodio can decode for us.
pub const EXTENSIONS: [&str; 7] = ["mp3", "flac", "wav", "ogg", "oga", "opus", "m4a"];

/// Files we look at in one scan, so a huge music folder cannot stall the app.
const MAX_FILES: usize = 2000;
/// How deep we walk into sub-folders (Artist/Album/Track.mp3 is 3).
const MAX_DEPTH: usize = 6;

pub fn is_local_id(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

/// The file a local [`Track`] points at.
pub fn path_of(track: &Track) -> Option<PathBuf> {
    track
        .id
        .as_deref()
        .and_then(|id| id.strip_prefix(ID_PREFIX))
        .map(PathBuf::from)
}

/// `~/Music` — the folder Spotify looks at by default.
pub fn default_folders() -> Vec<String> {
    let mut folders = Vec::new();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let music = PathBuf::from(home).join("Music");
        if music.is_dir() {
            folders.push(music.to_string_lossy().into_owned());
        }
    }
    folders
}

/// Walk every folder and build the track list (sorted by artist, then title).
pub fn scan(folders: &[String]) -> Vec<Track> {
    let mut paths = Vec::new();
    for folder in folders {
        walk(Path::new(folder), 0, &mut paths);
        if paths.len() >= MAX_FILES {
            break;
        }
    }
    paths.sort();
    paths.dedup();
    paths.truncate(MAX_FILES);

    let mut tracks: Vec<Track> = paths
        .iter()
        .filter_map(|path| track_from_path(path))
        .collect();
    tracks.sort_by_key(|track| {
        (
            track.artists_line().to_lowercase(),
            track.name.to_lowercase(),
        )
    });
    tracks
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            walk(&path, depth + 1, out);
            continue;
        }
        if is_audio(&path) {
            out.push(path);
        }
    }
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Turn one file into a [`Track`] (tags when we have them, file name otherwise).
pub fn track_from_path(path: &Path) -> Option<Track> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    if stem.trim().is_empty() {
        return None;
    }

    let tags = read_tags(path);
    let (file_artist, file_title) = split_name(&stem);
    let name = tags
        .as_ref()
        .and_then(|tags| tags.title.clone())
        .unwrap_or(file_title);
    let artist = tags
        .as_ref()
        .and_then(|tags| tags.artist.clone())
        .or(file_artist);
    let album = tags.as_ref().and_then(|tags| tags.album.clone());
    let folder_album = path
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().to_string());

    let id = format!("{ID_PREFIX}{}", path.to_string_lossy());
    Some(Track {
        id: Some(id.clone()),
        uri: id,
        name,
        artists: artist
            .map(|name| {
                vec![Artist {
                    name,
                    ..Artist::default()
                }]
            })
            .unwrap_or_default(),
        album: Some(Album {
            name: album
                .or(folder_album)
                .unwrap_or_else(|| "Utwory lokalne".to_string()),
            images: tags
                .as_ref()
                .and_then(|tags| tags.cover.clone())
                .map(|url| {
                    vec![Image {
                        url,
                        width: None,
                        height: None,
                    }]
                })
                .unwrap_or_default(),
            ..Album::default()
        }),
        duration_ms: duration_ms(path),
        ..Track::default()
    })
}

/// `"Artist - Title"` → `(Some("Artist"), "Title")`.
pub fn split_name(stem: &str) -> (Option<String>, String) {
    // Only trust a dash that has text on both sides.
    if let Some((left, right)) = stem.split_once(" - ") {
        let left = left.trim();
        let right = right.trim();
        if !left.is_empty() && !right.is_empty() {
            return (Some(left.to_string()), right.to_string());
        }
    }
    (None, stem.trim().to_string())
}

// ------------------------------------------------------------------ tags

#[derive(Debug, Default, PartialEq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// `file://` URL of the cover we extracted next to the audio file.
    pub cover: Option<String>,
}

/// Read the tags we care about. Only ID3v2 (mp3) is parsed; other formats fall
/// back to the file name.
pub fn read_tags(path: &Path) -> Option<Tags> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "mp3" {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let tags = parse_id3(&data)?;
    if tags.title.is_none() && tags.artist.is_none() && tags.album.is_none() {
        return None;
    }
    Some(tags)
}

/// Minimal ID3v2.2/2.3/2.4 reader: `TIT2`/`TPE1`/`TALB` (and their v2.2 ids).
pub fn parse_id3(data: &[u8]) -> Option<Tags> {
    if data.len() < 10 || &data[0..3] != b"ID3" {
        return None;
    }
    let version = data[3];
    let body = &data[10..];
    let mut tags = Tags::default();
    let mut offset = 0;

    while offset + 6 <= body.len() {
        if body[offset] == 0 {
            break; // padding
        }
        let (id, size, header) = if version >= 3 {
            let id = std::str::from_utf8(&body[offset..offset + 4]).ok()?;
            let raw = &body[offset + 4..offset + 8];
            let size = if version == 4 {
                syncsafe(raw)
            } else {
                u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize
            };
            (id.to_string(), size, 10)
        } else {
            let id = std::str::from_utf8(&body[offset..offset + 3]).ok()?;
            let raw = &body[offset + 3..offset + 6];
            let size = ((raw[0] as usize) << 16) | ((raw[1] as usize) << 8) | raw[2] as usize;
            (id.to_string(), size, 6)
        };

        let start = offset + header;
        let end = start.saturating_add(size).min(body.len());
        if start >= end {
            break;
        }
        let content = &body[start..end];
        match id.as_str() {
            "TIT2" | "TT2" => tags.title = decoded_text(content),
            "TPE1" | "TP1" => tags.artist = decoded_text(content),
            "TALB" | "TAL" => tags.album = decoded_text(content),
            _ => {}
        }
        offset = end;
    }

    Some(tags)
}

fn syncsafe(bytes: &[u8]) -> usize {
    ((bytes[0] as usize & 0x7f) << 21)
        | ((bytes[1] as usize & 0x7f) << 14)
        | ((bytes[2] as usize & 0x7f) << 7)
        | (bytes[3] as usize & 0x7f)
}

/// ID3 text frames start with an encoding byte.
pub fn decoded_text(content: &[u8]) -> Option<String> {
    let encoding = *content.first()?;
    let body = &content[1..];
    let text = match encoding {
        0 => body.iter().map(|byte| *byte as char).collect::<String>(),
        1 => decode_utf16(body, true),
        2 => decode_utf16(body, false),
        3 => String::from_utf8_lossy(body).into_owned(),
        _ => return None,
    };
    // Tags are NUL-padded and may contain several values.
    let text = text
        .split('\0')
        .map(str::trim)
        .find(|part| !part.is_empty())
        .unwrap_or_default()
        .to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn decode_utf16(bytes: &[u8], with_bom: bool) -> String {
    let mut units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    // A little-endian BOM decodes to 0xFEFF and a big-endian one to 0xFFFE.
    let mut big_endian = false;
    if with_bom && !units.is_empty() {
        match units[0] {
            0xFEFF => {
                units.remove(0);
            }
            0xFFFE => {
                units.remove(0);
                big_endian = true;
            }
            _ => {}
        }
    }
    if big_endian {
        units = units.into_iter().map(|unit| unit.swap_bytes()).collect();
    }
    String::from_utf16_lossy(&units)
}

// ------------------------------------------------------------------ duration

#[cfg(feature = "local-playback")]
fn duration_ms(path: &Path) -> u64 {
    use rodio::Source;
    let Ok(file) = std::fs::File::open(path) else {
        return 0;
    };
    let Ok(decoder) = rodio::Decoder::new(std::io::BufReader::new(file)) else {
        return 0;
    };
    decoder
        .total_duration()
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(not(feature = "local-playback"))]
fn duration_ms(_path: &Path) -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(id: &str, text: &str) -> Vec<u8> {
        // Encoding byte 3 = UTF-8, which every modern tagger writes.
        let mut content = vec![3u8];
        content.extend_from_slice(text.as_bytes());
        let mut frame = id.as_bytes().to_vec();
        frame.extend_from_slice(&(content.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&content);
        frame
    }

    fn id3(frames: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = frames.iter().flatten().copied().collect();
        let mut data = b"ID3".to_vec();
        data.extend_from_slice(&[3, 0, 0]);
        let size = body.len() as u32;
        data.extend_from_slice(&[
            ((size >> 21) & 0x7f) as u8,
            ((size >> 14) & 0x7f) as u8,
            ((size >> 7) & 0x7f) as u8,
            (size & 0x7f) as u8,
        ]);
        data.extend_from_slice(&body);
        data
    }

    #[test]
    fn reads_id3v23_frames() {
        let data = id3(&[
            frame("TIT2", "Kawa"),
            frame("TPE1", "Zespół"),
            frame("TALB", "Płyta"),
        ]);
        let tags = parse_id3(&data).unwrap();
        assert_eq!(tags.title.as_deref(), Some("Kawa"));
        assert_eq!(tags.artist.as_deref(), Some("Zespół"));
        assert_eq!(tags.album.as_deref(), Some("Płyta"));
    }

    #[test]
    fn decodes_utf16_with_bom() {
        let mut content = vec![1u8];
        content.extend_from_slice(&0xFEFFu16.to_le_bytes());
        for unit in "Zażółć".encode_utf16() {
            content.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decoded_text(&content).as_deref(), Some("Zażółć"));
    }

    #[test]
    fn splits_artist_and_title() {
        assert_eq!(
            split_name("Daft Punk - Get Lucky"),
            (Some("Daft Punk".to_string()), "Get Lucky".to_string())
        );
        assert_eq!(
            split_name("Bez myślnika"),
            (None, "Bez myślnika".to_string())
        );
    }

    #[test]
    fn only_audio_extensions_are_scanned() {
        assert!(is_audio(Path::new("/muzyka/a.MP3")));
        assert!(is_audio(Path::new("/muzyka/a.flac")));
        assert!(!is_audio(Path::new("/muzyka/cover.jpg")));
        assert!(!is_audio(Path::new("/muzyka/notes.txt")));
    }

    #[test]
    fn builds_tracks_with_file_name_fallback() {
        let track = track_from_path(Path::new("/muzyka/Kult - Polska.mp3")).unwrap();
        assert_eq!(track.name, "Polska");
        assert_eq!(track.artists_line(), "Kult");
        assert!(track.album.is_some());
        assert!(is_local_id(track.id.as_deref().unwrap()));
        assert_eq!(
            path_of(&track).unwrap(),
            PathBuf::from("/muzyka/Kult - Polska.mp3")
        );
    }
}
