//! The welcome / login screen.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::config;
use crate::spotify::auth;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon};

pub struct LoginState {
    pub client_id: String,
    pub port: String,
    pub waiting: bool,
    pub error: Option<String>,
    pub message: Option<String>,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            port: config::DEFAULT_PORT.to_string(),
            waiting: false,
            error: None,
            message: None,
        }
    }
}

pub enum LoginAction {
    None,
    StartLogin,
    Demo,
    Cancel,
    Copy(String),
    OpenUrl(String),
}

pub fn show(
    ui: &mut egui::Ui,
    state: &mut LoginState,
    auth_url: Option<&str>,
) -> LoginAction {
    let mut action = LoginAction::None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                // Wordmark -------------------------------------------------
                let (logo_rect, _) =
                    ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                widgets::paint_icon(
                    ui.painter(),
                    logo_rect.shrink(4.0),
                    Icon::Spotify,
                    theme::GREEN,
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Rustify")
                        .size(40.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Spotify, ale napisany w Rust — bez Electrona i bez przeglądarki.")
                        .size(14.0)
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(28.0);

                // Card -----------------------------------------------------
                let card = egui::Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(28, 24));

                card.show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.label(
                        RichText::new("Połącz z własnym kontem Spotify")
                            .size(17.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Rustify używa oficjalnego Web API Spotify i Twojego własnego Client ID. \
                             Token zostaje na Twoim dysku — nic nie idzie przez żaden serwer.",
                        )
                        .size(12.5)
                        .color(theme::TEXT_MUTED),
                    );

                    ui.add_space(16.0);
                    step(ui, 1, "Utwórz aplikację na developer.spotify.com/dashboard");
                    ui.add_space(6.0);
                    step(
                        ui,
                        2,
                        "W ustawieniach aplikacji dodaj Redirect URI dokładnie taki jak poniżej:",
                    );

                    ui.add_space(6.0);
                    let redirect = auth::redirect_uri(port_of(state));
                    ui.horizontal(|ui| {
                        egui::Frame::new()
                            .fill(theme::BG)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&redirect)
                                        .monospace()
                                        .size(12.5)
                                        .color(theme::GREEN),
                                );
                            });
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Kopiuj").size(12.0).color(theme::TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            action = LoginAction::Copy(redirect.clone());
                        }
                    });

                    ui.add_space(6.0);
                    step(ui, 3, "Wklej Client ID aplikacji poniżej:");

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        input(ui, &mut state.client_id, 360.0, "Client ID, np. 4f9c8a…");
                        ui.add_space(8.0);
                        ui.label(RichText::new("port").size(12.0).color(theme::TEXT_FAINT));
                        input(ui, &mut state.port, 70.0, "8888");
                    });

                    if let Some(error) = &state.error {
                        ui.add_space(10.0);
                        ui.label(RichText::new(error).size(12.0).color(theme::DANGER));
                    }
                    if let Some(message) = &state.message {
                        ui.add_space(10.0);
                        ui.label(RichText::new(message).size(12.0).color(theme::GREEN));
                    }

                    ui.add_space(16.0);

                    if state.waiting {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Czekam na logowanie w przeglądarce…")
                                    .size(13.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            if let Some(url) = auth_url {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Otwórz stronę logowania")
                                                .size(12.0)
                                                .color(theme::GREEN),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    action = LoginAction::OpenUrl(url.to_string());
                                }
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Anuluj").size(12.0).color(theme::TEXT_FAINT),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                action = LoginAction::Cancel;
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            if widgets::green_button(ui, "Zaloguj się przez Spotify", None).clicked()
                            {
                                action = LoginAction::StartLogin;
                            }
                            ui.add_space(6.0);
                            if widgets::ghost_button(ui, "Wypróbuj tryb demo").clicked() {
                                action = LoginAction::Demo;
                            }
                        });
                    }
                });

                ui.add_space(18.0);
                ui.label(
                    RichText::new(
                        "Rustify to projekt hobbystyczny — nie jest powiązany ze Spotify AB. \
                         Odtwarzanie wymaga konta Premium (sterowanie urządzeniami przez Web API).",
                    )
                    .size(11.0)
                    .color(theme::TEXT_FAINT),
                );
            });
        });

    action
}

fn port_of(state: &LoginState) -> u16 {
    state
        .port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 1024)
        .unwrap_or(config::DEFAULT_PORT)
}

fn step(ui: &mut egui::Ui, number: u8, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 9.0, theme::SURFACE_2);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            theme::font(11.0),
            theme::TEXT_MUTED,
        );
        ui.label(RichText::new(text).size(12.5).color(theme::TEXT));
    });
}

fn input(ui: &mut egui::Ui, value: &mut String, width: f32, hint: &str) {
    egui::Frame::new()
        .fill(theme::BG)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(value)
                    .frame(egui::Frame::NONE)
                    .hint_text(RichText::new(hint).size(12.5).color(Color32::from_gray(90)))
                    .desired_width(width),
            );
        });
}
