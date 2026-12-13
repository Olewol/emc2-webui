use std::collections::BTreeSet;

use emc2_gpui_prototype::mail::AgentGrant;
use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb,
};

use crate::{Inbox, theme};

use super::{
    ActionKind, GrantEditDraft, SettingsField, compact_button, keep_pointer_focus, section_heading,
    segment_tab, segmented_group, setting_row, settings_card, switch, toggle_chip,
};

pub(crate) const AGENT_TOOLS: [(&str, &str); 15] = [
    ("list_accounts", "List allowed accounts"),
    ("list_emails", "List cached emails"),
    ("search_emails", "Search cached emails"),
    ("read_email", "Read a selected email"),
    ("get_thread", "Read a conversation"),
    ("propose_draft", "Propose a reply draft"),
    ("reply_to_email", "Propose a reply (opens in Drafts)"),
    ("archive_email", "Propose archiving an email"),
    ("mark_read", "Propose marking an email read"),
    ("list_projects", "List single-account projects"),
    ("list_commitments", "List single-account commitments"),
    (
        "create_project",
        "Create projects immediately without review",
    ),
    (
        "track_commitment",
        "Track open commitments immediately without review",
    ),
    (
        "mark_handled",
        "Mark email handled (local, undoable, no review)",
    ),
    (
        "manage_inbox_rules",
        "Route senders to Inbox tabs (no review)",
    ),
];

pub(crate) const AGENT_PROVIDERS: [(&str, &str, &str, &str); 8] = [
    (
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        "gpt-4.1-mini",
    ),
    (
        "deepseek",
        "DeepSeek",
        "https://api.deepseek.com/v1",
        "deepseek-chat",
    ),
    (
        "anthropic",
        "Anthropic (Claude API)",
        "https://api.anthropic.com",
        "claude-opus-5-5",
    ),
    (
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "openai/gpt-4.1-mini",
    ),
    (
        "groq",
        "Groq",
        "https://api.groq.com/openai/v1",
        "llama-3.3-70b-versatile",
    ),
    (
        "mistral",
        "Mistral",
        "https://api.mistral.ai/v1",
        "mistral-small-latest",
    ),
    ("xai", "xAI", "https://api.x.ai/v1", "grok-4.7"),
    ("custom", "Other OpenAI-compatible", "", ""),
];

pub(crate) const AGENT_PRESETS: [(&str, &str, &str, &[&str]); 3] = [
    (
        "Read mail",
        "Find and understand cached conversations.",
        "Reading assistant",
        &[
            "list_accounts",
            "list_emails",
            "search_emails",
            "read_email",
            "get_thread",
        ],
    ),
    (
        "Organize work",
        "Read mail, projects and follow-ups.",
        "Organizing assistant",
        &[
            "list_accounts",
            "list_emails",
            "search_emails",
            "read_email",
            "get_thread",
            "list_projects",
            "list_commitments",
        ],
    ),
    (
        "Prepare replies",
        "Draft a reply for your review.",
        "Reply assistant",
        &["read_email", "propose_draft"],
    ),
];

const DEFAULT_OPENCODE_ENDPOINT: &str = "http://127.0.0.1:32145/mcp";

pub(crate) fn default_agent_tools() -> BTreeSet<String> {
    AGENT_PRESETS[0]
        .3
        .iter()
        .map(|tool| (*tool).to_owned())
        .collect()
}

pub(crate) fn tool_label(tool: &str) -> &str {
    AGENT_TOOLS
        .iter()
        .find(|(id, _)| *id == tool)
        .map_or(tool, |(_, label)| *label)
}

#[cfg(test)]
pub(crate) fn provider_defaults(provider_id: &str) -> (&'static str, &'static str) {
    AGENT_PROVIDERS
        .iter()
        .find(|(id, _, _, _)| *id == provider_id)
        .map_or(("", ""), |(_, _, url, model)| (*url, *model))
}

pub(crate) fn grant_can_reply(tools: &[String]) -> bool {
    tools.iter().any(|t| t == "read_email") && tools.iter().any(|t| t == "propose_draft")
}

pub(crate) fn capability_summary(tools: &[String]) -> String {
    let has_any = |candidates: &[&str]| {
        tools
            .iter()
            .any(|tool| candidates.iter().any(|c| c == tool))
    };
    let mut parts = Vec::new();
    if has_any(&[
        "list_accounts",
        "list_emails",
        "search_emails",
        "read_email",
        "get_thread",
        "list_projects",
        "list_commitments",
    ]) {
        parts.push("Read cached data");
    }
    if has_any(&["propose_draft", "reply_to_email"]) {
        parts.push("Reply drafts for review");
    }
    if has_any(&["archive_email", "mark_read"]) {
        parts.push("Mail changes for review");
    }
    if has_any(&["mark_handled", "manage_inbox_rules"]) {
        parts.push("Manages your Inbox");
    }
    if has_any(&["create_project"]) {
        parts.push("Create projects without review");
    }
    if has_any(&["track_commitment"]) {
        parts.push("Track work without review");
    }
    parts.join(" · ")
}

pub(crate) fn opencode_config_json(credential: &str, endpoint: &str) -> String {
    let url = if endpoint.trim().is_empty() {
        DEFAULT_OPENCODE_ENDPOINT
    } else {
        endpoint.trim()
    };
    serde_json::to_string_pretty(&serde_json::json!({
        "$schema": "https://opencode.ai/config.json",
        "mcp": {
            "emc2": {
                "type": "remote",
                "url": url,
                "enabled": true,
                "oauth": false,
                "headers": {
                    "Authorization": format!("Bearer {credential}")
                }
            }
        }
    }))
    .unwrap_or_default()
}

pub(crate) fn opencode_config_preview(endpoint: &str) -> String {
    opencode_config_json("YOUR_GRANT_CREDENTIAL", endpoint)
}

pub(crate) fn parse_daily_limit(text: &str) -> u32 {
    text.trim()
        .parse::<u32>()
        .map_or(20, |value| value.clamp(1, 200))
}

fn disclosure_row(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    open: bool,
) -> gpui::Stateful<Div> {
    let palette = theme::palette();
    let indicator = if open { "▾" } else { "▸" };
    keep_pointer_focus(div().id(id.into()))
        .w_full()
        .px_4()
        .py_2p5()
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .text_size(px(theme::LABEL_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.ink))
        .hover(|row| row.bg(rgb(palette.soft)))
        .tab_index(0)
        .focus(theme::focus_ring)
        .child(
            div()
                .w(px(12.))
                .flex_none()
                .text_color(rgb(palette.muted))
                .child(indicator),
        )
        .child(label.into())
}

impl Inbox {
    pub(super) fn fetch_mcp_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.mcp_loading {
            return;
        }
        self.settings_pages.mcp_loading = true;
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.mcp_settings() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.mcp_loading = false;
                match result {
                    Ok(mcp) => {
                        if !inbox.settings_pages.mcp_open_seeded {
                            inbox.settings_pages.mcp_open = mcp.enabled;
                            inbox.settings_pages.mcp_open_seeded = true;
                        }
                        inbox.settings_pages.mcp = Some(mcp);
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn update_mcp_settings(
        &mut self,
        enabled: Option<bool>,
        allow_sending: Option<bool>,
        regenerate_token: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.update_mcp_settings(&csrf, enabled, allow_sending, regenerate_token)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(mut mcp) => {
                        if mcp.endpoint.is_none() {
                            mcp.endpoint = inbox
                                .settings_pages
                                .mcp
                                .as_ref()
                                .and_then(|old| old.endpoint.clone());
                        }
                        if let Some(next_enabled) = enabled {
                            inbox.settings_pages.mcp_open = next_enabled;
                        }
                        inbox.settings_pages.mcp = Some(mcp);
                        inbox.settings_pages.status = Some(if regenerate_token {
                            "MCP token regenerated.".to_owned()
                        } else {
                            "MCP settings updated.".to_owned()
                        });
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn fetch_agent_grants(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.grants_loading {
            return;
        }
        self.settings_pages.grants_loading = true;
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.agent_grants() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.grants_loading = false;
                match result {
                    Ok(grants) => {
                        if !inbox.settings_pages.add_agent_open_seeded {
                            inbox.settings_pages.add_agent_open = grants.is_empty();
                            inbox.settings_pages.add_agent_open_seeded = true;
                        }
                        let reply_ids: Vec<String> = grants
                            .iter()
                            .filter(|grant| grant_can_reply(&grant.tools))
                            .map(|grant| grant.id.clone())
                            .collect();
                        inbox.settings_pages.grants = Some(grants);
                        for id in reply_ids {
                            inbox.fetch_agent_provider(id.clone(), cx);
                            inbox.fetch_agent_automation(id, cx);
                        }
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn fetch_agent_provider(&mut self, grant_id: String, cx: &mut Context<Self>) {
        let draft = self
            .settings_pages
            .grant_providers
            .entry(grant_id.clone())
            .or_default();
        if draft.loading {
            return;
        }
        draft.loading = true;
        let api = self.api.clone();
        let id = grant_id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.agent_provider(&id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let draft = inbox
                    .settings_pages
                    .grant_providers
                    .entry(grant_id)
                    .or_default();
                draft.loading = false;
                match result {
                    Ok(saved) => {
                        draft.loaded = true;
                        if let Some(ref value) = saved {
                            draft.provider = value.provider.clone();
                            draft.base_url = value.base_url.clone();
                            draft.model = value.model.clone();
                        }
                        draft.saved = saved;
                    }
                    Err(err) => {
                        inbox.settings_pages.error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_agent_provider(&mut self, grant_id: String, can_reply: bool, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let draft = self
            .settings_pages
            .grant_providers
            .entry(grant_id.clone())
            .or_default()
            .clone();
        let provider = draft.provider.clone();
        let base_url = if provider == "custom" {
            Some(draft.base_url.trim().to_owned())
        } else {
            None
        };
        let model = draft.model.trim().to_owned();
        if model.is_empty() {
            self.settings_pages.error = Some("Enter a model ID.".to_owned());
            cx.notify();
            return;
        }
        if provider == "custom" && base_url.as_deref().unwrap_or_default().is_empty() {
            self.settings_pages.error = Some("Enter a public HTTPS base URL.".to_owned());
            cx.notify();
            return;
        }
        let needs_key = draft
            .saved
            .as_ref()
            .is_none_or(|saved| saved.base_url != draft.base_url);
        if needs_key && draft.api_key.is_empty() {
            self.settings_pages.error = Some("Enter an API key.".to_owned());
            cx.notify();
            return;
        }
        let api_key = if draft.api_key.is_empty() {
            None
        } else {
            Some(draft.api_key.clone())
        };
        let had_saved = draft.saved.is_some();
        let revision = draft.saved.as_ref().map(|s| s.revision.clone());

        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();

        let api = self.api.clone();
        let id = grant_id.clone();
        let work = cx.background_executor().spawn(async move {
            let saved = api.save_agent_provider(
                &csrf,
                &id,
                &provider,
                base_url.as_deref(),
                &model,
                api_key.as_deref(),
                revision.as_deref(),
            )?;
            let mut auto_enabled = false;
            if !had_saved && can_reply {
                if let Ok(None) = api.agent_automation(&id) {
                    if api
                        .save_agent_automation(&csrf, &id, true, "important", "", 20, None)
                        .is_ok()
                    {
                        auto_enabled = true;
                    }
                }
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((saved, auto_enabled))
        });

        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok((saved, auto_enabled)) => {
                        let entry = inbox
                            .settings_pages
                            .grant_providers
                            .entry(grant_id.clone())
                            .or_default();
                        entry.loaded = true;
                        entry.provider = saved.provider.clone();
                        entry.base_url = saved.base_url.clone();
                        entry.model = saved.model.clone();
                        entry.api_key.clear();
                        entry.saved = Some(saved);
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status = Some(if auto_enabled {
                            "Key saved locally, encrypted. Automatic replies are on for new mail."
                                .to_owned()
                        } else {
                            "Key saved locally, encrypted. Connection not tested.".to_owned()
                        });
                        if can_reply {
                            inbox.fetch_agent_automation(grant_id, cx);
                        }
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete_agent_provider(&mut self, grant_id: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let Some(revision) = self
            .settings_pages
            .grant_providers
            .get(&grant_id)
            .and_then(|d| d.saved.as_ref())
            .map(|s| s.revision.clone())
        else {
            return;
        };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let id = grant_id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_agent_provider(&csrf, &id, &revision) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(entry) = inbox.settings_pages.grant_providers.get_mut(&grant_id)
                        {
                            entry.saved = None;
                            entry.api_key.clear();
                        }
                        inbox.settings_pages.status = Some("Key removed.".to_owned());
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn fetch_agent_automation(&mut self, grant_id: String, cx: &mut Context<Self>) {
        let draft = self
            .settings_pages
            .grant_automations
            .entry(grant_id.clone())
            .or_default();
        if draft.loading {
            return;
        }
        draft.loading = true;
        let api = self.api.clone();
        let id = grant_id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.agent_automation(&id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let draft = inbox
                    .settings_pages
                    .grant_automations
                    .entry(grant_id)
                    .or_default();
                draft.loading = false;
                if let Ok(saved) = result {
                    draft.loaded = true;
                    if let Some(ref value) = saved {
                        draft.scope = value.scope.clone();
                        draft.instruction = value.instruction.clone();
                        draft.daily_limit = value.daily_limit.to_string();
                    }
                    draft.saved = saved;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_agent_automation(
        &mut self,
        grant_id: String,
        enabled: bool,
        use_draft_options: bool,
        scan_after: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        let draft = self
            .settings_pages
            .grant_automations
            .entry(grant_id.clone())
            .or_default()
            .clone();
        let (scope, instruction, daily_limit) = if use_draft_options {
            (
                draft.scope.clone(),
                draft.instruction.trim().to_owned(),
                parse_daily_limit(&draft.daily_limit),
            )
        } else if let Some(ref saved) = draft.saved {
            (
                saved.scope.clone(),
                saved.instruction.clone(),
                saved.daily_limit.clamp(1, 200),
            )
        } else {
            ("important".to_owned(), String::new(), 20)
        };
        let revision = draft.saved.as_ref().map(|s| s.revision.clone());

        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();

        let api = self.api.clone();
        let id = grant_id.clone();
        let work = cx.background_executor().spawn(async move {
            let saved = api.save_agent_automation(
                &csrf,
                &id,
                enabled,
                &scope,
                &instruction,
                daily_limit,
                revision.as_deref(),
            )?;
            let scanned = if scan_after {
                Some(api.scan_agent_automation(&csrf, &id)?)
            } else {
                None
            };
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((saved, scanned))
        });

        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok((saved, scanned)) => {
                        let entry = inbox
                            .settings_pages
                            .grant_automations
                            .entry(grant_id)
                            .or_default();
                        let was_loaded = entry.loaded;
                        entry.loaded = true;
                        if use_draft_options || !was_loaded {
                            entry.scope = saved.scope.clone();
                            entry.instruction = saved.instruction.clone();
                            entry.daily_limit = saved.daily_limit.to_string();
                        }
                        entry.saved = Some(saved);
                        inbox.settings_pages.status = Some(if let Some(scan) = scanned {
                            if scan.queued > 0 {
                                format!(
                                    "Agent started. Scan queued for {} unread email{}.",
                                    scan.queued,
                                    if scan.queued == 1 { "" } else { "s" }
                                )
                            } else {
                                "Agent started. No unread inbox email to scan now.".to_owned()
                            }
                        } else if use_draft_options {
                            "Automatic reply options saved.".to_owned()
                        } else if enabled {
                            "Automatic replies on.".to_owned()
                        } else {
                            "Automatic replies off.".to_owned()
                        });
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn scan_agent_automation(&mut self, grant_id: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.scan_agent_automation(&csrf, &grant_id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(scan) => {
                        inbox.settings_pages.status = Some(if scan.queued > 0 {
                            format!(
                                "Scan started for {} unread email{}. Replies appear in Agent review.",
                                scan.queued,
                                if scan.queued == 1 { "" } else { "s" }
                            )
                        } else {
                            "No unread inbox email to scan now.".to_owned()
                        });
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn create_agent_grant(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let name = self.settings_pages.new_agent_name.trim().to_owned();
        if name.is_empty() {
            self.settings_pages.error = Some("Enter a name for the assistant.".to_owned());
            cx.notify();
            return;
        }
        let accounts = self.rail_accounts();
        let account_ids: Vec<String> = if accounts.len() == 1 {
            vec![accounts[0].id.clone()]
        } else {
            accounts
                .iter()
                .filter(|account| self.settings_pages.new_agent_accounts.contains(&account.id))
                .map(|account| account.id.clone())
                .collect()
        };
        if account_ids.is_empty() {
            self.settings_pages.error =
                Some("Select at least one account to share with this assistant.".to_owned());
            cx.notify();
            return;
        }
        let tools: Vec<String> = AGENT_TOOLS
            .iter()
            .filter(|(id, _)| self.settings_pages.new_agent_tools.contains(*id))
            .map(|(id, _)| (*id).to_owned())
            .collect();
        if tools.is_empty() {
            self.settings_pages.error =
                Some("Select at least one tool for this assistant.".to_owned());
            cx.notify();
            return;
        }
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.create_agent_grant(&csrf, &name, &account_ids, &tools) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(_) => {
                        inbox.settings_pages.new_agent_name.clear();
                        inbox.settings_pages.new_agent_tools = default_agent_tools();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.add_agent_open = false;
                        inbox.settings_pages.status = Some("Assistant access created.".to_owned());
                        inbox.fetch_agent_grants(cx);
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_agent_grant_edit(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let Some(draft) = self.settings_pages.editing_grant.clone() else {
            return;
        };
        let account_ids: Vec<String> = self
            .rail_accounts()
            .iter()
            .filter(|account| draft.account_ids.contains(&account.id))
            .map(|account| account.id.clone())
            .collect();
        let tools: Vec<String> = AGENT_TOOLS
            .iter()
            .filter(|(id, _)| draft.tools.contains(*id))
            .map(|(id, _)| (*id).to_owned())
            .collect();
        if account_ids.is_empty() || tools.is_empty() {
            self.settings_pages.error =
                Some("Select at least one account and one permission.".to_owned());
            cx.notify();
            return;
        }
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.update_agent_grant(&csrf, &draft.id, &account_ids, &tools) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(_) => {
                        inbox.settings_pages.editing_grant = None;
                        inbox.settings_pages.status = Some("Assistant access saved.".to_owned());
                        inbox.fetch_agent_grants(cx);
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete_agent_grant(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        self.settings_pages.confirm_remove_grant = None;
        cx.notify();
        let api = self.api.clone();
        let id_copy = id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_agent_grant(&csrf, &id_copy) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.grant_providers.remove(&id);
                        inbox.settings_pages.grant_automations.remove(&id);
                        if inbox
                            .settings_pages
                            .editing_grant
                            .as_ref()
                            .is_some_and(|e| e.id == id)
                        {
                            inbox.settings_pages.editing_grant = None;
                        }
                        inbox.settings_pages.status = Some("Assistant removed.".to_owned());
                        inbox.fetch_agent_grants(cx);
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn render_grant_card(
        &self,
        index: usize,
        grant: &AgentGrant,
        mcp_endpoint: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let accounts = self.rail_accounts();
        let grant_id = grant.id.clone();

        let account_labels: String = grant
            .account_ids
            .iter()
            .map(|id| {
                accounts
                    .iter()
                    .enumerate()
                    .find(|(_, account)| &account.id == id)
                    .map(|(i, account)| self.account_label(i, account))
                    .unwrap_or_else(|| "Removed account".to_owned())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let summary = capability_summary(&grant.tools);
        let confirming_remove =
            self.settings_pages.confirm_remove_grant.as_deref() == Some(grant.id.as_str());

        // Header row: name + Remove assistant (with inline confirm) + summary
        let remove_control: AnyElement = if confirming_remove {
            let del_id = grant_id.clone();
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    compact_button(
                        SharedString::from(format!("grant-confirm-del-{index}")),
                        "Confirm remove",
                        ActionKind::Primary,
                        !busy,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            inbox.delete_agent_grant(del_id.clone(), cx);
                        }
                    })),
                )
                .child(
                    compact_button(
                        SharedString::from(format!("grant-cancel-del-{index}")),
                        "Cancel",
                        ActionKind::Secondary,
                        !busy,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.settings_pages.confirm_remove_grant = None;
                        cx.notify();
                    })),
                )
                .into_any_element()
        } else {
            let ask_id = grant_id.clone();
            compact_button(
                SharedString::from(format!("grant-del-{index}")),
                "Remove assistant",
                ActionKind::Ghost,
                !busy,
            )
            .on_click(cx.listener(move |inbox, _, _, cx| {
                inbox.settings_pages.confirm_remove_grant = Some(ask_id.clone());
                cx.notify();
            }))
            .into_any_element()
        };

        let header_row = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child(grant.name.clone()),
                    )
                    .child(remove_control),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .child(
                        div()
                            .text_color(rgb(palette.accent))
                            .child(format!("Accounts: {account_labels}")),
                    )
                    .when(!summary.is_empty(), |row| {
                        row.child(div().text_color(rgb(palette.muted)).child(summary))
                    }),
            )
            .when(confirming_remove, |box_| {
                box_.child(
                    div()
                        .pt_1()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.muted))
                        .child("Disables this assistant's access and removes its saved provider key. Action history stays."),
                )
            })
            .into_any_element();

        let mut rows: Vec<AnyElement> = vec![header_row];

        // Permissions / Edit access row
        let is_editing = self
            .settings_pages
            .editing_grant
            .as_ref()
            .is_some_and(|e| e.id == grant.id);
        if is_editing {
            if let Some(edit_draft) = self.settings_pages.editing_grant.as_ref() {
                let edit_row = div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.muted))
                            .child("Allowed accounts"),
                    )
                    .child(div().flex().flex_wrap().gap_1p5().children(
                        accounts.iter().enumerate().map(|(acc_idx, account)| {
                            let acc_id = account.id.clone();
                            let active = edit_draft.account_ids.contains(&account.id);
                            let label = self.account_label(acc_idx, account);
                            toggle_chip(
                                SharedString::from(format!("grant-edit-acc-{index}-{acc_idx}")),
                                label,
                                active,
                            )
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                if let Some(edit) = inbox.settings_pages.editing_grant.as_mut() {
                                    if !edit.account_ids.remove(&acc_id) {
                                        edit.account_ids.insert(acc_id.clone());
                                    }
                                    cx.notify();
                                }
                            }))
                        }),
                    ))
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.muted))
                            .child("Permissions"),
                    )
                    .child(div().flex().flex_wrap().gap_1p5().children(
                        AGENT_TOOLS.iter().enumerate().map(|(tool_idx, (tool_id, label))| {
                            let tid = (*tool_id).to_owned();
                            let active = edit_draft.tools.contains(*tool_id);
                            toggle_chip(
                                SharedString::from(format!("grant-edit-tool-{index}-{tool_idx}")),
                                *label,
                                active,
                            )
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                if let Some(edit) = inbox.settings_pages.editing_grant.as_mut() {
                                    if !edit.tools.remove(&tid) {
                                        edit.tools.insert(tid.clone());
                                    }
                                    cx.notify();
                                }
                            }))
                        }),
                    ))
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Changes apply to the assistant's next request. Pending proposals that lose access can no longer be approved."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                compact_button(
                                    SharedString::from(format!("grant-edit-save-{index}")),
                                    "Save access",
                                    ActionKind::Primary,
                                    !busy
                                        && !edit_draft.account_ids.is_empty()
                                        && !edit_draft.tools.is_empty(),
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.save_agent_grant_edit(cx);
                                    }
                                })),
                            )
                            .child(
                                compact_button(
                                    SharedString::from(format!("grant-edit-cancel-{index}")),
                                    "Cancel",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_pages.editing_grant = None;
                                    cx.notify();
                                })),
                            ),
                    )
                    .into_any_element();
                rows.push(edit_row);
            }
        } else {
            let perms_open = self
                .settings_pages
                .open_grant_permissions
                .contains(&grant.id);
            let perm_toggle_id = grant_id.clone();
            let perm_block = div()
                .w_full()
                .flex()
                .flex_col()
                .child(
                    disclosure_row(
                        SharedString::from(format!("grant-perms-toggle-{index}")),
                        format!("Permissions ({})", grant.tools.len()),
                        perms_open,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        if !inbox
                            .settings_pages
                            .open_grant_permissions
                            .remove(&perm_toggle_id)
                        {
                            inbox
                                .settings_pages
                                .open_grant_permissions
                                .insert(perm_toggle_id.clone());
                        }
                        cx.notify();
                    })),
                )
                .when(perms_open, |box_| {
                    box_.child(
                        div()
                            .px_4()
                            .pb_2p5()
                            .pl_8()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(grant.tools.iter().map(|tool| {
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(format!("• {}", tool_label(tool)))
                            })),
                    )
                })
                .into_any_element();
            rows.push(perm_block);

            let edit_grant_id = grant_id.clone();
            let edit_accounts: BTreeSet<String> = grant.account_ids.iter().cloned().collect();
            let edit_tools: BTreeSet<String> = grant.tools.iter().cloned().collect();
            rows.push(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .flex()
                    .items_center()
                    .child(
                        compact_button(
                            SharedString::from(format!("grant-edit-btn-{index}")),
                            "Edit access",
                            ActionKind::Ghost,
                            !busy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.settings_pages.editing_grant = Some(GrantEditDraft {
                                id: edit_grant_id.clone(),
                                account_ids: edit_accounts.clone(),
                                tools: edit_tools.clone(),
                            });
                            cx.notify();
                        })),
                    )
                    .into_any_element(),
            );
        }

        // Prepare replies automatically (only when grant has read_email + propose_draft)
        let can_reply = grant_can_reply(&grant.tools);
        if can_reply {
            let provider_has_key = self
                .settings_pages
                .grant_providers
                .get(&grant.id)
                .and_then(|d| d.saved.as_ref())
                .is_some_and(|s| s.has_key);
            let auto_draft = self
                .settings_pages
                .grant_automations
                .get(&grant.id)
                .cloned()
                .unwrap_or_default();
            let auto_enabled = auto_draft.saved.as_ref().is_some_and(|s| s.enabled);
            let toggle_id = grant_id.clone();
            let scan_id = grant_id.clone();
            let start_id = grant_id.clone();
            let opts_open = self
                .settings_pages
                .open_grant_automation_options
                .contains(&grant.id);
            let opts_toggle_id = grant_id.clone();

            let auto_detail = if !provider_has_key {
                "Add a provider key under Bring your own key to start this agent.".to_owned()
            } else if auto_enabled {
                let limit = auto_draft.saved.as_ref().map_or(20, |s| s.daily_limit);
                let count = auto_draft.saved.as_ref().and_then(|s| s.count).unwrap_or(0);
                format!(
                    "On for new mail. Puts reply proposals in Agent review. Nothing is sent. {count} of {limit} today."
                )
            } else {
                "Off. Start agent prepares replies for unread inbox mail now and turns on automatic replies for new mail."
                    .to_owned()
            };

            let auto_row = div()
                .w_full()
                .flex()
                .flex_col()
                .child(setting_row(
                    "Prepare replies automatically",
                    Some(SharedString::from(auto_detail)),
                    switch(
                        SharedString::from(format!("grant-auto-switch-{index}")),
                        auto_enabled,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy && (provider_has_key || auto_enabled) {
                            inbox.save_agent_automation(
                                toggle_id.clone(),
                                !auto_enabled,
                                false,
                                false,
                                cx,
                            );
                        }
                    })),
                ))
                .when(provider_has_key, |box_| {
                    let save_opts_id = grant_id.clone();
                    let scope_imp_id = grant_id.clone();
                    let scope_all_id = grant_id.clone();
                    box_.child(div().px_4().pb_2p5().flex().items_center().gap_2().child(
                        if auto_enabled {
                            compact_button(
                                SharedString::from(format!("grant-auto-scan-{index}")),
                                "Scan now",
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.scan_agent_automation(scan_id.clone(), cx);
                                    }
                                },
                            ))
                        } else {
                            compact_button(
                                SharedString::from(format!("grant-auto-start-{index}")),
                                "Start agent",
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.save_agent_automation(
                                            start_id.clone(),
                                            true,
                                            false,
                                            true,
                                            cx,
                                        );
                                    }
                                },
                            ))
                        },
                    ))
                    .child(
                        disclosure_row(
                            SharedString::from(format!("grant-auto-opts-toggle-{index}")),
                            "Automatic reply options",
                            opts_open,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            if !inbox
                                .settings_pages
                                .open_grant_automation_options
                                .remove(&opts_toggle_id)
                            {
                                inbox
                                    .settings_pages
                                    .open_grant_automation_options
                                    .insert(opts_toggle_id.clone());
                            }
                            cx.notify();
                        })),
                    )
                    .when(opts_open, |box_| {
                        box_.child(
                            div()
                                .px_4()
                                .pb_3()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(theme::PREVIEW_SIZE))
                                                .text_color(rgb(palette.muted))
                                                .child("New mail"),
                                        )
                                        .child(segmented_group([
                                            segment_tab(
                                                SharedString::from(format!(
                                                    "grant-auto-scope-imp-{index}"
                                                )),
                                                "Important only",
                                                None,
                                                auto_draft.scope != "all",
                                            )
                                            .on_click(
                                                cx.listener(move |inbox, _, _, cx| {
                                                    inbox
                                                        .settings_pages
                                                        .grant_automations
                                                        .entry(scope_imp_id.clone())
                                                        .or_default()
                                                        .scope = "important".to_owned();
                                                    cx.notify();
                                                }),
                                            ),
                                            segment_tab(
                                                SharedString::from(format!(
                                                    "grant-auto-scope-all-{index}"
                                                )),
                                                "All new mail",
                                                None,
                                                auto_draft.scope == "all",
                                            )
                                            .on_click(
                                                cx.listener(move |inbox, _, _, cx| {
                                                    inbox
                                                        .settings_pages
                                                        .grant_automations
                                                        .entry(scope_all_id.clone())
                                                        .or_default()
                                                        .scope = "all".to_owned();
                                                    cx.notify();
                                                }),
                                            ),
                                        ])),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::PREVIEW_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child("Reply instruction (optional)"),
                                )
                                .child(self.settings_text_box(
                                    SharedString::from(format!("grant-auto-inst-{index}")),
                                    SettingsField::AgentAutoInstruction(grant_id.clone()),
                                    &auto_draft.instruction,
                                    "Optional guidance for reply drafts…",
                                    false,
                                    true,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(theme::PREVIEW_SIZE))
                                                .text_color(rgb(palette.muted))
                                                .child("Daily limit (1–200)"),
                                        )
                                        .child(div().w(px(88.)).child(self.settings_text_box(
                                            SharedString::from(format!("grant-auto-limit-{index}")),
                                            SettingsField::AgentAutoDailyLimit(grant_id.clone()),
                                            &auto_draft.daily_limit,
                                            "20",
                                            false,
                                            false,
                                            cx,
                                        )))
                                        .child(
                                            compact_button(
                                                SharedString::from(format!(
                                                    "grant-auto-save-{index}"
                                                )),
                                                "Save options",
                                                ActionKind::Secondary,
                                                !busy,
                                            )
                                            .on_click(
                                                cx.listener(move |inbox, _, _, cx| {
                                                    if !inbox.settings_pages.busy {
                                                        inbox.save_agent_automation(
                                                            save_opts_id.clone(),
                                                            auto_enabled,
                                                            true,
                                                            false,
                                                            cx,
                                                        );
                                                    }
                                                }),
                                            ),
                                        ),
                                ),
                        )
                    })
                })
                .into_any_element();
            rows.push(auto_row);
        }

        // Bring your own key (BYOK) collapsible disclosure
        let byok_open = self.settings_pages.open_grant_providers.contains(&grant.id);
        let byok_toggle_id = grant_id.clone();
        let provider_draft = self
            .settings_pages
            .grant_providers
            .get(&grant.id)
            .cloned()
            .unwrap_or_default();
        let byok_block = div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                disclosure_row(
                    SharedString::from(format!("grant-byok-toggle-{index}")),
                    "Bring your own key",
                    byok_open,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    if !inbox
                        .settings_pages
                        .open_grant_providers
                        .remove(&byok_toggle_id)
                    {
                        inbox
                            .settings_pages
                            .open_grant_providers
                            .insert(byok_toggle_id.clone());
                        let loaded = inbox
                            .settings_pages
                            .grant_providers
                            .get(&byok_toggle_id)
                            .is_some_and(|d| d.loaded);
                        if !loaded {
                            inbox.fetch_agent_provider(byok_toggle_id.clone(), cx);
                        }
                    }
                    cx.notify();
                })),
            )
            .when(byok_open, |box_| {
                let save_id = grant_id.clone();
                let remove_id = grant_id.clone();
                let model_toggle_id = grant_id.clone();
                let is_custom = provider_draft.provider == "custom";
                let has_saved = provider_draft.saved.as_ref().is_some_and(|s| s.has_key);
                let needs_key = provider_draft
                    .saved
                    .as_ref()
                    .is_none_or(|s| s.base_url != provider_draft.base_url);
                let can_save = !busy
                    && !provider_draft.loading
                    && !provider_draft.model.trim().is_empty()
                    && (!is_custom || !provider_draft.base_url.trim().is_empty())
                    && (!needs_key || !provider_draft.api_key.is_empty());

                box_.child(
                    div()
                        .px_4()
                        .pb_3()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Choose a provider and save your API key for this assistant. The key stays encrypted on this device and is never shown after saving."),
                        )
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(palette.muted))
                                .child("Provider"),
                        )
                        .child(div().flex().flex_wrap().gap_1p5().children(
                            AGENT_PROVIDERS.iter().enumerate().map(
                                |(p_idx, (pid, label, default_url, default_model))| {
                                    let pid_str = (*pid).to_owned();
                                    let url_str = (*default_url).to_owned();
                                    let model_str = (*default_model).to_owned();
                                    let gid = grant_id.clone();
                                    let active = provider_draft.provider == *pid;
                                    toggle_chip(
                                        SharedString::from(format!(
                                            "grant-provider-{index}-{p_idx}"
                                        )),
                                        *label,
                                        active,
                                    )
                                    .on_click(cx.listener(move |inbox, _, _, cx| {
                                        let entry = inbox
                                            .settings_pages
                                            .grant_providers
                                            .entry(gid.clone())
                                            .or_default();
                                        entry.provider = pid_str.clone();
                                        entry.base_url = url_str.clone();
                                        entry.model = model_str.clone();
                                        entry.api_key.clear();
                                        cx.notify();
                                    }))
                                },
                            ),
                        ))
                        .when(is_custom, |col| {
                            col.child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("HTTPS base URL"),
                            )
                            .child(self.settings_text_box(
                                SharedString::from(format!("grant-provider-url-{index}")),
                                SettingsField::AgentProviderBaseUrl(grant_id.clone()),
                                &provider_draft.base_url,
                                "https://api.example.com/v1",
                                false,
                                false,
                                cx,
                            ))
                        })
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("API key"),
                        )
                        .child(self.settings_text_box(
                            SharedString::from(format!("grant-provider-key-{index}")),
                            SettingsField::AgentProviderApiKey(grant_id.clone()),
                            &provider_draft.api_key,
                            if has_saved {
                                "Leave blank to keep saved key"
                            } else {
                                "API key from your provider dashboard"
                            },
                            true,
                            false,
                            cx,
                        ))
                        .when(is_custom, |col| {
                            col.child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("Model"),
                            )
                            .child(self.settings_text_box(
                                SharedString::from(format!("grant-provider-model-{index}")),
                                SettingsField::AgentProviderModel(grant_id.clone()),
                                &provider_draft.model,
                                "Model ID",
                                false,
                                false,
                                cx,
                            ))
                        })
                        .when(!is_custom, |col| {
                            col.child(
                                keep_pointer_focus(div().id(SharedString::from(format!(
                                    "grant-provider-model-toggle-{index}"
                                ))))
                                .cursor_pointer()
                                .tab_index(0)
                                .border_1()
                                .focus(theme::focus_ring)
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(format!(
                                    "{} Advanced: model ({})",
                                    if provider_draft.model_open {
                                        "▾"
                                    } else {
                                        "▸"
                                    },
                                    provider_draft.model
                                ))
                                .on_click(cx.listener(move |inbox, _, _, cx| {
                                    let entry = inbox
                                        .settings_pages
                                        .grant_providers
                                        .entry(model_toggle_id.clone())
                                        .or_default();
                                    entry.model_open = !entry.model_open;
                                    cx.notify();
                                })),
                            )
                            .when(provider_draft.model_open, |col| {
                                col.child(self.settings_text_box(
                                    SharedString::from(format!("grant-provider-model-{index}")),
                                    SettingsField::AgentProviderModel(grant_id.clone()),
                                    &provider_draft.model,
                                    "Model ID",
                                    false,
                                    false,
                                    cx,
                                ))
                            })
                        })
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(if has_saved {
                                    "Key saved locally, encrypted. Connection not tested by saving. Changing the endpoint requires a new key."
                                } else {
                                    "No key saved. Changing the endpoint requires a new key."
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    compact_button(
                                        SharedString::from(format!("grant-provider-save-{index}")),
                                        "Save key",
                                        ActionKind::Primary,
                                        can_save,
                                    )
                                    .on_click(cx.listener(
                                        move |inbox, _, _, cx| {
                                            if !inbox.settings_pages.busy {
                                                inbox.save_agent_provider(
                                                    save_id.clone(),
                                                    can_reply,
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                                )
                                .when(provider_draft.saved.is_some(), |row| {
                                    row.child(
                                        compact_button(
                                            SharedString::from(format!(
                                                "grant-provider-del-{index}"
                                            )),
                                            "Remove key",
                                            ActionKind::Secondary,
                                            !busy,
                                        )
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            if !inbox.settings_pages.busy {
                                                inbox.delete_agent_provider(remove_id.clone(), cx);
                                            }
                                        })),
                                    )
                                }),
                        ),
                )
            })
            .into_any_element();
        rows.push(byok_block);

        // Connect OpenCode or another agent collapsible disclosure
        let opencode_open = self.settings_pages.open_grant_opencode.contains(&grant.id);
        let opencode_manual_open = self
            .settings_pages
            .open_grant_opencode_manual
            .contains(&grant.id);
        let opencode_toggle_id = grant_id.clone();
        let manual_toggle_id = grant_id.clone();
        let reveal_id = grant_id.clone();
        let token_revealed =
            self.settings_pages.revealed_grant_token.as_deref() == Some(grant.id.as_str());
        let grant_token = grant.token.clone();
        let endpoint_owned = mcp_endpoint.to_owned();

        let opencode_block = div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                disclosure_row(
                    SharedString::from(format!("grant-opencode-toggle-{index}")),
                    "Connect OpenCode or another agent",
                    opencode_open,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    if !inbox
                        .settings_pages
                        .open_grant_opencode
                        .remove(&opencode_toggle_id)
                    {
                        inbox
                            .settings_pages
                            .open_grant_opencode
                            .insert(opencode_toggle_id.clone());
                    }
                    cx.notify();
                })),
            )
            .when(opencode_open, |box_| {
                let preview_text = opencode_config_preview(&endpoint_owned);
                let copy_cfg_token = grant_token.clone();
                let copy_cfg_endpoint = endpoint_owned.clone();
                let copy_tok = grant_token.clone();
                box_.child(
                    div()
                        .px_4()
                        .pb_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Connects OpenCode or any MCP client to this assistant and its selected permissions. Keep the credential private."),
                        )
                        .child(
                            keep_pointer_focus(div().id(SharedString::from(format!(
                                "grant-opencode-manual-toggle-{index}"
                            ))))
                            .cursor_pointer()
                            .tab_index(0)
                            .border_1()
                            .focus(theme::focus_ring)
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.ink))
                            .child(format!(
                                "{} Advanced: manual setup",
                                if opencode_manual_open { "▾" } else { "▸" }
                            ))
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                if !inbox
                                    .settings_pages
                                    .open_grant_opencode_manual
                                    .remove(&manual_toggle_id)
                                {
                                    inbox
                                        .settings_pages
                                        .open_grant_opencode_manual
                                        .insert(manual_toggle_id.clone());
                                }
                                cx.notify();
                            })),
                        )
                        .when(opencode_manual_open, |col| {
                            col.child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("Save the copied JSON to ~/.config/opencode/opencode.json (or add only mcp.emc2 to your existing mcp object). Never use a project config. Keep Emc² running, restart OpenCode, and run `opencode mcp list`."),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .p_2p5()
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .border_1()
                                    .border_color(rgb(palette.rule))
                                    .bg(rgb(palette.pane))
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.ink))
                                    .child(preview_text),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .when_some(
                                    copy_cfg_token.filter(|t| !t.is_empty()),
                                    |row, tok| {
                                        row.child(
                                            compact_button(
                                                SharedString::from(format!(
                                                    "grant-copy-opencode-{index}"
                                                )),
                                                "Copy OpenCode config",
                                                ActionKind::Secondary,
                                                true,
                                            )
                                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                                let json =
                                                    opencode_config_json(&tok, &copy_cfg_endpoint);
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    json,
                                                ));
                                                inbox.settings_pages.status = Some(
                                                    "OpenCode config copied. Keep the credential private."
                                                        .to_owned(),
                                                );
                                                cx.notify();
                                            })),
                                        )
                                    },
                                )
                                .when_some(copy_tok.filter(|t| !t.is_empty()), |row, tok| {
                                    row.child(
                                        compact_button(
                                            SharedString::from(format!("grant-copy-{index}")),
                                            "Copy token",
                                            ActionKind::Secondary,
                                            true,
                                        )
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                tok.clone(),
                                            ));
                                            inbox.settings_pages.status = Some(
                                                "Assistant token copied to clipboard.".to_owned(),
                                            );
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        compact_button(
                                            SharedString::from(format!("grant-reveal-{index}")),
                                            if token_revealed {
                                                "Hide credential"
                                            } else {
                                                "Reveal credential"
                                            },
                                            ActionKind::Ghost,
                                            true,
                                        )
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            if inbox
                                                .settings_pages
                                                .revealed_grant_token
                                                .as_deref()
                                                == Some(reveal_id.as_str())
                                            {
                                                inbox.settings_pages.revealed_grant_token = None;
                                            } else {
                                                inbox.settings_pages.revealed_grant_token =
                                                    Some(reveal_id.clone());
                                            }
                                            cx.notify();
                                        })),
                                    )
                                }),
                        )
                        .when(token_revealed, |col| {
                            col.when_some(
                                grant.token.clone().filter(|t| !t.is_empty()),
                                |col, tok| {
                                    let shown = if self.settings.privacy {
                                        "Hidden in privacy mode".to_owned()
                                    } else {
                                        tok
                                    };
                                    col.child(
                                        div()
                                            .w_full()
                                            .px_3()
                                            .py_1p5()
                                            .rounded(px(theme::CONTROL_RADIUS))
                                            .border_1()
                                            .border_color(rgb(palette.rule))
                                            .bg(rgb(palette.pane))
                                            .text_size(px(theme::PREVIEW_SIZE))
                                            .text_color(rgb(palette.muted))
                                            .child(shown),
                                    )
                                },
                            )
                        }),
                )
            })
            .into_any_element();
        rows.push(opencode_block);

        settings_card(rows)
    }

    pub(crate) fn agents_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let mcp = self.settings_pages.mcp.clone().unwrap_or_default();
        let mcp_enabled = mcp.enabled;
        let mcp_send = mcp.allow_sending;
        let endpoint = mcp
            .endpoint
            .clone()
            .unwrap_or_else(|| DEFAULT_OPENCODE_ENDPOINT.to_owned());
        let token = mcp.token.clone();

        // 1. Your assistants heading + Refresh
        let assistants_header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(section_heading("Your assistants"))
            .child(
                compact_button("agents-refresh", "Refresh", ActionKind::Ghost, !busy).on_click(
                    cx.listener(|inbox, _, _, cx| {
                        inbox.fetch_agent_grants(cx);
                        inbox.fetch_mcp_settings(cx);
                    }),
                ),
            );

        let assistant_cards: Vec<AnyElement> = match &self.settings_pages.grants {
            None if self.settings_pages.grants_loading => {
                vec![
                    settings_card(vec![setting_row("Loading assistants…", None, div())])
                        .into_any_element(),
                ]
            }
            None => vec![
                settings_card(vec![setting_row(
                    "No assistants yet",
                    Some("Add an assistant below to connect an API key or MCP agent.".into()),
                    div(),
                )])
                .into_any_element(),
            ],
            Some(grants) if grants.is_empty() => vec![
                settings_card(vec![setting_row(
                    "No assistants yet",
                    Some("Add an assistant below to connect an API key or MCP agent.".into()),
                    div(),
                )])
                .into_any_element(),
            ],
            Some(grants) => grants
                .iter()
                .enumerate()
                .map(|(index, grant)| {
                    self.render_grant_card(index, grant, &endpoint, cx)
                        .into_any_element()
                })
                .collect(),
        };

        // 2. Collapsible Add an assistant card
        let accounts = self.rail_accounts();
        let add_open = self.settings_pages.add_agent_open;
        let add_tools_open = self.settings_pages.add_agent_tools_open;
        let mut add_rows: Vec<AnyElement> = vec![
            disclosure_row("add-agent-toggle", "Add an assistant", add_open)
                .text_color(rgb(palette.accent))
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.settings_pages.add_agent_open = !inbox.settings_pages.add_agent_open;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        if add_open {
            add_rows.push(
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child("Choose a job and its accounts"),
                    )
                    .child(div().flex().flex_wrap().gap_1p5().children(
                        AGENT_PRESETS.iter().enumerate().map(
                            |(p_idx, (title, _desc, default_name, tools))| {
                                let preset_name = (*default_name).to_owned();
                                let preset_tools: BTreeSet<String> =
                                    tools.iter().map(|t| (*t).to_owned()).collect();
                                compact_button(
                                    SharedString::from(format!("agent-preset-{p_idx}")),
                                    *title,
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(
                                    move |inbox, _, _, cx| {
                                        inbox.settings_pages.new_agent_name = preset_name.clone();
                                        inbox.settings_pages.new_agent_tools = preset_tools.clone();
                                        cx.notify();
                                    },
                                ))
                            },
                        ),
                    ))
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Agent name"),
                    )
                    .child(self.settings_text_box(
                        "new-agent-name-input",
                        SettingsField::AgentName,
                        &self.settings_pages.new_agent_name,
                        "New assistant name…",
                        false,
                        false,
                        cx,
                    ))
                    .when(accounts.len() > 1, |box_| {
                        box_.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_size(px(theme::PREVIEW_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child("Allowed accounts"),
                                )
                                .child(div().flex().flex_wrap().gap_1p5().children(
                                    accounts.iter().enumerate().map(|(index, account)| {
                                        let account_id = account.id.clone();
                                        let active = self
                                            .settings_pages
                                            .new_agent_accounts
                                            .contains(&account.id);
                                        let label = self.account_label(index, account);
                                        toggle_chip(
                                            SharedString::from(format!("agent-account-{index}")),
                                            label,
                                            active,
                                        )
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            if !inbox
                                                .settings_pages
                                                .new_agent_accounts
                                                .remove(&account_id)
                                            {
                                                inbox
                                                    .settings_pages
                                                    .new_agent_accounts
                                                    .insert(account_id.clone());
                                            }
                                            cx.notify();
                                        }))
                                    }),
                                )),
                        )
                    })
                    .child(
                        keep_pointer_focus(div().id("add-agent-tools-toggle"))
                            .cursor_pointer()
                            .tab_index(0)
                            .border_1()
                            .focus(theme::focus_ring)
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.ink))
                            .child(format!(
                                "{} Advanced: allowed tools ({})",
                                if add_tools_open { "▾" } else { "▸" },
                                self.settings_pages.new_agent_tools.len()
                            ))
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                inbox.settings_pages.add_agent_tools_open =
                                    !inbox.settings_pages.add_agent_tools_open;
                                cx.notify();
                            })),
                    )
                    .when(add_tools_open, |box_| {
                        box_.child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Immediate creation is off by default. Select each creation permission only if this agent may save local work without asking again."),
                        )
                        .child(div().flex().flex_wrap().gap_1p5().children(
                            AGENT_TOOLS.iter().enumerate().map(|(t_idx, (tool_id, label))| {
                                let tid = (*tool_id).to_owned();
                                let active =
                                    self.settings_pages.new_agent_tools.contains(*tool_id);
                                toggle_chip(
                                    SharedString::from(format!("new-agent-tool-{t_idx}")),
                                    *label,
                                    active,
                                )
                                .on_click(cx.listener(move |inbox, _, _, cx| {
                                    if !inbox.settings_pages.new_agent_tools.remove(&tid) {
                                        inbox.settings_pages.new_agent_tools.insert(tid.clone());
                                    }
                                    cx.notify();
                                }))
                            }),
                        ))
                    })
                    .child(
                        div().flex().items_center().child(
                            compact_button(
                                "create-agent-btn",
                                "Add assistant",
                                ActionKind::Primary,
                                !busy && !self.settings_pages.new_agent_tools.is_empty(),
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                if !inbox.settings_pages.busy {
                                    inbox.create_agent_grant(cx);
                                }
                            })),
                        ),
                    )
                    .into_any_element(),
            );
        }

        // 3. Collapsible Connection controls (MCP)
        let mcp_open = self.settings_pages.mcp_open;
        let mut mcp_rows: Vec<AnyElement> = vec![
            disclosure_row("mcp-controls-toggle", "Connection controls", mcp_open)
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.settings_pages.mcp_open = !inbox.settings_pages.mcp_open;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        if mcp_open {
            mcp_rows.push(
                div()
                    .w_full()
                    .px_4()
                    .py_2p5()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .text_color(rgb(palette.muted))
                    .child("Enable the local connection for external agents. Choose each assistant's accounts and permissions above. Mail changes need your review. Agents never send; approved replies open in Drafts.")
                    .into_any_element(),
            );
            mcp_rows.push(setting_row(
                "Enable MCP",
                Some("Allow local AI tools to read and organize mail over loopback HTTP.".into()),
                switch("settings-mcp-enabled", mcp_enabled).on_click(cx.listener(
                    move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            inbox.update_mcp_settings(Some(!mcp_enabled), None, false, cx);
                        }
                    },
                )),
            ));
            mcp_rows.push(setting_row(
                "Allow sending via MCP",
                Some("Keep off so assistants can only prepare drafts for your review.".into()),
                switch("settings-mcp-send", mcp_send).on_click(cx.listener(
                    move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            inbox.update_mcp_settings(None, Some(!mcp_send), false, cx);
                        }
                    },
                )),
            ));
            mcp_rows.push(setting_row(
                "MCP endpoint",
                Some(SharedString::from(endpoint.clone())),
                compact_button(
                    "mcp-copy-endpoint",
                    "Copy",
                    ActionKind::Secondary,
                    mcp.endpoint.is_some(),
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    if let Some(ep) = inbox
                        .settings_pages
                        .mcp
                        .as_ref()
                        .and_then(|m| m.endpoint.clone())
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(ep));
                        inbox.settings_pages.status =
                            Some("MCP endpoint copied to clipboard.".to_owned());
                        cx.notify();
                    }
                })),
            ));
            let token_detail = match &token {
                Some(tok) if !tok.is_empty() => {
                    format!("{}…", tok.chars().take(8).collect::<String>())
                }
                _ => "Not generated yet".to_owned(),
            };
            mcp_rows.push(setting_row(
                "Legacy token (no account access)",
                Some(SharedString::from(token_detail)),
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when_some(token.filter(|t| !t.is_empty()), |row, tok| {
                        row.child(
                            compact_button("mcp-copy-token", "Copy", ActionKind::Secondary, true)
                                .on_click(cx.listener(move |inbox, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(tok.clone()));
                                    inbox.settings_pages.status =
                                        Some("MCP token copied to clipboard.".to_owned());
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        compact_button(
                            "mcp-regen-token",
                            "Regenerate",
                            ActionKind::Secondary,
                            !busy,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.update_mcp_settings(None, None, true, cx);
                            }
                        })),
                    ),
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(assistants_header)
            .children(assistant_cards)
            .child(settings_card(add_rows))
            .child(settings_card(mcp_rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_summary_groups_tools_like_electron() {
        let tools = vec![
            "list_emails".to_owned(),
            "read_email".to_owned(),
            "track_commitment".to_owned(),
        ];
        assert_eq!(
            capability_summary(&tools),
            "Read cached data · Track work without review"
        );
        assert!(!grant_can_reply(&tools));

        let reply_tools = vec!["read_email".to_owned(), "propose_draft".to_owned()];
        assert!(grant_can_reply(&reply_tools));
        assert_eq!(
            capability_summary(&reply_tools),
            "Read cached data · Reply drafts for review"
        );
    }

    #[test]
    fn opencode_config_preview_masks_credential_and_uses_endpoint() {
        let preview = opencode_config_preview("http://127.0.0.1:32145/mcp");
        assert!(preview.contains("https://opencode.ai/config.json"));
        assert!(preview.contains("Bearer YOUR_GRANT_CREDENTIAL"));
        assert!(preview.contains("http://127.0.0.1:32145/mcp"));

        let real = opencode_config_json("abc123", "");
        assert!(real.contains("Bearer abc123"));
        assert!(real.contains(DEFAULT_OPENCODE_ENDPOINT));
    }

    #[test]
    fn daily_limit_clamps_to_backend_bounds() {
        assert_eq!(parse_daily_limit("20"), 20);
        assert_eq!(parse_daily_limit("0"), 1);
        assert_eq!(parse_daily_limit("999"), 200);
        assert_eq!(parse_daily_limit("not-a-number"), 20);
    }

    #[test]
    fn provider_defaults_and_presets_cover_all_expected_entries() {
        assert_eq!(AGENT_TOOLS.len(), 15);
        assert_eq!(AGENT_PROVIDERS.len(), 8);
        assert_eq!(AGENT_PRESETS.len(), 3);
        assert_eq!(
            provider_defaults("openai"),
            ("https://api.openai.com/v1", "gpt-4.1-mini")
        );
        assert_eq!(provider_defaults("custom"), ("", ""));
        assert_eq!(tool_label("propose_draft"), "Propose a reply draft");
    }
}
