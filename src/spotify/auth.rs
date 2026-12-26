//! OAuth2 "Authorization Code with PKCE" for Spotify.
//!
//! Rustify is a *public* client: no client secret is involved. The user creates
//! their own app in the Spotify developer dashboard, pastes the Client ID into
//! Rustify, and logs in through the browser. Spotify then redirects to a tiny
//! loopback HTTP server that lives inside Rustify, which is where we grab the
//! authorization code.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::distributions::Alphanumeric;
use rand::Rng as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{ApiError, ApiResult};

/// The permissions Rustify asks for.
pub const SCOPES: &str = "user-read-private user-read-email user-read-playback-state \
user-modify-playback-state user-read-currently-playing user-read-recently-played \
user-library-read user-library-modify user-follow-read user-follow-modify user-top-read \
streaming app-remote-control user-read-playback-position \
playlist-read-private playlist-read-collaborative playlist-modify-private playlist-modify-public";

const AUTHORIZE_ENDPOINT: &str = "https://accounts.spotify.com/authorize";
const TOKEN_ENDPOINT: &str = "https://accounts.spotify.com/api/token";

/// A token as we store it on disk (and keep in memory).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoredToken {
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Unix timestamp (seconds) at which `access_token` stops working.
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub scope: Option<String>,
}

impl StoredToken {
    pub fn is_empty(&self) -> bool {
        self.access_token.is_empty()
    }

    /// Still good for at least another minute?
    pub fn is_fresh(&self, now: u64) -> bool {
        !self.is_empty() && self.expires_at > now.saturating_add(60)
    }
}

#[derive(Debug, Clone, Deserialize)]
struct TokenResponse {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    expires_in: u64,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

impl TokenResponse {
    fn into_stored(self, previous_refresh: Option<String>) -> StoredToken {
        StoredToken {
            access_token: self.access_token,
            refresh_token: self.refresh_token.or(previous_refresh),
            expires_at: now_unix().saturating_add(self.expires_in),
            scope: self.scope,
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// The redirect URI must be registered in the Spotify dashboard, exactly.
pub fn redirect_uri(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

pub fn new_pkce() -> Pkce {
    let verifier: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(96)
        .map(char::from)
        .collect();

    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);

    Pkce {
        verifier,
        challenge,
    }
}

/// Percent-encode a value for use in a query string.
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn authorize_url(client_id: &str, port: u16, challenge: &str) -> String {
    format!(
        "{AUTHORIZE_ENDPOINT}?client_id={}&response_type=code&redirect_uri={}\
&scope={}&code_challenge_method=S256&code_challenge={}&show_dialog=false",
        encode(client_id),
        encode(&redirect_uri(port)),
        encode(SCOPES),
        encode(challenge),
    )
}

/// Open the system browser. Returns an error if no opener could be started.
pub fn open_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };

    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };

    command.spawn().map(|_| ())
}

/// Block until Spotify redirects the browser back to us, then return the code.
pub fn wait_for_code(port: u16, timeout: Duration) -> ApiResult<String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|error| {
        ApiError::new(format!(
            "Nie mogę nasłuchiwać na porcie {port} ({error}). Zmień port w ustawieniach."
        ))
    })?;
    let _ = listener.set_nonblocking(true);

    let deadline = Instant::now() + timeout;

    while Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(code) = handle_connection(stream) {
                    return Ok(code);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(60));
            }
            Err(error) => {
                return Err(ApiError::new(format!("Błąd serwera logowania: {error}")));
            }
        }
    }

    Err(ApiError::new(
        "Nie doczekałem się logowania (5 minut). Spróbuj ponownie.",
    ))
}

fn handle_connection(mut stream: TcpStream) -> Option<String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

    let mut buffer = [0_u8; 8192];
    let read = stream.read(&mut buffer).unwrap_or(0);
    if read == 0 {
        return None;
    }

    let request = String::from_utf8_lossy(&buffer[..read]);
    let first_line = request.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let _method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");

    if target.starts_with("/favicon") {
        let _ = respond(&mut stream, 404, "<html><body>404</body></html>");
        return None;
    }

    let query = target.split_once('?').map(|(_, query)| query).unwrap_or("");
    let mut code: Option<String> = None;
    let mut state_error: Option<String> = None;

    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        match key {
            "code" => code = Some(decode(value)),
            "error" => state_error = Some(decode(value)),
            _ => {}
        }
    }

    if let Some(error) = state_error {
        let body = page(
            "Logowanie anulowane",
            &format!(
                "Spotify zwróciło błąd: <code>{}</code>. Możesz wrócić do Rustify.",
                escape(&error)
            ),
            false,
        );
        let _ = respond(&mut stream, 200, &body);
        return None;
    }

    match code {
        Some(code) => {
            let body = page(
                "Gotowe!",
                "Rustify jest połączony ze Spotify. Możesz zamknąć tę kartę i wrócić do aplikacji.",
                true,
            );
            let _ = respond(&mut stream, 200, &body);
            Some(code)
        }
        None => {
            let body = page(
                "Rustify",
                "Tu nic nie ma. Wróć do aplikacji i kliknij „Zaloguj się przez Spotify”.",
                false,
            );
            let _ = respond(&mut stream, 200, &body);
            None
        }
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = if status == 200 { "OK" } else { "Not Found" };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\n\
Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The little page the browser shows after logging in.
fn page(title: &str, message: &str, success: bool) -> String {
    let accent = if success { "#1DB954" } else { "#8f8f8f" };
    format!(
        "<!doctype html><html lang=\"pl\"><head><meta charset=\"utf-8\">\
<title>Rustify — {title}</title><style>\
:root{{color-scheme:dark}}\
body{{margin:0;height:100vh;display:grid;place-items:center;background:#0a0a0a;\
font-family:system-ui,-apple-system,'Segoe UI',sans-serif;color:#fff}}\
.card{{max-width:34rem;padding:2.5rem;border-radius:1.25rem;background:#151515;\
border:1px solid #242424;text-align:center}}\
h1{{margin:0 0 .75rem;font-size:1.5rem}}\
p{{margin:0;color:#b3b3b3;line-height:1.6}}\
code{{color:#f0f0f0}}\
.dot{{width:.75rem;height:.75rem;border-radius:999px;background:{accent};\
display:inline-block;margin-right:.5rem}}\
</style></head><body><div class=\"card\">\
<h1><span class=\"dot\"></span>{title}</h1><p>{message}</p>\
</div></body></html>"
    )
}

/// Trade the authorization code for an access token.
pub fn exchange_code(
    http: &reqwest::blocking::Client,
    client_id: &str,
    port: u16,
    code: &str,
    verifier: &str,
) -> ApiResult<StoredToken> {
    let redirect = redirect_uri(port);
    let response = http
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect.as_str()),
            ("client_id", client_id),
            ("code_verifier", verifier),
        ])
        .send()?;

    parse_token_response(response, None)
}

/// Get a fresh access token using the stored refresh token.
pub fn refresh(
    http: &reqwest::blocking::Client,
    client_id: &str,
    refresh_token: &str,
) -> ApiResult<StoredToken> {
    let response = http
        .post(TOKEN_ENDPOINT)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", client_id),
        ])
        .send()?;

    parse_token_response(response, Some(refresh_token.to_string()))
}

fn parse_token_response(
    response: reqwest::blocking::Response,
    previous_refresh: Option<String>,
) -> ApiResult<StoredToken> {
    let status = response.status();
    let body = response.text().unwrap_or_default();

    if !status.is_success() {
        let hint = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|value| {
                value
                    .get("error_description")
                    .or_else(|| value.get("error"))
                    .and_then(|value| value.as_str().map(|text| text.to_string()))
            })
            .unwrap_or_else(|| body.clone());
        return Err(ApiError::status(
            status.as_u16(),
            format!("Spotify odrzucił logowanie: {hint}"),
        ));
    }

    let parsed: TokenResponse = serde_json::from_str(&body)?;
    if parsed.access_token.is_empty() {
        return Err(ApiError::new("Spotify nie zwrócił tokenu dostępu."));
    }
    Ok(parsed.into_stored(previous_refresh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_cover_every_write_the_client_makes() {
        // like / unlike tracks, "save album" style writes
        assert!(SCOPES.contains("user-library-modify"));
        assert!(SCOPES.contains("user-library-read"));
        // /me/following (the "Artyści" tab of the library)
        assert!(SCOPES.contains("user-follow-read"));
        // the whole player bar
        assert!(SCOPES.contains("user-modify-playback-state"));
        assert!(SCOPES.contains("user-read-playback-state"));
    }

    #[test]
    fn percent_encoding_round_trips() {
        let value = "http://127.0.0.1:8888/callback?x=zażółć gęślą jaźń";
        let encoded = encode(value);
        assert!(!encoded.contains(' '));
        assert!(encoded.contains("%3A%2F%2F"));
        assert_eq!(decode(&encoded), value);
    }

    #[test]
    fn pkce_challenge_is_base64url_sha256() {
        let pkce = new_pkce();
        assert_eq!(pkce.verifier.len(), 96);
        assert!(pkce
            .verifier
            .chars()
            .all(|character| character.is_ascii_alphanumeric()));
        assert_eq!(pkce.challenge.len(), 43);
        assert!(!pkce.challenge.contains('='));
        assert!(!pkce.challenge.contains('+'));
        assert!(!pkce.challenge.contains('/'));
    }

    #[test]
    fn authorize_url_has_everything_spotify_needs() {
        let pkce = new_pkce();
        let url = authorize_url("client id", 8888, &pkce.challenge);
        assert!(url.starts_with("https://accounts.spotify.com/authorize?"));
        assert!(url.contains("response_type=code"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8888%2Fcallback"));
        assert!(url.contains("client_id=client%20id"));
        assert!(url.contains(&pkce.challenge));
    }

    #[test]
    fn stale_tokens_are_not_considered_fresh() {
        let fresh = StoredToken {
            access_token: "a".into(),
            refresh_token: None,
            expires_at: 10_000,
            scope: None,
        };
        assert!(fresh.is_fresh(9_000));
        assert!(!fresh.is_fresh(9_950));
        assert!(!StoredToken::default().is_fresh(0));
    }
}
