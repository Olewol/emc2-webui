use anyhow::{Context, Result, ensure};
use laravel::Application;
use laravel::config::Env;
use laravel::http::middleware::{HandleCors, PreventRequestForgery, SpoofMethods, TrustHosts};
use serde_json::{Value, json};
use std::{
    env,
    sync::{Arc, RwLock},
};
use subtle::ConstantTimeEq;
use url::Url;

use crate::{
    http::middleware::desktop_session,
    http::web_auth::WebSessions,
    routes,
    store::{Bootstrap, Store, inbox_autopilot},
    wire_json,
};

pub struct Settings {
    desktop_token: Arc<RwLock<String>>,
    pub origins: Vec<String>,
    pub csrf: String,
    pub web_sessions: Arc<WebSessions>,
    web_hosts: Vec<String>,
    pub app_url: String,
    pub oauth_origin_known: bool,
    pub preview_read_only_config: bool,
    google_client_id: Option<String>,
    google_client_secret: Option<String>,
    microsoft_client_id: Option<String>,
    microsoft_client_secret: Option<String>,
    microsoft_tenant_id: Option<String>,
    jev_api_key: Option<String>,
    jev_provider: Option<String>,
    jev_endpoint: Option<String>,
    jev_model: Option<String>,
}

impl Settings {
    pub fn from_env(port: u16) -> Result<Self> {
        let desktop_token = env::var("MAIL_DESKTOP_TOKEN").unwrap_or_default();
        ensure!(
            !desktop_token.is_empty(),
            "A desktop session token is required"
        );
        let explicit_url = env::var("APP_URL").ok().filter(|s| !s.is_empty());
        let oauth_origin_known = explicit_url.is_some() || port != 0;
        let app_url = explicit_url.unwrap_or_else(|| format!("http://127.0.0.1:{port}"));
        let origin = Url::parse(&app_url)
            .context("Invalid APP_URL")?
            .origin()
            .ascii_serialization();
        let mut origins = vec![origin, "http://127.0.0.1:3001".into()];
        if let Ok(origin) = env::var("MAIL_RENDERER_ORIGIN")
            && !origin.is_empty()
        {
            origins.push(origin);
        }
        if let Ok(list) = env::var("EMC2_WEB_ALLOWED_ORIGINS") {
            for allowed in list.split(',').map(str::trim).filter(|value| !value.is_empty()) {
                origins.push(allowed.to_owned());
            }
        }
        let web_hosts: Vec<String> = origins
            .iter()
            .filter_map(|value| {
                Url::parse(value)
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_owned))
            })
            .collect();
        let web_sessions = Arc::new(WebSessions::from_env_password()?);
        let mut csrf = [0; 32];
        getrandom::fill(&mut csrf).map_err(|_| anyhow::anyhow!("Cannot generate a CSRF token"))?;
        Ok(Self {
            desktop_token: Arc::new(RwLock::new(desktop_token)),
            origins,
            csrf: hex::encode(csrf),
            web_sessions,
            web_hosts,
            app_url,
            oauth_origin_known,
            preview_read_only_config: env::var("EMC2_PREVIEW_READ_ONLY_CONFIG").as_deref()
                == Ok("1"),
            google_client_id: env::var("GOOGLE_CLIENT_ID")
                .ok()
                .map(|id| wire_json::literal(&id)),
            google_client_secret: env::var("GOOGLE_CLIENT_SECRET")
                .ok()
                .map(|value| wire_json::literal(&value)),
            jev_api_key: env::var("TYPESAFE_API_KEY").ok(),
            microsoft_client_id: env::var("MICROSOFT_CLIENT_ID")
                .ok()
                .map(|value| wire_json::literal(&value)),
            microsoft_client_secret: env::var("MICROSOFT_CLIENT_SECRET")
                .ok()
                .map(|value| wire_json::literal(&value)),
            microsoft_tenant_id: env::var("MICROSOFT_TENANT_ID")
                .ok()
                .map(|value| wire_json::literal(&value)),
            jev_provider: env::var("TYPESAFE_PROVIDER").ok(),
            jev_endpoint: env::var("TYPESAFE_ENDPOINT").ok(),
            jev_model: env::var("TYPESAFE_MODEL").ok(),
        })
    }

    pub fn desktop_token_handle(&self) -> Arc<RwLock<String>> {
        self.desktop_token.clone()
    }

    pub fn has_desktop_token(&self) -> bool {
        !self
            .desktop_token
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_empty()
    }

    pub fn host_allowed(&self, host: &str) -> bool {
        matches!(host, "127.0.0.1" | "localhost")
            || self.web_hosts.iter().any(|allowed| allowed == host)
    }

    pub fn matches_desktop_token(&self, candidate: &[u8]) -> bool {
        let token = self
            .desktop_token
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        bool::from(candidate.ct_eq(token.as_bytes()))
    }

    pub fn google_credentials(&self, saved: &Value) -> Option<(String, String)> {
        let read = |explicit, key| {
            let value = setting(explicit, saved, key).filter(|value| !value.is_empty())?;
            crate::providers::string(&Value::from(value)).ok()
        };
        Some((
            read(&self.google_client_id, "GOOGLE_CLIENT_ID")?,
            read(&self.google_client_secret, "GOOGLE_CLIENT_SECRET")?,
        ))
    }

    pub fn microsoft_credentials(
        &self,
        saved: &Value,
    ) -> Option<(String, Option<String>, Option<String>)> {
        let read = |explicit, key| {
            let value = setting(explicit, saved, key).filter(|value| !value.is_empty())?;
            crate::providers::string(&Value::from(value)).ok()
        };
        let client_id = read(&self.microsoft_client_id, "MICROSOFT_CLIENT_ID")?;
        let secret = read(&self.microsoft_client_secret, "MICROSOFT_CLIENT_SECRET");
        let tenant = read(&self.microsoft_tenant_id, "MICROSOFT_TENANT_ID");
        Some((client_id, secret, tenant))
    }

    pub fn decision_model(&self, saved: &Value) -> anyhow::Result<Option<crate::sorting::Model>> {
        let Some(key) =
            setting(&self.jev_api_key, saved, "TYPESAFE_API_KEY").filter(|s| !s.is_empty())
        else {
            return Ok(None);
        };
        let provider = self.checked_jev_provider(saved)?;
        let (endpoint, model) = match provider {
            "vercel" => (
                "https://ai-gateway.vercel.sh/typesafe/v1/systemone",
                "typesafe-ai/jev",
            ),
            "openrouter" => (
                "https://openrouter.ai/api/alpha/decisions",
                "typesafe/jev-1.13",
            ),
            _ => ("https://api.typesafe.ai/v1/systemone", "jev-latest"),
        };
        crate::sorting::Model::new(
            key,
            self.jev_endpoint
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or(endpoint),
            self.jev_model
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or(model),
        )
        .map(Some)
    }

    pub fn bootstrap(&self, rows: Bootstrap) -> Result<Value> {
        let saved = &rows.config;
        let google_id =
            setting(&self.google_client_id, saved, "GOOGLE_CLIENT_ID").filter(|s| !s.is_empty());
        let google_secret = setting(&self.google_client_secret, saved, "GOOGLE_CLIENT_SECRET");
        let jev_key = setting(&self.jev_api_key, saved, "TYPESAFE_API_KEY");
        let provider = self.checked_jev_provider(saved)?;
        let ms_id = setting(&self.microsoft_client_id, &rows.config, "MICROSOFT_CLIENT_ID")
            .filter(|s| !s.is_empty());
        let ms_tenant = setting(&self.microsoft_tenant_id, &rows.config, "MICROSOFT_TENANT_ID")
            .filter(|s| !s.is_empty());
        let mut status = json!({
            "draftCount": rows.draft_count,
            "draftToken": rows.draft_token.to_string(),
            "composePreferences": rows.compose.filter(|value| !value.is_null()).unwrap_or_else(crate::http::settings::empty_compose),
            "privacyWords": rows.privacy.filter(|value| !value.is_null()).unwrap_or_else(|| json!({"hidden": [], "visible": []})),
            "csrf": self.csrf,
            "accounts": rows.accounts,
            "historyImports": [],
            "labels": rows.labels,
            "autoLabels": rows.auto_labels,
            "autoLabelRuns": rows.auto_label_runs,
            "rules": rows.rules,
            "googleConfigured": google_id.is_some() && google_secret.is_some_and(|s| !s.is_empty()),
            "googleClientId": google_id,
            "microsoftConfigured": ms_id.is_some(),
            "microsoftClientId": ms_id,
            "microsoftTenantId": ms_tenant,
            "jevConfigured": jev_key.is_some_and(|s| !s.is_empty()),
            "jevProvider": provider,
            "inboxAutopilot": inbox_autopilot(rows.autopilot),
            "lastSync": rows.last_sync,
            "syncing": false,
        });
        if let Some(prefs) = rows
            .reply_reminder_preferences
            .filter(|value| !value.is_null())
        {
            status["replyReminderPreferences"] = prefs;
        }
        Ok(status)
    }

    fn checked_jev_provider(&self, saved: &Value) -> Result<&'static str> {
        let jev_key = setting(&self.jev_api_key, saved, "TYPESAFE_API_KEY");
        let provider = jev_provider(setting(&self.jev_provider, saved, "TYPESAFE_PROVIDER"));
        let inherited_provider = jev_provider(self.jev_provider.as_deref());
        let stored_provider = jev_provider(saved["TYPESAFE_PROVIDER"].as_str());
        ensure!(
            !self.jev_api_key.as_deref().is_some_and(|s| !s.is_empty())
                || inherited_provider == provider,
            "Change the inherited provider and credential together"
        );
        ensure!(
            self.jev_api_key.is_some()
                || !jev_key.is_some_and(|s| !s.is_empty())
                || provider == stored_provider,
            "The saved decision-model key belongs to another provider"
        );
        Ok(provider)
    }

    pub fn update_provider_config(
        &self,
        saved: &mut serde_json::Map<String, Value>,
        updates: &serde_json::Map<String, Value>,
    ) -> Result<()> {
        let old = jev_provider(saved.get("TYPESAFE_PROVIDER").and_then(Value::as_str));
        let requested = updates.get("TYPESAFE_PROVIDER").and_then(Value::as_str);
        let replacing_key = updates.contains_key("TYPESAFE_API_KEY");
        if let Some(provider) = requested {
            ensure!(
                self.jev_provider
                    .as_deref()
                    .is_none_or(|launch| jev_provider(Some(launch)) == provider),
                "Change the inherited provider and credential together in the launch environment."
            );
            if !replacing_key && provider != old {
                saved.shift_remove("TYPESAFE_API_KEY");
            }
        }
        saved.shift_remove("OPENAI_API_KEY");
        saved.extend(updates.clone());
        if replacing_key && let Some(provider) = requested.or(self.jev_provider.as_deref()) {
            saved.insert(
                "TYPESAFE_PROVIDER".into(),
                jev_provider(Some(provider)).into(),
            );
        }
        self.checked_jev_provider(&Value::Object(saved.clone()))?;
        Ok(())
    }
}

fn jev_provider(value: Option<&str>) -> &'static str {
    match value {
        Some("vercel") => "vercel",
        Some("openrouter") => "openrouter",
        _ => "typesafe",
    }
}

fn setting<'a>(explicit: &'a Option<String>, saved: &'a Value, name: &str) -> Option<&'a str> {
    explicit.as_deref().or_else(|| saved[name].as_str())
}

pub fn configure(
    settings: Settings,
    store: Store,
    port: u16,
    desktop_online: Option<Arc<std::sync::atomic::AtomicBool>>,
) -> (Application, Arc<Store>, Arc<crate::outbox::Dispatch>) {
    let store = Arc::new(store);
    let settings = Arc::new(settings);
    let dispatch = Arc::new(crate::providers::dispatch(
        store.clone(),
        settings.clone(),
        desktop_online,
    ));
    let registered_store = store.clone();
    let registered_dispatch = dispatch.clone();
    let app = Application::configure()
        .replace_env(Env::default())
        .with_envs([("APP_DEBUG", "false"), ("CACHE_STORE", "memory")])
        .with_services(move |services| {
            services.instance_as::<crate::outbox::Dispatch>(registered_dispatch);
            services.instance(crate::providers::oauth::Pending::default());
            services.instance(crate::providers::accounts::AccountSync::default());
            services.instance(crate::mcp::Port(port));
            services.instance(crate::logos::Logos::default());
            services.instance(crate::workspace_backup::Backup::default());
            services.instance(crate::http::desktop::Assets::from_env());
            services
                .instance_as::<Settings>(settings)
                .instance_as::<Store>(registered_store);
        })
        .booted(|app| async move {
            let dispatch = app.resolve::<crate::outbox::Dispatch>().await?;
            if dispatch.deliver.is_some() {
                let store = app.resolve::<Store>().await?;
                laravel::task::spawn(crate::outbox::Dispatch::run(
                    store.clone(),
                    dispatch.clone(),
                ));
                let settings = app.resolve::<Settings>().await?;
                crate::history_import::resume_running(
                    store.clone(),
                    settings.clone(),
                    dispatch.clone(),
                );
                laravel::task::spawn(crate::providers::watch(store, dispatch, settings));
            }
            Ok(())
        })
        .with_middleware(|middleware, _| {
            middleware
                .remove::<HandleCors>()
                .remove::<PreventRequestForgery>()
                .remove::<SpoofMethods>()
                .remove::<TrustHosts>()
                .append(desktop_session);
        })
        .with_routing(|routing, _| {
            routing.routes(routes::api);
        })
        .create();
    (app, store, dispatch)
}
