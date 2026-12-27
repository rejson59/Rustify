//! A tiny "async runtime": background threads that send `Event`s back to the UI
//! thread through a channel, and ask egui for a repaint when they are done.

use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui;

use crate::lyrics::Lyrics;

use crate::spotify::auth::StoredToken;
use crate::spotify::{
    Album, Artist, Device, Episode, PlaybackState, Playlist, SearchResults, Show, Track,
    UserProfile,
};

#[derive(Debug)]
pub enum Event {
    /// The URL the user should open in a browser.
    AuthUrl(String),
    AuthFailed(String),
    LoggedIn {
        token: StoredToken,
        profile: UserProfile,
    },
    Profile(UserProfile),
    Playlists(Vec<Playlist>),
    Playlist(Box<Playlist>),
    LikedSongs(Vec<Track>),
    Recent(Vec<Track>),
    /// The user's most played tracks / artists ("Twoje top …").
    TopTracks(Vec<Track>),
    TopArtists(Vec<Artist>),
    Search(String, SearchResults),
    Album(Box<Album>),
    Artist(Box<Artist>),
    ArtistTopTracks(String, Vec<Track>),
    ArtistAlbums(String, Vec<Album>),
    SavedAlbums(Vec<Album>),
    FollowedArtists(Vec<Artist>),
    Shows(Vec<Show>),
    NewReleases(Vec<Album>),
    Show(Box<Show>),
    /// Episodes saved to the user's library.
    SavedEpisodes(Vec<Episode>),
    /// Lyrics for a track id: `None` lines mean "no entry", `Err` a failed lookup.
    Lyrics(String, Result<Lyrics, String>),
    /// "Utwory lokalne" finished scanning.
    LocalTracks(Vec<Track>),
    PlaylistCreated(Box<Playlist>),
    Queue(Vec<Track>),
    /// Accent colour extracted from a cover (`url`, `colour`).
    Palette(String, egui::Color32),
    /// Local Connect device: the name when it registered, or why it failed.
    LocalDevice(Result<String, String>),
    Playback(Option<PlaybackState>),
    Devices(Vec<Device>),
    /// A control command (play/pause/seek/…) finished successfully.
    Done(String),
    Error(String),
}

#[derive(Clone)]
pub struct Net {
    ctx: egui::Context,
    tx: Sender<Event>,
}

impl Net {
    pub fn new(ctx: egui::Context) -> (Self, Receiver<Event>) {
        let (tx, rx) = channel();
        (Self { ctx, tx }, rx)
    }

    pub fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        self.ctx.request_repaint();
    }

    /// Run `job` on a background thread. The job gets a `&Net` so it can emit
    /// progress events before it produces its final one.
    pub fn spawn<F>(&self, job: F)
    where
        F: FnOnce(&Net) -> Option<Event> + Send + 'static,
    {
        let net = self.clone();
        std::thread::spawn(move || {
            if let Some(event) = job(&net) {
                net.send(event);
            }
        });
    }
}
