use std::{
    collections::HashMap,
    sync::{Mutex, RwLock},
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};
use laravel::{
    container::Inject,
    http::{IntoResponse, Request, Response, StatusCode, header},
    routing::Router,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{
    app::Settings,
    http::handlers::json_body,
};

pub const COOKIE_NAME: &str = "emc2_web_session";
const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(8 * 60 * 60);
const MAX_SESSIONS: usize = 16;
const LOGIN_WINDOW: Duration = Duration::from_secs(60);
const MAX_FAILURES: u32 = 5;

struct Session {
    origin: String,
    created: Instant,
    touched: Instant,
}

struct Attempts {
    window_start: Instant,
    failures: u32,
}

/// Browser sessions for the optional web host (fork pilot, `feat/web-browser-target`).
///
/// Desktop clients keep using the per-launch `MAIL_DESKTOP_TOKEN`; a browser
/// instead logs in with `EMC2_WEB_PASSWORD` and receives an HttpOnly cookie.
/// Only the SHA-256 hash of the cookie token is kept server-side. When the
/// password env var is unset, browser login is disabled and behaviour is
/// identical to upstream.
pub struct WebSessions {
    password_key: Option<Vec<u8>>,
    salt: [u8; 16],
    sessions: RwLock<HashMap<String, Session>>,
    attempts: Mutex<Attempts>,
}

impl WebSessions {
    pub fn from_env_password() -> Result<Self> {
        let mut salt = [0; 16];
        getrandom::fill(&mut salt)
            .map_err(|_| anyhow::anyhow!("Cannot generate a login salt"))?;
        let password_key = match std::env::var("EMC2_WEB_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty())
        {
            None => None,
            Some(password) => {
                ensure!(
                    (16..=256).contains(&password.chars().count()),
                    "EMC2_WEB_PASSWORD must be 16..=256 characters"
                );
                Some(derive_key(&password, &salt))
            }
        };
        Ok(Self {
            password_key,
            salt,
            sessions: RwLock::new(HashMap::new()),
            attempts: Mutex::new(Attempts {
                window_start: Instant::now(),
                failures: 0,
            }),
        })
    }

    pub fn enabled(&self) -> bool {
        self.password_key.is_some()
    }

    fn verify(&self, password: &str) -> bool {
        let Some(expected) = &self.password_key else {
            return false;
        };
        let candidate = derive_key(password, &self.salt);
        bool::from(candidate.ct_eq(expected.as_slice()))
    }

    fn login_allowed(&self) -> bool {
        let mut attempts = self.attempts.lock().unwrap_or_else(|p| p.into_inner());
        if attempts.window_start.elapsed() >= LOGIN_WINDOW {
            attempts.window_start = Instant::now();
            attempts.failures = 0;
        }
        attempts.failures < MAX_FAILURES
    }

    fn record_failure(&self) {
        let mut attempts = self.attempts.lock().unwrap_or_else(|p| p.into_inner());
        if attempts.window_start.elapsed() >= LOGIN_WINDOW {
            attempts.window_start = Instant::now();
            attempts.failures = 0;
        }
        attempts.failures += 1;
    }

    fn record_success(&self) {
        let mut attempts = self.attempts.lock().unwrap_or_else(|p| p.into_inner());
        attempts.window_start = Instant::now();
        attempts.failures = 0;
    }

    fn create(&self, origin: String) -> String {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).expect("random session token");
        let token = hex::encode(bytes);
        let now = Instant::now();
        let mut sessions = self.sessions.write().unwrap_or_else(|p| p.into_inner());
        sessions.retain(|_, s| !expired(s, now));
        if sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = sessions
                .iter()
                .min_by_key(|(_, s)| s.created)
                .map(|(key, _)| key.clone())
        {
            sessions.remove(&oldest);
        }
        sessions.insert(
            hash_token(&token),
            Session {
                origin,
                created: now,
                touched: now,
            },
        );
        token
    }

    fn validate(&self, token: &str, origin: Option<&str>, touch: bool) -> bool {
        let key = hash_token(token);
        let mut sessions = self.sessions.write().unwrap_or_else(|p| p.into_inner());
        let now = Instant::now();
        let Some(session) = sessions.get_mut(&key) else {
            return false;
        };
        if expired(session, now) {
            sessions.remove(&key);
            return false;
        }
        if let Some(origin) = origin
            && origin != session.origin
        {
            return false;
        }
        if touch {
            session.touched = now;
        }
        true
    }

    fn destroy(&self, token: &str) {
        self.sessions
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&hash_token(token));
    }
}

fn derive_key(password: &str, salt: &[u8; 16]) -> Vec<u8> {
    let params = scrypt::Params::new(15, 8, 1).expect("valid scrypt params");
    let mut key = vec![0; 32];
    scrypt::scrypt(password.as_bytes(), salt, &params, &mut key)
        .expect("scrypt key derivation");
    key
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn expired(session: &Session, now: Instant) -> bool {
    now.duration_since(session.touched) >= IDLE_TIMEOUT
        || now.duration_since(session.created) >= TOTAL_TIMEOUT
}

/// Extract the single session cookie; duplicates are rejected like legacy.
pub fn session_token(request: &Request) -> Option<String> {
    let prefix = format!("{COOKIE_NAME}=");
    let mut found: Option<String> = None;
    for header_value in request.headers().get_all("cookie").iter() {
        let Ok(value) = header_value.to_str() else {
            continue;
        };
        for part in value.split(';') {
            let part = part.trim();
            if let Some(token) = part.strip_prefix(&prefix) {
                if found.is_some() {
                    return None;
                }
                found = Some(token.to_owned());
            }
        }
    }
    found.filter(|token| !token.is_empty())
}

fn origin_header(request: &Request) -> Option<&str> {
    request
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
}

pub fn session_valid(settings: &Settings, request: &Request, touch: bool) -> bool {
    let Some(token) = session_token(request) else {
        return false;
    };
    settings
        .web_sessions
        .validate(&token, origin_header(request), touch)
}

pub fn routes(router: &mut Router) {
    router.get("/auth", login_page);
    router.post("/auth/login", login_submit);
    router.get("/auth/session", session_status);
    router.post("/auth/lock", lock);
}

fn text(status: StatusCode, message: &str) -> Response {
    (status, message.to_owned())
        .into_response()
        .with_header("content-type", "text/plain; charset=utf-8")
}

fn page(unlocked: bool, error: &str) -> Response {
    page_with_status(unlocked, error, StatusCode::OK)
}

fn page_with_status(unlocked: bool, error: &str, status: StatusCode) -> Response {
    let error_html = if error.is_empty() {
        String::new()
    } else {
        format!("<p role=\"alert\">{error}</p>")
    };
    let body = if unlocked {
        format!(
            "<main><h1>Emc² is unlocked</h1>{error_html}<p>Your inbox is ready on this browser.</p>\
             <form method=\"post\" action=\"/auth/lock\"><button type=\"submit\">Lock inbox</button></form>\
             <p><a href=\"/\">Open inbox</a></p></main>"
        )
    } else {
        format!(
            "<main><h1>Unlock Emc²</h1>{error_html}<p>Enter the host recovery passphrase to open your inbox.</p>\
             <form method=\"post\" action=\"/auth/login\">\
             <label for=\"password\">Recovery passphrase</label>\
             <input id=\"password\" name=\"password\" type=\"password\" minlength=\"16\" maxlength=\"256\" autocomplete=\"current-password\" required autofocus>\
             <button type=\"submit\">Unlock inbox</button></form>\
             <p>Recovery sessions lock after 30 minutes without activity or eight hours total.</p></main>"
        )
    };
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><style>body{{font-family:system-ui,sans-serif;background:#0c0c0e;color:#f5f5f4;display:grid;place-items:center;min-height:100vh;margin:0}}main{{max-width:24rem;padding:1rem}}input,button{{display:block;margin:.5rem 0;padding:.5rem;width:100%}}a{{color:#93c5fd}}</style></head><body>{body}</body></html>",
        if unlocked {
            "Emc² is unlocked"
        } else {
            "Unlock Emc²"
        }
    );
    (status, html)
        .into_response()
        .with_header("content-type", "text/html; charset=utf-8")
}

async fn login_page(settings: Inject<Settings>, request: Request) -> Response {
    if !settings.web_sessions.enabled() {
        return text(
            StatusCode::NOT_FOUND,
            "Browser login is not configured on this host.",
        );
    }
    let unlocked = session_valid(&settings, &request, false);
    page(unlocked, "")
}

async fn login_submit(settings: Inject<Settings>, request: Request) -> Response {
    if !settings.web_sessions.enabled() {
        return text(StatusCode::FORBIDDEN, "Browser login is disabled.");
    }
    let Some(origin) = origin_header(&request).map(str::to_owned) else {
        return text(StatusCode::FORBIDDEN, "Local origin required.");
    };
    if !settings.web_sessions.login_allowed() {
        return page_with_status(
            false,
            "Too many attempts. Wait a minute and try again.",
            StatusCode::TOO_MANY_REQUESTS,
        );
    }
    let content_type = request.header("content-type").unwrap_or_default();
    let mime = content_type.split(';').next().unwrap_or_default().trim();
    if !mime.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
        return text(StatusCode::BAD_REQUEST, "Unable to process browser access request.");
    }
    let Some(bytes) = request.content().filter(|bytes| bytes.len() <= 2048) else {
        return text(StatusCode::BAD_REQUEST, "Unable to process browser access request.");
    };
    let fields: Vec<(String, String)> =
        url::form_urlencoded::parse(bytes).map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    let passwords: Vec<&str> = fields
        .iter()
        .filter(|(name, _)| name == "password")
        .map(|(_, value)| value.as_str())
        .collect();
    let password_ok = match passwords.as_slice() {
        [only] => {
            !only.is_empty()
                && only.chars().count() <= 256
                && settings.web_sessions.verify(only)
        }
        _ => false,
    };
    if !password_ok {
        settings.web_sessions.record_failure();
        return page_with_status(false, "Unable to unlock. Check your password.", StatusCode::UNAUTHORIZED);
    }
    settings.web_sessions.record_success();
    let token = settings.web_sessions.create(origin.clone());
    let mut cookie = format!(
        "{COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        TOTAL_TIMEOUT.as_secs()
    );
    if origin.starts_with("https://") {
        cookie.push_str("; Secure");
    }
    (StatusCode::SEE_OTHER, String::new())
        .into_response()
        .with_header("location", "/")
        .with_header("set-cookie", cookie)
}

fn build_id() -> Option<String> {
    let directory = std::env::var("MAIL_STATIC_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "dist".into());
    let html = std::fs::read_to_string(std::path::Path::new(&directory).join("index.html")).ok()?;
    let marker = "emc2-build\" content=\"";
    let start = html.find(marker)? + marker.len();
    let id = html.get(start..start + 64)?;
    if id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && html[start + 64..].starts_with('"')
    {
        Some(id.to_owned())
    } else {
        None
    }
}

async fn session_status(settings: Inject<Settings>, request: Request) -> Response {
    let admitted = settings.web_sessions.enabled() && session_valid(&settings, &request, false);
    let mut response = json_body(json!({ "authenticated": admitted }).to_string());
    if admitted && let Some(id) = build_id() {
        response = response.with_header("x-emc2-build", id);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sessions_with_password(password: &str) -> WebSessions {
        let salt = [7; 16];
        WebSessions {
            password_key: Some(derive_key(password, &salt)),
            salt,
            sessions: RwLock::new(HashMap::new()),
            attempts: Mutex::new(Attempts {
                window_start: Instant::now(),
                failures: 0,
            }),
        }
    }

    #[test]
    fn verify_accepts_only_the_configured_password() {
        let sessions = sessions_with_password("correct horse battery staple");
        assert!(sessions.verify("correct horse battery staple"));
        assert!(!sessions.verify("correct horse battery"));
        assert!(!sessions.verify(""));
    }

    #[test]
    fn created_session_validates_for_its_origin_only() {
        let sessions = sessions_with_password("correct horse battery staple");
        let token = sessions.create("http://127.0.0.1:13245".into());
        assert!(sessions.validate(&token, Some("http://127.0.0.1:13245"), false));
        assert!(!sessions.validate(&token, Some("http://127.0.0.1:9999"), false));
        assert!(sessions.validate(&token, None, false));
        sessions.destroy(&token);
        assert!(!sessions.validate(&token, None, false));
    }

    #[test]
    fn idle_expired_session_is_rejected_and_removed() {
        let sessions = sessions_with_password("correct horse battery staple");
        let token = sessions.create("http://127.0.0.1:13245".into());
        {
            let mut map = sessions.sessions.write().unwrap();
            for session in map.values_mut() {
                session.touched = Instant::now() - IDLE_TIMEOUT - Duration::from_secs(1);
            }
        }
        assert!(!sessions.validate(&token, None, true));
        assert!(sessions
            .sessions
            .read()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn login_rate_limit_blocks_after_five_failures() {
        let sessions = sessions_with_password("correct horse battery staple");
        for _ in 0..MAX_FAILURES {
            assert!(sessions.login_allowed());
            sessions.record_failure();
        }
        assert!(!sessions.login_allowed());
        sessions.record_success();
        assert!(sessions.login_allowed());
    }
}

async fn lock(settings: Inject<Settings>, request: Request) -> Response {
    let Some(token) = session_token(&request) else {
        return text(StatusCode::UNAUTHORIZED, "Unlock the inbox first.");
    };
    if !settings
        .web_sessions
        .validate(&token, origin_header(&request), false)
    {
        return text(StatusCode::UNAUTHORIZED, "Unlock the inbox first.");
    }
    settings.web_sessions.destroy(&token);
    let clear = format!(
        "{COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Strict; Expires=Thu, 01 Jan 1970 00:00:00 GMT"
    );
    (StatusCode::SEE_OTHER, String::new())
        .into_response()
        .with_header("location", "/auth")
        .with_header("set-cookie", clear)
}
