//! Demo mode: a handful of made-up playlists so you can look around Rustify
//! (and see the UI in screenshots) without a Spotify account.
//!
//! Start it with `cargo run -- --demo`.

use eframe::egui;

use crate::spotify::models::*;

/// (title, artist, album, duration in seconds)
const CATALOG: &[(&str, &str, &str, u64)] = &[
    ("Neon Owls", "Kite Season", "Night Drive", 217),
    ("Paper Planes", "Mira Vale", "Slow Motion", 194),
    ("Kraków 4 AM", "Beton", "Miasto nie śpi", 232),
    ("Glass Garden", "Aurelia", "Bloom", 205),
    ("Static Bloom", "Kite Season", "Night Drive", 248),
    ("Srebrny deszcz", "Beton", "Miasto nie śpi", 189),
    ("Undertow", "Mira Vale", "Slow Motion", 221),
    ("Lighthouse", "Hollow Coast", "Tides", 263),
    ("Космос", "Vektor", "Orbita", 210),
    ("Sunroom", "Aurelia", "Bloom", 176),
    ("Midnight Bus", "Hollow Coast", "Tides", 234),
    ("Ostatni tramwaj", "Beton", "Miasto nie śpi", 201),
    ("Featherweight", "Nina Ostra", "Quiet Loud", 187),
    ("Copper Sky", "Vektor", "Orbita", 244),
    ("Slow Motion", "Mira Vale", "Slow Motion", 258),
    ("Ferry Lights", "Hollow Coast", "Tides", 229),
    ("Papierowy księżyc", "Beton", "Miasto nie śpi", 215),
    ("Honey Static", "Nina Ostra", "Quiet Loud", 198),
    ("Low Orbit", "Vektor", "Orbita", 236),
    ("Dobra noc", "Zuzanna Kres", "Sny", 207),
    ("Blue Hour", "Kite Season", "Night Drive", 252),
    ("Wyspa", "Zuzanna Kres", "Sny", 193),
    ("Paper Boats", "Aurelia", "Bloom", 181),
    ("Half Light", "Nina Ostra", "Quiet Loud", 224),
    ("Tramwajowy blues", "Beton", "Miasto nie śpi", 240),
    ("Salt", "Hollow Coast", "Tides", 216),
    ("Świt", "Zuzanna Kres", "Sny", 199),
    ("Rooftop Cinema", "Kite Season", "Night Drive", 231),
];

struct DemoPlaylist {
    public: bool,
    id: &'static str,
    name: &'static str,
    description: &'static str,
    owner: &'static str,
    tracks: &'static [usize],
}

const PLAYLISTS: &[DemoPlaylist] = &[
    DemoPlaylist {
        public: true,
        id: "demo-coding",
        name: "Coding Flow",
        description: "Rust się sam nie napisze. Lo-fi bez wokali, zero rozpraszania.",
        owner: "Rustify",
        tracks: &[0, 4, 7, 13, 18, 20, 23, 27, 9, 15],
    },
    DemoPlaylist {
        public: true,
        id: "demo-polska",
        name: "Polski sen",
        description: "Beton, Zuzanna Kres i reszta — najlepsze z domestic scene.",
        owner: "Rustify",
        tracks: &[2, 5, 11, 16, 19, 21, 24, 26],
    },
    DemoPlaylist {
        public: true,
        id: "demo-night",
        name: "Night Drive",
        description: "Na trasę po mieście o drugiej w nocy.",
        owner: "Mira Vale",
        tracks: &[0, 4, 20, 27, 12, 8, 14, 25],
    },
    DemoPlaylist {
        public: true,
        id: "demo-focus",
        name: "Deep Focus",
        description: "Ambient i delikatne bity do pracy z kodem.",
        owner: "Rustify",
        tracks: &[3, 9, 22, 17, 15, 6, 13],
    },
    DemoPlaylist {
        public: true,
        id: "demo-ranek",
        name: "Dobry ranek",
        description: "Kawa, słońce, spokojny start dnia.",
        owner: "Zuzanna Kres",
        tracks: &[26, 21, 19, 3, 9, 23, 10],
    },
    DemoPlaylist {
        public: false,
        id: "demo-garage",
        name: "Garage Rock Revival",
        description: "Gitary, które brzmią jak nagrane w jednym pokoju.",
        owner: "Nina Ostra",
        tracks: &[12, 17, 23, 7, 25, 1],
    },
];

fn track_uri(index: usize) -> String {
    format!("spotify:track:demo-{index}")
}

pub fn track(index: usize) -> Track {
    let (name, artist_name, album_name, seconds) = CATALOG[index % CATALOG.len()];
    Track {
        id: Some(format!("demo-{index}")),
        name: name.to_string(),
        duration_ms: seconds * 1000,
        artists: vec![artist_meta(artist_name)],
        album: Some(album_meta(album_name, artist_name)),
        track_number: (index % 8 + 1) as u32,
        uri: track_uri(index),
        explicit: false,
        is_playable: Some(true),
    }
}

fn hash_of(value: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in value.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    hash
}

fn genres_of(name: &str) -> Vec<String> {
    let all = [
        "indie",
        "lo-fi",
        "alternative",
        "polish indie",
        "dream pop",
        "ambient",
        "synthwave",
    ];
    let hash = hash_of(name) as usize;
    vec![
        all[hash % all.len()].to_string(),
        all[(hash / 7) % all.len()].to_string(),
    ]
}

fn artist_meta(name: &str) -> Artist {
    let hash = hash_of(name);
    Artist {
        id: Some(format!("demo-artist-{}", slug(name))),
        name: name.to_string(),
        images: Vec::new(),
        genres: genres_of(name),
        followers: Some(Followers {
            total: 12_000 + (hash % 900_000) as u64,
        }),
        popularity: Some(38 + (hash % 60) as u32),
        uri: format!("spotify:artist:demo-{}", slug(name)),
    }
}

fn album_meta(name: &str, artist_name: &str) -> Album {
    let hash = hash_of(name);
    let year = 2018 + (hash % 7);
    Album {
        id: Some(format!("demo-album-{}", slug(name))),
        name: name.to_string(),
        images: Vec::new(),
        artists: vec![artist_meta(artist_name)],
        release_date: Some(year.to_string()),
        total_tracks: Some(catalog_tracks(name).len() as u32),
        // A few "singles" so the discography tabs have something to filter.
        album_type: Some(if hash % 4 == 0 { "single" } else { "album" }.to_string()),
        uri: format!("spotify:album:demo-{}", slug(name)),
        tracks: None,
        label: Some("Rustify Records".to_string()),
        copyrights: vec![Copyright {
            text: format!("℗ {year} Rustify Records"),
        }],
        genres: genres_of(name),
    }
}

/// Indices of every catalog entry that belongs to `album`.
fn catalog_tracks(album_name: &str) -> Vec<usize> {
    CATALOG
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.2 == album_name)
        .map(|(index, _)| index)
        .collect()
}

/// Every album in the demo catalog, with its track list filled in.
pub fn albums() -> Vec<Album> {
    let mut names: Vec<&str> = Vec::new();
    for entry in CATALOG {
        if !names.contains(&entry.2) {
            names.push(entry.2);
        }
    }

    names
        .into_iter()
        .map(|album_name| {
            let artist = CATALOG
                .iter()
                .find(|entry| entry.2 == album_name)
                .map(|entry| entry.1)
                .unwrap_or("Rustify");
            let indices = catalog_tracks(album_name);
            let mut album = album_meta(album_name, artist);
            album.total_tracks = Some(indices.len() as u32);
            album.tracks = Some(Page {
                total: Some(indices.len() as u32),
                items: indices.into_iter().map(track).collect(),
                next: None,
            });
            album
        })
        .collect()
}

/// Every artist in the demo catalog.
pub fn artists() -> Vec<Artist> {
    let mut names: Vec<&str> = Vec::new();
    for entry in CATALOG {
        if !names.contains(&entry.1) {
            names.push(entry.1);
        }
    }
    names.into_iter().map(artist_meta).collect()
}

pub fn album(id: &str) -> Option<Album> {
    albums()
        .into_iter()
        .find(|album| album.id.as_deref() == Some(id))
}

pub fn artist(id: &str) -> Option<Artist> {
    artists()
        .into_iter()
        .find(|artist| artist.id.as_deref() == Some(id))
}

// --------------------------------------------------------------- podcasts

/// (id, name, publisher, [(episode title, description, minutes, year-month-day)])
const SHOWS: &[(&str, &str, &str, &[(&str, &str, u64, &str)])] = &[
    (
        "demo-show-rust",
        "Rust w praktyce",
        "Rustify Studio",
        &[
            (
                "Dlaczego egui, a nie Electron",
                "Rozmawiamy o tym, ile RAM-u zjada przeglądarka w kliencie desktopowym i jak to wygląda w egui.",
                38,
                "2026-12-18",
            ),
            (
                "Borrow checker bez bólu",
                "Sześć wzorców, które sprawiają, że kompilator przestaje być wrogiem.",
                46,
                "2026-12-11",
            ),
            (
                "Async to nie zawsze odpowiedź",
                "Kiedy blocking + wątki w tle są po prostu lepsze — na przykładzie Rustify.",
                31,
                "2026-12-04",
            ),
            (
                "Wydajność UI: 16 ms",
                "Co robić, żeby klatka zawsze zdążyła się narysować.",
                27,
                "2026-11-27",
            ),
        ],
    ),
    (
        "demo-show-muzyka",
        "Muzyka bez filtra",
        "Nina Ostra",
        &[
            (
                "Skąd się bierze lo-fi",
                "O taśmach, szumie i tym, dlaczego wolimy niedoskonałe nagrania.",
                52,
                "2026-12-20",
            ),
            (
                "Polski sen, czyli scena domowa",
                "Beton, Zuzanna Kres i nagrywanie w kuchni.",
                44,
                "2026-12-13",
            ),
            (
                "Album, który zmienił wszystko",
                "Rozmowa o jednej płycie, do której wracamy od lat.",
                61,
                "2026-12-06",
            ),
        ],
    ),
];

pub fn shows() -> Vec<Show> {
    SHOWS
        .iter()
        .map(|(id, name, publisher, episodes)| {
            let items: Vec<Episode> = episodes
                .iter()
                .enumerate()
                .map(|(index, (title, description, minutes, released))| Episode {
                    id: Some(format!("{id}-{index}")),
                    name: title.to_string(),
                    description: Some(description.to_string()),
                    duration_ms: minutes * 60 * 1000,
                    release_date: Some(released.to_string()),
                    images: Vec::new(),
                    uri: format!("spotify:episode:{id}-{index}"),
                    episode_number: Some((episodes.len() - index) as u32),
                    show: None,
                    // One episode is half listened so the resume UI is visible.
                    resume_point: (index == 1).then(|| ResumePoint {
                        fully_played: false,
                        resume_position_ms: minutes * 60 * 1000 / 2,
                    }),
                })
                .collect();

            Show {
                id: Some(id.to_string()),
                name: name.to_string(),
                publisher: Some(publisher.to_string()),
                description: Some(format!("{name} — podcast {publisher}.")),
                images: Vec::new(),
                total_episodes: Some(items.len() as u32),
                uri: format!("spotify:show:{id}"),
                media_type: Some("audio".to_string()),
                episodes: Some(Page {
                    total: Some(items.len() as u32),
                    items,
                    next: None,
                }),
            }
        })
        .collect()
}

pub fn show(id: &str) -> Option<Show> {
    shows()
        .into_iter()
        .find(|show| show.id.as_deref() == Some(id))
}

pub fn artist_top_tracks(id: &str) -> Vec<Track> {
    (0..CATALOG.len())
        .map(track)
        .filter(|item| {
            item.artists
                .iter()
                .any(|artist| artist.id.as_deref() == Some(id))
        })
        .collect()
}

pub fn artist_albums(id: &str) -> Vec<Album> {
    albums()
        .into_iter()
        .filter(|album| {
            album
                .artists
                .iter()
                .any(|artist| artist.id.as_deref() == Some(id))
        })
        .collect()
}

fn slug(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

pub fn profile() -> UserProfile {
    UserProfile {
        id: "rustify-demo".to_string(),
        display_name: Some("Tryb demo".to_string()),
        images: Vec::new(),
        product: Some("premium".to_string()),
        country: Some("PL".to_string()),
        followers: Followers { total: 12 },
    }
}

pub fn devices() -> Vec<Device> {
    vec![
        Device {
            id: Some("demo-phone".to_string()),
            name: "Pixel 8".to_string(),
            kind: "Smartphone".to_string(),
            is_active: false,
            volume_percent: Some(64),
        },
        Device {
            id: Some("demo-laptop".to_string()),
            name: "MacBook Pro".to_string(),
            kind: "Computer".to_string(),
            is_active: true,
            volume_percent: Some(70),
        },
    ]
}

pub fn playlists() -> Vec<Playlist> {
    PLAYLISTS
        .iter()
        .map(|demo| Playlist {
            id: demo.id.to_string(),
            name: demo.name.to_string(),
            description: Some(demo.description.to_string()),
            images: Vec::new(),
            owner: Owner {
                id: Some(slug(demo.owner)),
                display_name: Some(demo.owner.to_string()),
            },
            tracks: Some(PlaylistTracks {
                total: demo.tracks.len() as u32,
                items: Vec::new(),
            }),
            uri: format!("spotify:playlist:{}", demo.id),
            snapshot_id: None,
            public: Some(demo.public),
        })
        .collect()
}

pub fn playlist(id: &str) -> Option<Playlist> {
    let demo = PLAYLISTS.iter().find(|demo| demo.id == id)?;
    let mut playlist = playlists()
        .into_iter()
        .find(|playlist| playlist.id == demo.id)?;
    playlist.tracks = Some(PlaylistTracks {
        total: demo.tracks.len() as u32,
        items: demo
            .tracks
            .iter()
            .map(|index| PlaylistTrack {
                track: Some(track(*index)),
                added_at: None,
            })
            .collect(),
    });
    Some(playlist)
}

/// Albums shown in "Twoja biblioteka" in demo mode.
pub fn saved_albums() -> Vec<Album> {
    albums()
}

pub fn liked_songs() -> Vec<Track> {
    [3, 9, 19, 21, 26, 12, 1, 15]
        .iter()
        .map(|index| track(*index))
        .collect()
}

pub fn recently_played() -> Vec<Track> {
    [0, 2, 24, 7, 19, 13]
        .iter()
        .map(|index| track(*index))
        .collect()
}

pub fn now_playing() -> PlaybackState {
    PlaybackState {
        is_playing: true,
        progress_ms: 42_000,
        item: Some(track(0)),
        device: Some(Device {
            id: Some("demo-laptop".to_string()),
            name: "MacBook Pro".to_string(),
            kind: "Computer".to_string(),
            is_active: true,
            volume_percent: Some(70),
        }),
        shuffle_state: false,
        repeat_state: "off".to_string(),
        currently_playing_type: Some("track".to_string()),
    }
}

pub fn search(query: &str) -> SearchResults {
    let needle = query.to_lowercase();
    let matches = |text: &str| text.to_lowercase().contains(&needle);

    let tracks: Vec<Track> = (0..CATALOG.len())
        .map(track)
        .filter(|item| {
            matches(&item.name) || matches(&item.artists_line()) || matches(&item.album_name())
        })
        .collect();

    let mut albums: Vec<Album> = Vec::new();
    for item in (0..CATALOG.len()).map(track) {
        let Some(album) = item.album.clone() else {
            continue;
        };
        if (matches(&album.name) || matches(&item.artists_line()))
            && !albums.iter().any(|known| known.name == album.name)
        {
            albums.push(album);
        }
    }

    let mut artists: Vec<Artist> = Vec::new();
    for item in (0..CATALOG.len()).map(track) {
        for artist in item.artists {
            if matches(&artist.name) && !artists.iter().any(|known| known.name == artist.name) {
                artists.push(artist);
            }
        }
    }

    let matched_playlists: Vec<Playlist> = playlists()
        .into_iter()
        .filter(|playlist| matches(&playlist.name))
        .collect();

    // Browsing a category ("Jazz", "Chill"…) has no literal match in the demo
    // catalog, so fall back to the whole catalog instead of an empty screen.
    let (tracks, albums, artists) = if tracks.is_empty() && albums.is_empty() && artists.is_empty()
    {
        let all = search("");
        (
            all.tracks.map(|page| page.items).unwrap_or_default(),
            all.albums.map(|page| page.items).unwrap_or_default(),
            all.artists.map(|page| page.items).unwrap_or_default(),
        )
    } else {
        (tracks, albums, artists)
    };

    let shows: Vec<Show> = shows()
        .into_iter()
        .filter(|show| {
            matches(&show.name)
                || show.publisher.as_deref().map(matches).unwrap_or(false)
                || show.description.as_deref().map(matches).unwrap_or(false)
        })
        .collect();

    SearchResults {
        tracks: Some(Page {
            total: Some(tracks.len() as u32),
            items: tracks,
            next: None,
        }),
        playlists: Some(Page {
            total: Some(matched_playlists.len() as u32),
            items: matched_playlists,
            next: None,
        }),
        albums: Some(Page {
            total: Some(albums.len() as u32),
            items: albums,
            next: None,
        }),
        artists: Some(Page {
            total: Some(artists.len() as u32),
            items: artists,
            next: None,
        }),
        shows: Some(Page {
            total: Some(shows.len() as u32),
            items: shows,
            next: None,
        }),
    }
}

/// Deterministic placeholder cover colours (no network needed).
pub fn cover_colors(seed: &str) -> (egui::Color32, egui::Color32) {
    let mut hash: u32 = 2166136261;
    for byte in seed.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let hue_a = (hash % 360) as f32;
    let hue_b = ((hash / 7) % 360) as f32;

    let first = hsl_to_rgb(hue_a, 0.55, 0.42);
    let second = hsl_to_rgb(hue_b, 0.65, 0.18);
    (first, second)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> egui::Color32 {
    let c = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let h = hue / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = lightness - c / 2.0;
    egui::Color32::from_rgb(
        ((r + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((g + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((b + m).clamp(0.0, 1.0) * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_demo_playlist_has_real_tracks() {
        for summary in playlists() {
            let detail = playlist(&summary.id).expect("demo playlist should exist");
            assert!(!detail.tracks().is_empty(), "{} is empty", detail.name);
            assert_eq!(detail.track_count() as usize, detail.tracks().len());
        }
    }

    #[test]
    fn demo_search_ignores_case() {
        let results = search("BETON");
        let tracks = results.tracks.expect("tracks").items;
        assert!(!tracks.is_empty());
        assert!(tracks
            .iter()
            .all(|track| track.artists_line().contains("Beton")));
    }

    #[test]
    fn cover_colours_are_stable_per_name() {
        assert_eq!(cover_colors("Coding Flow"), cover_colors("Coding Flow"));
        assert_ne!(cover_colors("Coding Flow"), cover_colors("Night Drive"));
    }

    #[test]
    fn demo_now_playing_is_a_playable_track() {
        let state = now_playing();
        assert!(state.is_playing);
        assert!(state.item.is_some());
        assert!(state.item.unwrap().duration_ms > 0);
    }
}
