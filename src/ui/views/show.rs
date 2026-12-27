//! A podcast page: hero, "play latest" and the episode list.

use eframe::egui::{self, RichText};

use crate::spotify::models::Show;
use crate::ui::theme;
use crate::ui::widgets::{self, Hero, Icon};

pub struct ShowData<'a> {
    pub show: &'a Show,
    pub current: Option<&'a str>,
    pub playing: bool,
    pub followed: bool,
    pub saved_episodes: &'a std::collections::HashSet<String>,
}

pub enum ShowAction {
    PlayLatest,
    PlayAt(usize),
    /// Start an episode from the beginning (ignoring the resume point).
    Restart(usize),
    ToggleFollow,
    /// Save / remove one episode (`PUT`/`DELETE /me/episodes`).
    ToggleSaveEpisode(usize),
}

pub fn show(ui: &mut egui::Ui, data: ShowData<'_>) -> Option<ShowAction> {
    let mut action = None;
    let episodes = data.show.episodes_list();

    let publisher = data
        .show
        .publisher
        .clone()
        .unwrap_or_else(|| "Podcast".to_string());
    let meta = format!(
        "{publisher}  •  {} odcinków",
        data.show.total_episodes.unwrap_or(episodes.len() as u32)
    );

    widgets::hero(
        ui,
        &Hero {
            kind: data.show.kind_label(),
            title: &data.show.name,
            description: data.show.description.as_deref(),
            meta,
            art: data.show.art().as_deref(),
            seed: &data.show.name,
            circular: false,
        },
    );

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        if widgets::play_fab(ui, data.playing && data.current.is_some(), 56.0).clicked() {
            action = Some(ShowAction::PlayLatest);
        }
        ui.add_space(6.0);

        let follow = widgets::ghost_button(
            ui,
            if data.followed {
                "✓ Obserwujesz"
            } else {
                "Obserwuj"
            },
        );
        if follow.clicked() {
            action = Some(ShowAction::ToggleFollow);
        }
        let more = widgets::icon_button(ui, Icon::More, 34.0, theme::TEXT_MUTED, "Więcej");

        let uri = data.show.play_uri();

        let _ = egui::Popup::menu(&more).show(|ui| {
            if ui
                .button(if data.followed {
                    "Przestań obserwować"
                } else {
                    "Obserwuj podcast"
                })
                .clicked()
            {
                action = Some(ShowAction::ToggleFollow);
                ui.close();
            }
            ui.separator();
            if ui.button("Odtwarzaj najnowszy odcinek").clicked() {
                action = Some(ShowAction::PlayLatest);
                ui.close();
            }
            ui.separator();
            if ui.button("Kopiuj link do podcastu").clicked() {
                ui.ctx().copy_text(uri);
                ui.close();
            }
        });
    });

    ui.add_space(12.0);

    if episodes.is_empty() {
        widgets::empty_state(
            ui,
            Icon::Music,
            "Brak odcinków",
            "Ten podcast nie ma jeszcze opublikowanych odcinków.",
        );
        return action;
    }

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Odcinki")
                .size(17.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{}", episodes.len()))
                    .size(11.0)
                    .color(theme::TEXT_FAINT),
            );
        });
    });
    ui.add_space(4.0);

    for (index, episode) in episodes.iter().enumerate() {
        let response = widgets::episode_row(ui, episode, data.current, data.playing);
        if response.clicked() {
            action = Some(ShowAction::PlayAt(index));
        }
        let _ = response.context_menu(|ui| {
            if ui
                .button(if episode.is_partially_played() {
                    "Wznów od miejsca, w którym skończyłeś"
                } else {
                    "Odtwarzaj"
                })
                .clicked()
            {
                action = Some(ShowAction::PlayAt(index));
                ui.close();
            }
            if episode.progress().unwrap_or(0.0) > 0.0 && ui.button("Odtwórz od początku").clicked()
            {
                action = Some(ShowAction::Restart(index));
                ui.close();
            }
            let saved = episode
                .id
                .as_ref()
                .map(|id| data.saved_episodes.contains(id))
                .unwrap_or(false);
            if ui
                .button(if saved {
                    "Usuń odcinek z biblioteki"
                } else {
                    "Zapisz odcinek w bibliotece"
                })
                .clicked()
            {
                action = Some(ShowAction::ToggleSaveEpisode(index));
                ui.close();
            }
            if episode.is_finished() {
                ui.label(
                    RichText::new("Odsłuchane")
                        .size(11.0)
                        .color(theme::TEXT_FAINT),
                );
            }
        });
    }

    ui.add_space(24.0);
    action
}
