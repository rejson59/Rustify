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
    /// `file://` URL of the cover we unpacked from the tag into the cache dir.
    pub cover: Option<String>,
    /// The raw APIC picture (before it is written to disk).
    pub picture: Option<Picture>,
}

#[derive(Clone, PartialEq)]
pub struct Picture {
    /// `image/jpeg`, `image/png`, …
    pub mime: String,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("mime", &self.mime)
            .field("bytes", &self.data.len())
            .finish()
    }
}

/// Bigger pictures are skipped — they only cost memory in the UI.
const MAX_PICTURE: usize = 4 * 1024 * 1024;

impl Picture {
    /// Extension for the cache file, guessed from the mime type (or the bytes).
    pub fn extension(&self) -> &'static str {
        match self.mime.as_str() {
            "image/png" => "png",
            _ => {
                if self.data.starts_with(&[0x89, b'P', b'N', b'G']) {
                    "png"
                } else {
                    "jpg"
                }
            }
        }
    }
}

/// Read the tags we care about: ID3v2 for mp3, Vorbis comments for flac and
/// ogg/opus, MP4 atoms for m4a. Everything else falls back to the file name.
pub fn read_tags(path: &Path) -> Option<Tags> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let data = std::fs::read(path).ok()?;
    let mut tags = match extension.as_str() {
        "mp3" => parse_id3(&data)?,
        "flac" => parse_flac(&data)?,
        "ogg" | "oga" | "opus" => parse_ogg(&data)?,
        "m4a" => parse_mp4(&data)?,
        _ => return None,
    };
    if tags.title.is_none() && tags.artist.is_none() && tags.album.is_none() {
        return None;
    }
    if let Some(picture) = tags.picture.as_ref() {
        if let Some(url) = cache_picture(path, picture) {
            tags.cover = Some(url);
        }
    }
    Some(tags)
}

/// Write an embedded cover next to the other cached artwork and return a
/// `file://` URL the image loader understands.
fn cache_picture(audio: &Path, picture: &Picture) -> Option<String> {
    let directory = crate::config::cache_dir().join("covers");
    std::fs::create_dir_all(&directory).ok()?;

    let key = audio.to_string_lossy();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let file = directory.join(format!("{hash:016x}.{}", picture.extension()));
    if !file.exists() {
        std::fs::write(&file, &picture.data).ok()?;
    }
    Some(format!("file://{}", file.to_string_lossy()))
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
            "APIC" => tags.picture = parse_apic(content),
            "PIC" => tags.picture = parse_pic(content),
            _ => {}
        }
        offset = end;
    }

    Some(tags)
}

/// `APIC`: encoding, mime\0, picture type, description\0, data.
fn parse_apic(content: &[u8]) -> Option<Picture> {
    let (&encoding, rest) = content.split_first()?;
    let mime_end = rest.iter().position(|byte| *byte == 0)?;
    let mime = String::from_utf8_lossy(&rest[..mime_end]).to_string();
    let rest = &rest[mime_end + 1..];
    // Picture type byte, then the description (terminated per the encoding).
    let rest = rest.get(1..)?;
    let data = skip_description(rest, encoding)?;
    build_picture(mime, data)
}

/// `PIC` (ID3v2.2): encoding, 3-letter image format, picture type, description\0, data.
fn parse_pic(content: &[u8]) -> Option<Picture> {
    let (&encoding, rest) = content.split_first()?;
    let format = std::str::from_utf8(rest.get(..3)?)
        .ok()?
        .to_ascii_lowercase();
    let rest = rest.get(3..)?;
    let rest = rest.get(1..)?;
    let data = skip_description(rest, encoding)?;
    let mime = match format.as_str() {
        "png" => "image/png".to_string(),
        _ => "image/jpeg".to_string(),
    };
    build_picture(mime, data)
}

/// Walk past the description string (one NUL for single-byte encodings, two
/// bytes per UTF-16 unit).
fn skip_description(bytes: &[u8], encoding: u8) -> Option<&[u8]> {
    if encoding == 1 || encoding == 2 {
        let mut index = 0;
        while index + 1 < bytes.len() {
            if bytes[index] == 0 && bytes[index + 1] == 0 {
                return bytes.get(index + 2..);
            }
            index += 2;
        }
        None
    } else {
        let end = bytes.iter().position(|byte| *byte == 0)?;
        bytes.get(end + 1..)
    }
}

fn build_picture(mime: String, data: &[u8]) -> Option<Picture> {
    if data.is_empty() || data.len() > MAX_PICTURE {
        return None;
    }
    // Some taggers write a stale mime; sniff the common magic numbers instead.
    let mime = if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png".to_string()
    } else if data.starts_with(&[0xff, 0xd8]) {
        "image/jpeg".to_string()
    } else if mime.starts_with("image/") {
        mime
    } else {
        "image/jpeg".to_string()
    };
    Some(Picture {
        mime,
        data: data.to_vec(),
    })
}

/// FLAC metadata: `fLaC`, then a chain of blocks. We read `VORBIS_COMMENT`
/// (type 4), `PICTURE` (type 6) and `STREAMINFO` (type 0, for the duration).
pub fn parse_flac(data: &[u8]) -> Option<Tags> {
    if data.len() < 8 || &data[0..4] != b"fLaC" {
        return None;
    }
    let mut tags = Tags::default();
    let mut offset = 4;

    while offset + 4 <= data.len() {
        let header = data[offset];
        let last = header & 0x80 != 0;
        let block_type = header & 0x7f;
        let length = ((data[offset + 1] as usize) << 16)
            | ((data[offset + 2] as usize) << 8)
            | data[offset + 3] as usize;
        let start = offset + 4;
        let end = start.saturating_add(length).min(data.len());
        if start >= end {
            break;
        }
        let block = &data[start..end];

        match block_type {
            4 => read_vorbis_comment(block, &mut tags),
            6 => {
                if tags.picture.is_none() {
                    tags.picture = parse_flac_picture(block);
                }
            }
            _ => {}
        }

        offset = end;
        if last {
            break;
        }
    }

    Some(tags)
}

/// Vorbis comments: `KEY=value`, UTF-8, all uppercase keys.
fn read_vorbis_comment(block: &[u8], tags: &mut Tags) {
    read_comments(block, tags);
}

/// The comment packet shared by FLAC, Vorbis and Opus: vendor string, count,
/// then `KEY=value` entries. `METADATA_BLOCK_PICTURE` carries base64 artwork.
fn read_comments(block: &[u8], tags: &mut Tags) {
    let Some(vendor_len) = read_u32_le(block, 0) else {
        return;
    };
    let mut offset = 4 + vendor_len as usize;
    let Some(count) = read_u32_le(block, offset) else {
        return;
    };
    offset += 4;

    for _ in 0..count {
        let Some(length) = read_u32_le(block, offset) else {
            return;
        };
        let start = offset + 4;
        let end = start.saturating_add(length as usize).min(block.len());
        if start >= end {
            return;
        }
        let entry = String::from_utf8_lossy(&block[start..end]).to_string();
        offset = end;

        let Some((key, value)) = entry.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.to_ascii_uppercase().as_str() {
            "TITLE" if tags.title.is_none() => tags.title = Some(value.to_string()),
            "ARTIST" if tags.artist.is_none() => tags.artist = Some(value.to_string()),
            "ALBUM" if tags.album.is_none() => tags.album = Some(value.to_string()),
            "METADATA_BLOCK_PICTURE" if tags.picture.is_none() => {
                if let Some(picture) = decode_block_picture(value) {
                    tags.picture = Some(picture);
                }
            }
            _ => {}
        }
    }
}

/// FLAC `PICTURE` block: mime, description, dimensions, then the image bytes.
fn parse_flac_picture(block: &[u8]) -> Option<Picture> {
    let mime_len = read_u32_be(block, 4)? as usize;
    let mime = String::from_utf8_lossy(block.get(8..8 + mime_len)?).to_string();
    let mut offset = 8 + mime_len;
    let description_len = read_u32_be(block, offset)? as usize;
    offset += 4 + description_len;
    // width, height, depth, colours
    offset += 16;
    let data_len = read_u32_be(block, offset)? as usize;
    offset += 4;
    let data = block.get(offset..offset + data_len)?;
    build_picture(mime, data)
}

/// Ogg Vorbis / Opus: walk the pages, collect the first packets and read the
/// comment packet (`\x03vorbis…` or `OpusTags…`).
pub fn parse_ogg(data: &[u8]) -> Option<Tags> {
    let packets = ogg_packets(data)?;
    let mut tags = Tags::default();
    let mut found = false;

    for packet in &packets {
        if let Some(body) = packet.strip_prefix(b"OpusTags".as_slice()) {
            read_comments(body, &mut tags);
            found = true;
        } else if packet.len() > 7 && packet[0] == 3 && &packet[1..7] == b"vorbis" {
            read_comments(&packet[7..], &mut tags);
            found = true;
        }
    }

    found.then_some(tags)
}

/// Reassemble the first packets of the first logical stream.
fn ogg_packets(data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut offset = 0;
    let mut pages = 0;

    while offset + 27 <= data.len() && pages < 16 {
        if &data[offset..offset + 4] != b"OggS" {
            return None;
        }
        let segments = data[offset + 26] as usize;
        let table = data.get(offset + 27..offset + 27 + segments)?;
        let mut body = offset + 27 + segments;

        for length in table {
            let length = *length as usize;
            let end = (body + length).min(data.len());
            current.extend_from_slice(data.get(body..end)?);
            body = end;
            // A short segment closes the packet.
            if length < 255 {
                packets.push(std::mem::take(&mut current));
                if packets.len() >= 8 {
                    return Some(packets);
                }
            }
        }
        offset = body;
        pages += 1;
    }

    (!packets.is_empty()).then_some(packets)
}

/// MP4 / M4A: `moov.udta.meta.ilst` holds the tags and the cover.
pub fn parse_mp4(data: &[u8]) -> Option<Tags> {
    let moov = find_box(data, b"moov")?;
    let udta = find_box(moov, b"udta")?;
    let meta = find_box(udta, b"meta")?;
    // `meta` is a full box: skip version + flags.
    let ilst = find_box(meta.get(4..)?, b"ilst")?;

    let mut tags = Tags::default();
    for (kind, payload) in boxes(ilst) {
        let Some((data_type, value)) = first_data(payload) else {
            continue;
        };
        match &kind {
            b"\xA9nam" => tags.title = text_value(value).or(tags.title),
            b"\xA9ART" => tags.artist = text_value(value).or(tags.artist),
            b"\xA9alb" => tags.album = text_value(value).or(tags.album),
            b"covr" => {
                if tags.picture.is_none() {
                    // 13 = JPEG, 14 = PNG.
                    let mime = if data_type == 14 {
                        "image/png"
                    } else {
                        "image/jpeg"
                    };
                    tags.picture = build_picture(mime.to_string(), value);
                }
            }
            _ => {}
        }
    }

    Some(tags)
}

/// Every child box of a container as `(4-byte type, payload)`.
fn boxes(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut found = Vec::new();
    let mut offset = 0;
    while offset + 8 <= data.len() {
        let size = u32::from_be_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        let mut kind = [0u8; 4];
        kind.copy_from_slice(&data[offset + 4..offset + 8]);
        // A size of 0 means "until the end of the file"; 1 means 64-bit size.
        let end = match size {
            0 => data.len(),
            1 => {
                let Some(large) = data.get(offset + 8..offset + 16) else {
                    break;
                };
                let size = u64::from_be_bytes([
                    large[0], large[1], large[2], large[3], large[4], large[5], large[6], large[7],
                ]) as usize;
                (offset + size).min(data.len())
            }
            size => (offset + size).min(data.len()),
        };
        let header = if size == 1 { 16 } else { 8 };
        if end <= offset + header {
            break;
        }
        found.push((kind, &data[offset + header..end]));
        offset = end;
    }
    found
}

fn find_box<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data)
        .into_iter()
        .find(|(candidate, _)| candidate == kind)
        .map(|(_, payload)| payload)
}

/// The first `data` child: `(type, bytes)` — type 1 = text, 13 = JPEG, 14 = PNG.
fn first_data(item: &[u8]) -> Option<(u32, &[u8])> {
    let (_, payload) = boxes(item)
        .into_iter()
        .find(|(kind, _)| kind == b"data")?;
    let header = payload.get(..8)?;
    // The data type lives in the low 24 bits of the version/flags word.
    let data_type =
        ((header[1] as u32) << 16) | ((header[2] as u32) << 8) | header[3] as u32;
    payload.get(8..).map(|value| (data_type, value))
}

fn text_value(value: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(value).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// `METADATA_BLOCK_PICTURE` is a base64 FLAC `PICTURE` block.
fn decode_block_picture(value: &str) -> Option<Picture> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value.trim())
        .ok()?;
    parse_flac_picture(&bytes)
}

fn read_u32_be(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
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
    fn reads_embedded_cover() {
        let mut content = vec![0u8]; // latin-1 description
        content.extend_from_slice(b"image/jpeg\0");
        content.push(3); // picture type: front cover
        content.push(0); // empty description
        content.extend_from_slice(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10]);

        let mut frame_bytes = b"APIC".to_vec();
        frame_bytes.extend_from_slice(&(content.len() as u32).to_be_bytes());
        frame_bytes.extend_from_slice(&[0, 0]);
        frame_bytes.extend_from_slice(&content);

        let tags = parse_id3(&id3(&[frame("TIT2", "Utwór"), frame_bytes])).unwrap();
        let picture = tags.picture.expect("cover parsed");
        assert_eq!(picture.mime, "image/jpeg");
        assert_eq!(picture.extension(), "jpg");
        assert_eq!(picture.data.len(), 6);
    }

    #[test]
    fn utf16_descriptions_are_skipped() {
        let mut content = vec![1u8]; // UTF-16
        content.extend_from_slice(b"image/png\0");
        content.push(3);
        content.extend_from_slice(&[0x00, 0x00]); // empty UTF-16 description
        content.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d]);

        let picture = parse_apic(&content).expect("cover parsed");
        assert_eq!(picture.mime, "image/png");
        assert_eq!(picture.extension(), "png");
    }

    fn vorbis_comment(entries: &[(&str, &str)]) -> Vec<u8> {
        let vendor = b"rustify";
        let mut block = (vendor.len() as u32).to_le_bytes().to_vec();
        block.extend_from_slice(vendor);
        block.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (key, value) in entries {
            let entry = format!("{key}={value}");
            block.extend_from_slice(&(entry.len() as u32).to_le_bytes());
            block.extend_from_slice(entry.as_bytes());
        }
        block
    }

    fn flac_block(block_type: u8, payload: &[u8], last: bool) -> Vec<u8> {
        let mut block = vec![if last { block_type | 0x80 } else { block_type }];
        let length = payload.len() as u32;
        block.extend_from_slice(&[
            ((length >> 16) & 0xff) as u8,
            ((length >> 8) & 0xff) as u8,
            (length & 0xff) as u8,
        ]);
        block.extend_from_slice(payload);
        block
    }

    #[test]
    fn reads_flac_vorbis_comments() {
        let comments = vorbis_comment(&[
            ("TITLE", "Noc"),
            ("ARTIST", "Mira Vale"),
            ("ALBUM", "Miasto"),
        ]);
        let mut data = b"fLaC".to_vec();
        data.extend_from_slice(&flac_block(4, &comments, true));

        let tags = parse_flac(&data).expect("flac tags");
        assert_eq!(tags.title.as_deref(), Some("Noc"));
        assert_eq!(tags.artist.as_deref(), Some("Mira Vale"));
        assert_eq!(tags.album.as_deref(), Some("Miasto"));
    }

    #[test]
    fn reads_flac_picture() {
        let mime = b"image/png";
        let payload = [0u8, 0, 0, 3]; // picture type
        let mut block = payload.to_vec();
        block.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        block.extend_from_slice(mime);
        block.extend_from_slice(&0u32.to_be_bytes()); // no description
        block.extend_from_slice(&[0u8; 16]); // width/height/depth/colours
        let picture = [0x89u8, b'P', b'N', b'G', 0x0d, 0x0a];
        block.extend_from_slice(&(picture.len() as u32).to_be_bytes());
        block.extend_from_slice(&picture);

        let mut data = b"fLaC".to_vec();
        data.extend_from_slice(&flac_block(4, &vorbis_comment(&[("TITLE", "Noc")]), false));
        data.extend_from_slice(&flac_block(6, &block, true));

        let tags = parse_flac(&data).expect("flac tags");
        let picture = tags.picture.expect("cover");
        assert_eq!(picture.mime, "image/png");
        assert_eq!(picture.data.len(), 6);
    }

    fn ogg_page(payload: &[u8]) -> Vec<u8> {
        let mut page = b"OggS".to_vec();
        page.extend_from_slice(&[0, 0]); // version + header type
        page.extend_from_slice(&[0u8; 8]); // granule position
        page.extend_from_slice(&[0u8; 4]); // serial
        page.extend_from_slice(&[0u8; 4]); // sequence
        page.extend_from_slice(&[0u8; 4]); // checksum
        page.push(1); // one segment
        page.push(payload.len() as u8);
        page.extend_from_slice(payload);
        page
    }

    #[test]
    fn reads_opus_comments() {
        let mut comment = b"OpusTags".to_vec();
        comment.extend_from_slice(&vorbis_comment(&[
            ("TITLE", "Miasto"),
            ("ARTIST", "Beton"),
            ("ALBUM", "Blok"),
        ]));

        let mut data = ogg_page(b"OpusHead");
        data.extend_from_slice(&ogg_page(&comment));

        let tags = parse_ogg(&data).expect("opus tags");
        assert_eq!(tags.title.as_deref(), Some("Miasto"));
        assert_eq!(tags.artist.as_deref(), Some("Beton"));
        assert_eq!(tags.album.as_deref(), Some("Blok"));
    }

    #[test]
    fn reads_vorbis_comments_from_ogg() {
        let mut comment = vec![3u8];
        comment.extend_from_slice(b"vorbis");
        comment.extend_from_slice(&vorbis_comment(&[("TITLE", "Noc")]));

        let mut identification = vec![1u8];
        identification.extend_from_slice(b"vorbis");
        let mut data = ogg_page(&identification);
        data.extend_from_slice(&ogg_page(&comment));

        let tags = parse_ogg(&data).expect("vorbis tags");
        assert_eq!(tags.title.as_deref(), Some("Noc"));
    }

    #[test]
    fn decodes_base64_pictures() {
        use base64::Engine as _;
        let mime = b"image/jpeg";
        let mut block = vec![0u8, 0, 0, 3];
        block.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        block.extend_from_slice(mime);
        block.extend_from_slice(&0u32.to_be_bytes());
        block.extend_from_slice(&[0u8; 16]);
        let picture = [0xffu8, 0xd8, 0xff, 0xe0];
        block.extend_from_slice(&(picture.len() as u32).to_be_bytes());
        block.extend_from_slice(&picture);

        let encoded = base64::engine::general_purpose::STANDARD.encode(&block);
        let decoded = decode_block_picture(&encoded).expect("picture");
        assert_eq!(decoded.mime, "image/jpeg");
        assert_eq!(decoded.data.len(), 4);
    }

    fn mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut block = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
        block.extend_from_slice(kind);
        block.extend_from_slice(payload);
        block
    }

    fn mp4_item(kind: &[u8; 4], data_type: u32, value: &[u8]) -> Vec<u8> {
        let mut header = vec![0u8];
        header.extend_from_slice(&data_type.to_be_bytes()[1..]);
        header.extend_from_slice(&[0u8; 4]); // locale
        let mut data = header;
        data.extend_from_slice(value);
        mp4_box(kind, &mp4_box(b"data", &data))
    }

    #[test]
    fn reads_m4a_tags_and_cover() {
        let mut ilst = mp4_item(b"\xA9nam", 1, "Miasto".as_bytes());
        ilst.extend_from_slice(&mp4_item(b"\xA9ART", 1, "Beton".as_bytes()));
        ilst.extend_from_slice(&mp4_item(b"\xA9alb", 1, "Blok".as_bytes()));
        ilst.extend_from_slice(&mp4_item(b"covr", 13, &[0xff, 0xd8, 0xff, 0xe0]));

        let mut meta = vec![0u8; 4]; // version + flags
        meta.extend_from_slice(&mp4_box(b"ilst", &ilst));

        let mut udta = mp4_box(b"meta", &meta);
        let mut moov = Vec::new();
        moov.append(&mut udta);

        let mut data = mp4_box(b"ftyp", b"M4A ");
        data.extend_from_slice(&mp4_box(b"moov", &moov));

        let tags = parse_mp4(&data).expect("m4a tags");
        assert_eq!(tags.title.as_deref(), Some("Miasto"));
        assert_eq!(tags.artist.as_deref(), Some("Beton"));
        assert_eq!(tags.album.as_deref(), Some("Blok"));
        let picture = tags.picture.expect("cover");
        assert_eq!(picture.mime, "image/jpeg");
        assert_eq!(picture.data.len(), 4);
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
