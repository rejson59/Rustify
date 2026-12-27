//! The user's profile page — what Spotify shows when you click your avatar.

use eframe::egui::{self, RichText};

use crate::spotify::models::{Playlist, UserProfile};
use crate::ui::theme;
use crate::ui::widgets::{self, Hero};

pub struct ProfileData<'a> {
    pub profile: &'a UserProfile,
    /// Playlists shown on the page (ours, newest first).
    pub playlists: &'a [Playlist],
    pub demo: bool,
}

pub enum ProfileAction {
    OpenPlaylist(String),
    PlayPlaylist(String),
    OpenLiked,
}

pub fn show(ui: &mut egui::Ui, data: ProfileData<'_>) -> Option<ProfileAction> {
    let mut action = None;
    let name = data.profile.name();
    let plan = match data.profile.product.as_deref() {
        Some("premium") => "Premium",
        Some("free") => "Free",
        Some("open") => "Open",
        _ => "Spotify",
    };
    let followers = format!(
        "{} obserwujących",
        format_count(data.profile.followers.total)
    );
    let public = data.playlists.len();

    widgets::hero(
        ui,
        &Hero {
            kind: "Profil",
            title: &name,
            description: None,
            meta: format!("{followers}  •  {public} playlist publicznych  •  {plan}"),
            art: data.profile.art().as_deref(),
            seed: &name,
            circular: true,
        },
    );

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(if data.demo {
                "Tryb demo — to nie jest Twoje prawdziwe konto."
            } else {
                "Publiczne playlisty Twojego konta."
            })
            .size(11.5)
            .color(theme::TEXT_FAINT),
        );
    });

    ui.add_space(16.0);
    let public_label = public.to_string();
    widgets::section_header(ui, "Playlisty publiczne", Some(public_label.as_str()));
    ui.add_space(8.0);

    if data.playlists.is_empty() {
        widgets::empty_state(
            ui,
            widgets::Icon::Music,
            "Brak publicznych playlist",
            "Utwórz playlistę w bibliotece („＋”), a pojawi się tutaj.",
        );
        return action;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
        for playlist in data.playlists.iter().take(12) {
            let card = widgets::card(
                ui,
                &playlist.name,
                &format!("Playlista • {} utworów", playlist.track_count()),
                playlist.art().as_deref(),
                &playlist.name,
                156.0,
            );
            if card.play {
                action = Some(ProfileAction::PlayPlaylist(playlist.id.clone()));
            } else if card.clicked {
                action = Some(ProfileAction::OpenPlaylist(playlist.id.clone()));
            }
        }
    });

    ui.add_space(20.0);
    if widgets::ghost_button(ui, "Polubione utwory").clicked() {
        action = Some(ProfileAction::OpenLiked);
    }

    ui.add_space(24.0);
    ui.label(
        RichText::new(format!(
            "Kraj: {}",
            data.profile.country.clone().unwrap_or_else(|| "—".into())
        ))
        .size(11.0)
        .color(theme::TEXT_FAINT),
    );

    action
}

fn format_count(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1} mln", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1} tys.", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}
