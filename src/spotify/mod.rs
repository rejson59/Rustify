//! Everything that talks to Spotify: OAuth2 (PKCE), the Web API client and the
//! JSON models returned by that API.

pub mod auth;
pub mod client;
pub mod models;

pub use client::Spotify;
pub use models::*;

/// A small, UI friendly error type.
#[derive(Debug, Clone)]
pub struct ApiError {
    pub message: String,
    pub status: Option<u16>,
}

impl ApiError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: None,
        }
    }

    pub fn status(code: u16, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: Some(code),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<reqwest::Error> for ApiError {
    fn from(value: reqwest::Error) -> Self {
        if value.is_timeout() {
            ApiError::new("Spotify nie odpowiada (timeout).")
        } else if value.is_connect() {
            ApiError::new("Brak połączenia z internetem.")
        } else {
            ApiError::new(format!("Błąd sieci: {value}"))
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(value: serde_json::Error) -> Self {
        ApiError::new(format!("Nieoczekiwana odpowiedź Spotify: {value}"))
    }
}

impl From<std::io::Error> for ApiError {
    fn from(value: std::io::Error) -> Self {
        ApiError::new(format!("Błąd wejścia/wyjścia: {value}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
