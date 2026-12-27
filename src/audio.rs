//! Local playback: Rustify registers itself as a Spotify Connect device and
//! plays the audio itself, using `librespot`.
//!
//! This is what makes Rustify behave like the real Spotify client — the sound
//! comes out of *this* app, not out of a phone. It is feature-gated
//! (`local-playback`, on by default) so a headless/remote-only build stays lean.
//!
//! Everything runs on its own thread with a small tokio runtime; the UI is only
//! notified through `Event::LocalDevice`. Control flow stays where it was: the
//! Web API (`/me/player/*`) drives the device, because librespot *is* a Connect
//! device and receives those commands from Spotify's servers.

use std::sync::Arc;

use crate::net::{Event, Net};
use crate::spotify::Spotify;

/// The name Spotify shows in its device picker.
pub const DEVICE_NAME: &str = "Rustify";

/// Playback preferences. Changing them rebuilds the player in place (Spotify
/// also keeps playing at the new quality after a short hiccup).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality {
    /// 96, 160 or 320 kbps.
    pub bitrate: u16,
    /// Spotify's "Wyrównywanie głośności".
    pub normalise: bool,
    /// Gapless playback.
    pub gapless: bool,
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            bitrate: 160,
            normalise: true,
            gapless: true,
        }
    }
}

/// The UI's line to the audio thread: `set_quality` pushes new preferences.
#[derive(Clone, Default)]
pub struct Handle {
    #[cfg(feature = "local-playback")]
    tx: Option<tokio::sync::watch::Sender<Quality>>,
}

impl Handle {
    pub fn set_quality(&self, quality: Quality) {
        #[cfg(feature = "local-playback")]
        if let Some(tx) = &self.tx {
            // The receiver only goes away when the app is closing.
            let _ = tx.send(quality);
        }
        #[cfg(not(feature = "local-playback"))]
        let _ = quality;
    }
}

#[cfg(feature = "local-playback")]
mod imp {
    use std::time::Duration;

    use librespot::connect::{ConnectConfig, Spirc};
    use librespot::core::authentication::Credentials;
    use librespot::core::config::{DeviceType, SessionConfig};
    use librespot::core::session::Session;
    use librespot::playback::audio_backend;
    use librespot::playback::config::{AudioFormat, Bitrate, PlayerConfig};
    use librespot::playback::mixer::{self, MixerConfig};
    use librespot::playback::player::Player;

    use super::*;

    /// Start the Connect device on a background thread.
    pub fn spawn(spotify: Arc<Spotify>, net: Net, quality: Quality) -> Handle {
        let (tx, rx) = tokio::sync::watch::channel(quality);
        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    net.send(Event::LocalDevice(Err(format!(
                        "Nie mogę uruchomić wątku audio: {error}"
                    ))));
                    return;
                }
            };

            runtime.block_on(run(spotify, net, rx));
        });

        Handle { tx: Some(tx) }
    }

    async fn run(
        spotify: Arc<Spotify>,
        net: Net,
        mut quality_rx: tokio::sync::watch::Receiver<Quality>,
    ) {
        let Some(mixer_fn) = mixer::find(None) else {
            net.send(Event::LocalDevice(Err(
                "Brak miksera audio w tej kompilacji.".to_string(),
            )));
            return;
        };
        let Some(backend) = audio_backend::find(None) else {
            net.send(Event::LocalDevice(Err(
                "Brak backendu audio w tej kompilacji.".to_string(),
            )));
            return;
        };

        let mut session_config = SessionConfig::default();
        session_config.device_id = super::device_id(DEVICE_NAME);

        let mut announced = false;
        let mut last_error = String::new();

        loop {
            let token = match spotify.audio_token() {
                Ok(token) => token,
                Err(error) => {
                    let message = error.to_string();
                    if message != last_error {
                        net.send(Event::LocalDevice(Err(message.clone())));
                        last_error = message;
                    }
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    continue;
                }
            };

            let session = Session::new(session_config.clone(), None);
            if let Err(error) = session
                .connect(Credentials::with_access_token(&token), false)
                .await
            {
                let message = format!("Nie mogę połączyć się ze Spotify: {error}");
                if message != last_error {
                    net.send(Event::LocalDevice(Err(message.clone())));
                    last_error = message;
                }
                tokio::time::sleep(Duration::from_secs(10)).await;
                continue;
            }

            let mixer = match mixer_fn(MixerConfig::default()) {
                Ok(mixer) => mixer,
                Err(error) => {
                    net.send(Event::LocalDevice(Err(format!(
                        "Mikser audio nie wystartował: {error}"
                    ))));
                    return;
                }
            };

            let player = Player::new(
                player_config(*quality_rx.borrow_and_update()),
                session.clone(),
                mixer.get_soft_volume(),
                move || backend(None, AudioFormat::default()),
            );

            let config = ConnectConfig {
                name: DEVICE_NAME.to_string(),
                device_type: DeviceType::Computer,
                ..Default::default()
            };

            match Spirc::new(
                config,
                session.clone(),
                Credentials::with_access_token(&token),
                player,
                mixer,
            )
            .await
            {
                Ok((spirc, task)) => {
                    if !announced {
                        announced = true;
                        net.send(Event::LocalDevice(Ok(DEVICE_NAME.to_string())));
                    }

                    tokio::select! {
                        _ = task => {}
                        _ = watch_session(session.clone()) => {}
                        // New bitrate / normalisation: rebuild Player + Spirc with
                        // the same session, so playback continues at the new quality.
                        result = quality_rx.changed() => {
                            if result.is_err() {
                                return;
                            }
                        }
                    }

                    drop(spirc);
                }
                Err(error) => {
                    let message = format!("Spotify nie przyjął urządzenia: {error}");
                    if message != last_error {
                        net.send(Event::LocalDevice(Err(message.clone())));
                        last_error = message;
                    }
                    tokio::time::sleep(Duration::from_secs(15)).await;
                }
            }

            // Give the network a moment before re-registering the device.
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    fn player_config(quality: Quality) -> PlayerConfig {
        let mut config = PlayerConfig::default();
        config.bitrate = match quality.bitrate {
            96 => Bitrate::Bitrate96,
            320 => Bitrate::Bitrate320,
            _ => Bitrate::Bitrate160,
        };
        config.normalisation = quality.normalise;
        config.gapless = quality.gapless;
        config
    }

    /// Finish when the session becomes invalid (token expired after ~1 hour).
    async fn watch_session(session: Session) {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            if session.is_invalid() {
                return;
            }
        }
    }
}

#[cfg(feature = "local-playback")]
pub use imp::spawn;

/// Build without `local-playback`: the UI still works as a remote control.
#[cfg(not(feature = "local-playback"))]
pub fn spawn(_spotify: Arc<Spotify>, net: Net, _quality: Quality) -> Handle {
    net.send(Event::LocalDevice(Err(
        "Ta kompilacja nie ma lokalnego odtwarzania (--no-default-features).".to_string(),
    )));
    Handle::default()
}

/// Spotify derives the Connect device id from the device name; a stable hash of
/// the name keeps the same entry in the device list across restarts.
pub fn device_id(name: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(name.as_bytes());
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    hex[..40].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_id_is_stable_and_hex() {
        let first = device_id(DEVICE_NAME);
        let second = device_id(DEVICE_NAME);
        assert_eq!(first, second);
        assert_eq!(first.len(), 40);
        assert!(first.chars().all(|character| character.is_ascii_hexdigit()));
        assert_ne!(first, device_id("Something else"));
    }
}
