use laravel::container::Inject;
use laravel::http::{Method, Next, Request, Response, StatusCode, header, middleware};
use subtle::ConstantTimeEq;

use crate::{app::Settings, http::handlers::error};

#[middleware]
pub async fn desktop_session(settings: Inject<Settings>, request: Request, next: Next) -> Response {
    if request.path() == "/mcp" {
        return next
            .run(request)
            .await
            .with_header("cache-control", "no-store");
    }
    let api = request.path() == "/api" || request.path().starts_with("/api/");
    let headers = request.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(|host| host.split(':').next().unwrap_or_default());
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let origin_allowed = origins.next().is_none_or(|value| {
        value.to_str().is_ok_and(|origin| {
            origin.is_empty() || settings.origins.iter().any(|allowed| allowed == origin)
        })
    }) && origins.next().is_none();
    let token_allowed = matches_desktop_token(&request, &settings)
        || crate::http::web_auth::session_valid(&settings, &request, api);
    let csrf_allowed = matches_secret(&request, "x-csrf-token", &settings.csrf);
    let is_logo = matches!(*request.method(), Method::GET | Method::HEAD)
        && request.path().starts_with("/api/logo/");
    let response = if !host.is_some_and(|host| settings.host_allowed(host)) {
        error(
            StatusCode::FORBIDDEN,
            "This app only accepts local requests.",
        )
    } else if !origin_allowed {
        error(StatusCode::FORBIDDEN, "Origin not allowed.")
    } else if !api {
        next.run(request).await
    } else if !token_allowed
        && !(request.method() == Method::GET
            && matches!(
                request.path(),
                "/api/oauth/google"
                    | "/api/oauth/google/callback"
                    | "/api/oauth/microsoft"
                    | "/api/oauth/microsoft/callback"
            ))
    {
        error(StatusCode::FORBIDDEN, "Open this inbox in Emc².")
    } else if !matches!(*request.method(), Method::GET | Method::HEAD) && !csrf_allowed {
        error(StatusCode::FORBIDDEN, "Reload the app and try again.")
    } else {
        next.run(request).await
    };
    let response = json_error_response(response, api);
    if is_logo && response.headers().contains_key("cache-control") {
        response
    } else {
        response.with_header("cache-control", "no-store")
    }
}

/// Framework-generated error pages (404/405/503…) are HTML; the browser
/// client parses every `/api` response as JSON, so rewrite those to the
/// JSON error shape instead of leaking a DOCTYPE page to the UI.
fn json_error_response(response: Response, api: bool) -> Response {
    if !api {
        return response;
    }
    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }
    let html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("text/html"));
    if !html {
        return response;
    }
    error(status, error_message(status))
}

fn error_message(status: StatusCode) -> &'static str {
    match status {
        StatusCode::BAD_REQUEST => "Invalid request.",
        StatusCode::FORBIDDEN => "This app only accepts local requests.",
        StatusCode::NOT_FOUND => "Not found.",
        StatusCode::METHOD_NOT_ALLOWED => "Method not allowed.",
        StatusCode::SERVICE_UNAVAILABLE => "Mail is syncing. Try again in a moment.",
        _ => "Request failed. Try again.",
    }
}

fn matches_desktop_token(request: &Request, settings: &Settings) -> bool {
    let mut values = request.headers().get_all("x-desktop-token").iter();
    let Some(value) = values.next() else {
        return false;
    };
    values.next().is_none() && settings.matches_desktop_token(value.as_bytes())
}

fn matches_secret(request: &Request, name: &'static str, secret: &str) -> bool {
    let mut values = request.headers().get_all(name).iter();
    let Some(value) = values.next() else {
        return false;
    };
    values.next().is_none() && bool::from(value.as_bytes().ct_eq(secret.as_bytes()))
}
