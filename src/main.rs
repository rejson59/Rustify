//! Rustify — a native Spotify client written in Rust.
//!
//! `cargo run`            → normal start (remembers your login)
//! `cargo run -- --demo`  → offline demo with made-up data

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod cache;
mod config;
mod demo;
mod local;
#[cfg(feature = "local-playback")]
mod local_audio;
mod lyrics;
mod net;
mod palette;
mod spotify;
mod state;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let demo = args
        .iter()
        .any(|argument| argument == "--demo" || argument == "-d");

    // Remember the window size between runs (defaults on first start).
    let saved = config::Config::load().window.unwrap_or([1280.0, 820.0]);
    let size = [saved[0].max(980.0), saved[1].max(620.0)];

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([980.0, 620.0])
            .with_title("Rustify")
            .with_app_id("rustify"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Rustify",
        options,
        Box::new(move |cc| Ok(Box::new(app::Rustify::new(cc, demo)))),
    )
}
