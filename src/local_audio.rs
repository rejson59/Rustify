//! Audio output for local files (`Utwory lokalne`).
//!
//! librespot owns the speakers for Spotify playback, so local files get their
//! own tiny engine: one thread owns the rodio `OutputStream` (cpal streams are
//! not `Send` on every platform) and the UI talks to it through a channel. The
//! thread also publishes the playhead so the seek bar can follow along.

use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};

enum Command {
    Load { path: PathBuf, position: f64 },
    Play,
    Pause,
    Seek(f64),
    Stop,
    Volume(f32),
}

/// What the audio thread is doing right now.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub loaded: Option<String>,
    pub error: Option<String>,
}

pub struct LocalAudio {
    tx: Sender<Command>,
    status: Arc<Mutex<Status>>,
}

impl LocalAudio {
    /// Start the audio thread. `None` when the OS has no usable output device.
    pub fn start() -> Option<Self> {
        let (tx, rx) = channel();
        let status = Arc::new(Mutex::new(Status::default()));
        let thread_status = Arc::clone(&status);

        std::thread::Builder::new()
            .name("rustify-local-audio".to_string())
            .spawn(move || run(rx, thread_status))
            .ok()?;

        Some(Self { tx, status })
    }

    pub fn load(&self, path: PathBuf, position: f64) {
        let _ = self.tx.send(Command::Load { path, position });
    }

    pub fn play(&self) {
        let _ = self.tx.send(Command::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }

    pub fn seek(&self, seconds: f64) {
        let _ = self.tx.send(Command::Seek(seconds));
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Command::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(Command::Volume(volume.clamp(0.0, 1.0)));
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }
}

fn run(rx: Receiver<Command>, status: Arc<Mutex<Status>>) {
    let stream = match OutputStreamBuilder::open_default_stream() {
        Ok(stream) => stream,
        Err(error) => {
            set_error(&status, format!("Brak urządzenia audio: {error}"));
            return;
        }
    };

    let mut sink: Option<Sink> = None;
    let mut volume = 1.0_f32;

    loop {
        match rx.recv_timeout(Duration::from_millis(120)) {
            Ok(Command::Load { path, position }) => {
                drop_sink(&mut sink);
                match open_sink(&stream, &path, volume) {
                    Ok((new_sink, duration)) => {
                        if position > 0.0 {
                            let _ = new_sink.try_seek(Duration::from_secs_f64(position));
                        }
                        if let Ok(mut status) = status.lock() {
                            status.playing = true;
                            status.position = position;
                            status.duration = duration;
                            status.loaded = Some(path.to_string_lossy().into_owned());
                            status.error = None;
                        }
                        sink = Some(new_sink);
                    }
                    Err(error) => {
                        drop_sink(&mut sink);
                        set_error(&status, error);
                    }
                }
            }
            Ok(Command::Play) => {
                if let Some(sink) = &sink {
                    sink.play();
                }
            }
            Ok(Command::Pause) => {
                if let Some(sink) = &sink {
                    sink.pause();
                }
            }
            Ok(Command::Seek(seconds)) => {
                if let Some(sink) = &sink {
                    let _ = sink.try_seek(Duration::from_secs_f64(seconds.max(0.0)));
                }
            }
            Ok(Command::Stop) => {
                drop_sink(&mut sink);
                if let Ok(mut status) = status.lock() {
                    status.playing = false;
                    status.position = 0.0;
                    status.duration = 0.0;
                    status.loaded = None;
                }
            }
            Ok(Command::Volume(value)) => {
                volume = value;
                if let Some(sink) = &sink {
                    sink.set_volume(volume);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if let Some(sink) = &sink {
            if let Ok(mut status) = status.lock() {
                status.position = sink.get_pos().as_secs_f64();
                status.playing = !sink.is_paused() && !sink.empty();
            }
        }
    }

    drop_sink(&mut sink);
}

fn open_sink(stream: &OutputStream, path: &PathBuf, volume: f32) -> Result<(Sink, f64), String> {
    let file =
        std::fs::File::open(path).map_err(|error| format!("Nie mogę otworzyć pliku: {error}"))?;
    let decoder = Decoder::new(BufReader::new(file))
        .map_err(|error| format!("Nieobsługiwany format: {error}"))?;
    let duration = decoder
        .total_duration()
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0);

    let sink = Sink::connect_new(stream.mixer());
    sink.set_volume(volume);
    sink.append(decoder);
    Ok((sink, duration))
}

fn drop_sink(sink: &mut Option<Sink>) {
    if let Some(sink) = sink.take() {
        sink.stop();
    }
}

fn set_error(status: &Arc<Mutex<Status>>, error: String) {
    if let Ok(mut status) = status.lock() {
        status.playing = false;
        status.error = Some(error);
    }
}
