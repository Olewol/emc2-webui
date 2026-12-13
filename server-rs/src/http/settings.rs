use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use laravel::container::Inject;
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use regex::Regex;
use serde_json::{Value, json};

use crate::{
    app::Settings,
    drafts::json_input,
    http::handlers::{error, unreadable_store},
    outbox::{Dispatch, PAUSED},
    store::Store,
    wire_json,
};

pub fn empty_compose() -> Value {
    json!({"templates": [], "signatures": {}})
}

pub async fn get_compose(store: Inject<Store>) -> Response {
    match tokio::task::spawn_blocking(move || store.compose_preferences()).await {
        Ok(Ok(value)) => crate::http::handlers::json_body(wire_json::encode(&value)),
        _ => unreadable_store(),
    }
}

fn length(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&wire_json::units(value).take(max + 1).count())
}

fn compose(mut input: Value) -> Option<Value> {
    let fields = input.as_object_mut()?;
    if fields
        .keys()
        .any(|key| !matches!(key.as_str(), "templates" | "signatures" | "undoSendSeconds"))
        || fields
            .get("undoSendSeconds")
            .is_some_and(|v| !matches!(v.as_u64(), Some(0 | 5 | 10 | 30)))
    {
        return None;
    }
    let signatures = fields.get("signatures")?.as_object()?;
    if signatures.iter().any(|(id, value)| {
        !length(id, 1, 200) || !value.as_str().is_some_and(|s| length(s, 0, 10000))
    }) {
        return None;
    }
    let templates = fields.get_mut("templates")?.as_array_mut()?;
    if templates.len() > 50 {
        return None;
    }
    for item in templates {
        if item.as_object()?.len() != 4
            || !length(item["id"].as_str()?, 1, 80)
            || !length(item["subject"].as_str()?, 0, 998)
            || item["subject"].as_str()?.contains(['\r', '\n'])
            || !length(item["body"].as_str()?, 0, 50000)
        {
            return None;
        }
        let name = item["name"].as_str()?.trim();
        if !length(name, 1, 80) {
            return None;
        }
        item["name"] = name.into();
    }
    Some(input)
}

pub async fn put_compose(
    store: Inject<Store>,
    dispatch: Inject<Dispatch>,
    request: Request,
) -> Response {
    let Some(value) = json_input(&request).and_then(compose) else {
        return error(StatusCode::BAD_REQUEST, "Invalid compose preferences.");
    };
    let mut ids = HashSet::new();
    if value["templates"]
        .as_array()
        .unwrap()
        .iter()
        .any(|template| !ids.insert(template["id"].as_str().unwrap()))
    {
        return error(
            StatusCode::BAD_REQUEST,
            "Template identifiers must be unique.",
        );
    }
    match tokio::task::spawn_blocking(move || dispatch.while_running(|| store.save_compose(value)))
        .await
    {
        Ok(Some(Ok(Some(value)))) => crate::http::handlers::json_body(wire_json::encode(&value)),
        Ok(Some(Ok(None))) => error(
            StatusCode::BAD_REQUEST,
            "Choose a connected account for each signature.",
        ),
        Ok(None) => error(StatusCode::SERVICE_UNAVAILABLE, PAUSED),
        _ => unreadable_store(),
    }
}

fn privacy(value: &Value, max: usize) -> Option<(Vec<String>, HashMap<String, usize>)> {
    static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{L}").unwrap());
    let list = value.as_array()?;
    if list.len() > max {
        return None;
    }
    let mut words = Vec::new();
    let mut indices = HashMap::new();
    for word in list {
        let word = word
            .as_str()?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !length(&word, 1, 100)
            || !LETTER.is_match(&word)
            || word
                .split([' ', '+'])
                .filter(|part| !part.is_empty())
                .count()
                > 6
        {
            return None;
        }
        let index = *indices.entry(word.to_lowercase()).or_insert(words.len());
        if index == words.len() {
            words.push(word);
        } else {
            words[index] = word;
        }
    }
    Some((words, indices))
}

pub async fn put_privacy(
    store: Inject<Store>,
    dispatch: Inject<Dispatch>,
    request: Request,
) -> Response {
    let invalid = || error(StatusCode::BAD_REQUEST, "Invalid privacy words.");
    let Some(input) = json_input(&request)
        .filter(|value| value.as_object().is_some_and(|fields| fields.len() == 2))
    else {
        return invalid();
    };
    let (Some((hidden, hidden_indices)), Some((visible, visible_indices))) = (
        privacy(&input["hidden"], 12),
        privacy(&input["visible"], 64),
    ) else {
        return invalid();
    };
    if visible_indices
        .keys()
        .any(|key| hidden_indices.contains_key(key))
    {
        return error(
            StatusCode::BAD_REQUEST,
            "A name cannot be both hidden and visible.",
        );
    }
    let value = json!({"hidden":hidden,"visible":visible});
    match tokio::task::spawn_blocking(move || {
        dispatch.while_running(|| {
            store.save_privacy_words(&value)?;
            Ok::<_, anyhow::Error>(value)
        })
    })
    .await
    {
        Ok(Some(Ok(value))) => crate::http::handlers::json_body(wire_json::encode(&value)),
        Ok(None) => error(StatusCode::SERVICE_UNAVAILABLE, PAUSED),
        _ => unreadable_store(),
    }
}

fn parse_config_updates(input: &Value) -> Result<serde_json::Map<String, Value>, String> {
    if !input.is_object() {
        return Err("Invalid connection settings.".into());
    }
    let mut updates = serde_json::Map::new();
    for (key, field) in [
        ("googleClientId", "GOOGLE_CLIENT_ID"),
        ("googleClientSecret", "GOOGLE_CLIENT_SECRET"),
        ("microsoftClientId", "MICROSOFT_CLIENT_ID"),
        ("microsoftClientSecret", "MICROSOFT_CLIENT_SECRET"),
        ("microsoftTenantId", "MICROSOFT_TENANT_ID"),
        ("jevApiKey", "TYPESAFE_API_KEY"),
    ] {
        if let Some(value) = input.get(key) {
            let Some(value) = value.as_str().map(str::trim).filter(|s| {
                wire_json::units(s).take(2001).count() <= 2000 && !s.contains(['\r', '\n'])
            }) else {
                return Err("Use a single-line credential of at most 2000 characters.".into());
            };
            if !value.is_empty() {
                if key == "microsoftTenantId" {
                    crate::providers::microsoft_oauth::microsoft_tenant(Some(value))
                        .map_err(|err| err.to_string())?;
                }
                updates.insert(field.into(), value.into());
            }
        }
    }
    if let Some(provider) = input.get("jevProvider") {
        if !matches!(
            provider.as_str(),
            Some("typesafe" | "vercel" | "openrouter")
        ) {
            return Err("Choose a decision model provider.".into());
        }
        updates.insert("TYPESAFE_PROVIDER".into(), provider.clone());
    }
    Ok(updates)
}

pub async fn save_config(
    store: Inject<Store>,
    settings: Inject<Settings>,
    dispatch: Inject<Dispatch>,
    request: Request,
) -> Response {
    let Some(input) = json_input(&request) else {
        return error(StatusCode::BAD_REQUEST, "Invalid connection settings.");
    };
    let updates = match parse_config_updates(&input) {
        Ok(updates) => updates,
        Err(message) => return error(StatusCode::BAD_REQUEST, &message),
    };
    if settings.preview_read_only_config {
        return error(
            StatusCode::BAD_REQUEST,
            "Change connection settings in the Electron app.",
        );
    }
    match tokio::task::spawn_blocking(move || {
        dispatch.while_running(|| {
            store.update_provider_config(|saved| settings.update_provider_config(saved, &updates))
        })
    })
    .await
    {
        Ok(Some(Ok(Ok(())))) => Json(json!({"ok":true})).into_response(),
        Ok(Some(Ok(Err(problem)))) => error(StatusCode::BAD_REQUEST, &problem.to_string()),
        Ok(None) => error(StatusCode::SERVICE_UNAVAILABLE, PAUSED),
        _ => unreadable_store(),
    }
}

const AUTOPILOT_TABS: [&str; 5] = [
    "social",
    "promotions",
    "newsletters",
    "transactions",
    "updates",
];

pub async fn get_inbox_autopilot(store: Inject<Store>) -> Response {
    match tokio::task::spawn_blocking(move || store.inbox_autopilot()).await {
        Ok(Ok(settings)) => Json(settings).into_response(),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The mail store could not be read.",
        ),
    }
}

pub async fn put_inbox_autopilot(
    store: Inject<Store>,
    dispatch: Inject<Dispatch>,
    request: Request,
) -> Response {
    let is_json = request.header("content-type").is_some_and(|mime| {
        mime.split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("application/json")
    });
    let input = if let Some(body) = request.content().filter(|body| is_json && !body.is_empty()) {
        match wire_json::decode(body) {
            Ok(input) => Some(input),
            Err(_) => return error(StatusCode::BAD_REQUEST, "Invalid JSON request."),
        }
    } else {
        None
    };
    let input = match validate_autopilot(input.as_ref()) {
        Ok(input) => input,
        Err(message) => return error(StatusCode::BAD_REQUEST, &message),
    };
    match tokio::task::spawn_blocking(move || {
        dispatch.while_running(|| {
            store.save_inbox_autopilot(&input)?;
            Ok::<_, anyhow::Error>(input)
        })
    })
    .await
    {
        Ok(Some(Ok(input))) => Json(input).into_response(),
        Ok(None) => error(StatusCode::SERVICE_UNAVAILABLE, PAUSED),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The mail store could not be written.",
        ),
    }
}

fn validate_autopilot(input: Option<&Value>) -> Result<Value, String> {
    let Some(object) = input.and_then(Value::as_object) else {
        return Err(type_error("object", input));
    };
    let mut issues = Vec::new();
    let enabled = object.get("enabled").and_then(Value::as_bool);
    if enabled.is_none() {
        issues.push(type_error("boolean", object.get("enabled")));
    }
    if let Some(tabs) = object.get("tabs").and_then(Value::as_array) {
        let mut seen = [false; AUTOPILOT_TABS.len()];
        let mut duplicate = false;
        for tab in tabs {
            if let Some(index) = AUTOPILOT_TABS.iter().position(|allowed| tab == allowed) {
                duplicate |= seen[index];
                seen[index] = true;
            } else {
                issues.push(format!(
                    "Invalid option: expected one of \"{}\"",
                    AUTOPILOT_TABS.join("\"|\"")
                ));
            }
        }
        if tabs.len() > AUTOPILOT_TABS.len() {
            issues.push(format!(
                "Too big: expected array to have <={} items",
                AUTOPILOT_TABS.len()
            ));
        } else if duplicate
            && tabs
                .iter()
                .all(|tab| AUTOPILOT_TABS.iter().any(|allowed| tab == allowed))
        {
            issues.push("Choose each Inbox category once.".into());
        }
    } else {
        issues.push(type_error("array", object.get("tabs")));
    }
    let extra: Vec<_> = object
        .keys()
        .filter(|key| !matches!(key.as_str(), "enabled" | "tabs"))
        .map(|key| wire_json::encode(&Value::String(key.clone())))
        .collect();
    if !extra.is_empty() {
        let label = if extra.len() == 1 { "key" } else { "keys" };
        issues.push(format!("Unrecognized {label}: {}", extra.join(", ")));
    }
    if !issues.is_empty() {
        return Err(issues.join("; "));
    }
    let tabs = &object["tabs"];
    if enabled == Some(true) && tabs.as_array().is_some_and(Vec::is_empty) {
        return Err("Choose at least one low-value Inbox category.".into());
    }
    Ok(json!({"enabled": enabled, "tabs": tabs}))
}

fn type_error(expected: &str, input: Option<&Value>) -> String {
    let actual = match input {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    };
    format!("Invalid input: expected {expected}, received {actual}")
}

#[cfg(test)]
mod tests {
    use super::parse_config_updates;
    use serde_json::json;

    #[test]
    fn parses_microsoft_oauth_fields() {
        let updates = parse_config_updates(&json!({
            "microsoftClientId": "  ms-client-123  ",
            "microsoftClientSecret": "ms-secret-456",
            "microsoftTenantId": "organizations",
        }))
        .unwrap();
        assert_eq!(updates["MICROSOFT_CLIENT_ID"], "ms-client-123");
        assert_eq!(updates["MICROSOFT_CLIENT_SECRET"], "ms-secret-456");
        assert_eq!(updates["MICROSOFT_TENANT_ID"], "organizations");
    }

    #[test]
    fn omits_blank_microsoft_fields_so_saved_values_remain() {
        let updates = parse_config_updates(&json!({
            "microsoftClientId": "   ",
            "microsoftClientSecret": "",
            "microsoftTenantId": " ",
        }))
        .unwrap();
        assert!(updates.is_empty());
    }

    #[test]
    fn rejects_invalid_microsoft_tenant_id() {
        let err = parse_config_updates(&json!({
            "microsoftTenantId": "../evil",
        }))
        .unwrap_err();
        assert!(err.contains("Microsoft tenant ID"));
    }

    #[test]
    fn rejects_multiline_microsoft_credentials() {
        let err = parse_config_updates(&json!({
            "microsoftClientSecret": "line1\nline2",
        }))
        .unwrap_err();
        assert!(err.contains("single-line"));
    }
}
