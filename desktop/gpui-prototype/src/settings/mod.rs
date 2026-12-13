//! Native GPUI Settings editors backed by the Rust mail service.

mod accounts;
mod agents;
mod appearance;
mod backup;
mod compose;
mod connections;
mod inbox;
mod interaction;
mod logos;
mod notifications;
mod phone;
mod privacy;
mod reminders;
mod sorting;
mod theme_editor;

use std::collections::{BTreeMap, BTreeSet};

pub(crate) use accounts::AccountRename;

use emc2_gpui_prototype::{
    custom_themes::{MAX_THEME_FILE_BYTES, MAX_THEME_NAME_LEN, PaletteField},
    interaction::InteractionAction,
    mail::{
        AgentAutomationSettings, AgentGrant, AgentProviderSettings, AutoLabel, AutoLabelDefinition,
        AutoLabelMatch, AutoLabelPreview, BackupPreview, HistoryProgress, LogoSyncResult,
        McpSettings, PhoneAccessStatus, SavedView,
    },
    settings_sections::Section,
};
use gpui::{AnyElement, Context, Div, ElementId, FontWeight, KeyDownEvent, SharedString, div, prelude::*, px, rgb};

use crate::{
    Inbox, theme,
    ui::{
        ActionKind, card as settings_card, compact_button, feedback_banner, keep_pointer_focus,
        section_heading, segment_tab, segmented_group, setting_row, status_pill, switch,
        toggle_chip,
    },
};

const RULE_OTHER_TABS: [(&str, &str); 5] = [
    ("promotions", "Promotions"),
    ("newsletters", "Newsletters"),
    ("updates", "Updates"),
    ("social", "Social"),
    ("transactions", "Transactions"),
];

const AUTO_LABEL_TABS: [(&str, &str); 5] = [
    ("primary", "Primary"),
    ("transactions", "Transactions"),
    ("updates", "Updates"),
    ("promotions", "Promotions"),
    ("social", "Social"),
];

const JEV_PROVIDERS: [(&str, &str, &str); 3] = [
    ("typesafe", "TypeSafe", "Key from console.typesafe.ai"),
    ("vercel", "Vercel AI Gateway", "Key from Vercel AI Gateway"),
    ("openrouter", "OpenRouter", "Key from openrouter.ai"),
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum SettingsField {
    SectionFilter,
    Signature(String),
    TemplateName,
    TemplateSubject,
    TemplateBody,
    SavedViewRename,
    RuleSender,
    RuleInstruction,
    AutoLabelName,
    AutoLabelQuery,
    AutoLabelPrompt,
    AutoLabelExcept,
    ReminderDefaultTime,
    AgentName,
    AccountName,
    AgentProviderBaseUrl(String),
    AgentProviderModel(String),
    AgentProviderApiKey(String),
    AgentAutoInstruction(String),
    AgentAutoDailyLimit(String),
    BackupPassphrase,
    BackupConfirmPassphrase,
    GoogleClientId,
    GoogleClientSecret,
    MicrosoftClientId,
    MicrosoftClientSecret,
    MicrosoftTenantId,
    JevApiKey,
    CustomThemeName,
    CustomThemeColor(PaletteField),
    ImportThemeJson,
    QuietStart,
    QuietEnd,
    QuietTimeZone,
    NotificationSender,
    NotificationConversation,
    PrivacyHiddenInput,
    PrivacyVisibleInput,
}

impl SettingsField {
    fn multiline(&self) -> bool {
        matches!(
            self,
            Self::Signature(_)
                | Self::TemplateBody
                | Self::ImportThemeJson
                | Self::AutoLabelPrompt
                | Self::AgentAutoInstruction(_)
        )
    }

    fn max_chars(&self) -> usize {
        match self {
            Self::ImportThemeJson => MAX_THEME_FILE_BYTES,
            Self::TemplateBody => 50_000,
            Self::Signature(_) => 10_000,
            Self::AgentProviderApiKey(_) => 4_096,
            Self::GoogleClientId
            | Self::GoogleClientSecret
            | Self::MicrosoftClientId
            | Self::MicrosoftClientSecret
            | Self::MicrosoftTenantId
            | Self::JevApiKey
            | Self::AgentProviderBaseUrl(_)
            | Self::AgentAutoInstruction(_) => 2_000,
            Self::BackupPassphrase | Self::BackupConfirmPassphrase => 1_024,
            Self::AutoLabelPrompt => 1_000,
            Self::TemplateSubject => 998,
            Self::QuietStart | Self::QuietEnd => 5,
            Self::QuietTimeZone => 100,
            Self::NotificationSender => 254,
            Self::NotificationConversation => 200,
            Self::RuleInstruction | Self::AutoLabelQuery | Self::AutoLabelExcept => 500,
            Self::RuleSender => 320,
            Self::PrivacyHiddenInput | Self::PrivacyVisibleInput => {
                emc2_gpui_prototype::privacy::PRIVACY_WORD_LENGTH_MAX
            }
            Self::AgentProviderModel(_) => 200,
            Self::AgentName => 100,
            Self::TemplateName | Self::SavedViewRename | Self::AccountName | Self::SectionFilter => {
                80
            }
            Self::CustomThemeName => MAX_THEME_NAME_LEN,
            Self::CustomThemeColor(_) => 7,
            Self::AutoLabelName => 60,
            Self::ReminderDefaultTime => 5,
            Self::AgentAutoDailyLimit(_) => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct GrantEditDraft {
    pub id: String,
    pub account_ids: BTreeSet<String>,
    pub tools: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct AgentProviderDraft {
    pub loading: bool,
    pub loaded: bool,
    pub saved: Option<AgentProviderSettings>,
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub model_open: bool,
}

impl Default for AgentProviderDraft {
    fn default() -> Self {
        Self {
            loading: false,
            loaded: false,
            saved: None,
            provider: "openai".to_owned(),
            base_url: "https://api.openai.com/v1".to_owned(),
            model: "gpt-4.1-mini".to_owned(),
            api_key: String::new(),
            model_open: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AgentAutomationDraft {
    pub loading: bool,
    pub loaded: bool,
    pub saved: Option<AgentAutomationSettings>,
    pub scope: String,
    pub instruction: String,
    pub daily_limit: String,
}

impl Default for AgentAutomationDraft {
    fn default() -> Self {
        Self {
            loading: false,
            loaded: false,
            saved: None,
            scope: "important".to_owned(),
            instruction: String::new(),
            daily_limit: "20".to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
enum ComposeSaveKind {
    UndoDelay,
    Signature(String),
    Template,
    DeleteTemplate(String),
}

#[derive(Clone, Debug)]
pub(crate) struct TemplateDraft {
    pub id: Option<String>,
    pub name: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub(crate) struct SavedViewRename {
    pub id: String,
    pub revision: u64,
    pub name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct RuleDraft {
    pub account_id: Option<String>,
    pub sender: String,
    pub instruction: String,
    pub important: bool,
    pub tab: &'static str,
    pub relevance: u8,
    pub apply_existing: bool,
}

impl Default for RuleDraft {
    fn default() -> Self {
        Self {
            account_id: None,
            sender: String::new(),
            instruction: String::new(),
            important: true,
            tab: "promotions",
            relevance: 2,
            apply_existing: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AutoLabelEditor {
    pub definition: AutoLabelDefinition,
    pub previous: Option<(String, String)>,
    pub preview: Option<AutoLabelPreview>,
    pub apply_preview: bool,
}

impl AutoLabelEditor {
    pub fn new_for_account(account_id: String) -> Self {
        Self {
            definition: AutoLabelDefinition {
                account_id,
                name: String::new(),
                match_rule: AutoLabelMatch::Filter {
                    query: String::new(),
                },
                tab: None,
                except: None,
            },
            previous: None,
            preview: None,
            apply_preview: false,
        }
    }

    pub fn from_existing(label: &AutoLabel) -> Self {
        Self {
            definition: label.definition(),
            previous: Some((label.id.clone(), label.revision.clone())),
            preview: None,
            apply_preview: false,
        }
    }

    pub fn clear_preview(&mut self) {
        self.preview = None;
        self.apply_preview = false;
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum ShortcutCapture {
    Single(InteractionAction),
    Sequence {
        action: InteractionAction,
        first: Option<String>,
    },
}

pub(crate) struct SettingsState {
    pub active_field: Option<SettingsField>,
    pub shortcut_capture: Option<ShortcutCapture>,
    pub interaction_help_mail_gestures: bool,
    pub interaction_help_sequences: bool,
    pub interaction_help_fixed: bool,
    pub busy: bool,
    pub status: Option<String>,
    pub error: Option<String>,
    // Settings navigation history
    pub history: Vec<Section>,
    pub history_index: usize,
    // Settings rail filter
    pub section_filter: String,
    // Accounts
    pub renaming_account: Option<AccountRename>,
    pub confirm_disconnect: Option<String>,
    pub history_imports: BTreeMap<String, Vec<HistoryProgress>>,
    pub history_loading: BTreeSet<String>,
    pub history_pending: BTreeSet<(String, String)>,
    // Templates & signatures
    pub signature_drafts: BTreeMap<String, String>,
    pub editing_template: Option<TemplateDraft>,
    // Inbox saved views
    pub saved_views: Option<Vec<SavedView>>,
    pub saved_views_loading: bool,
    pub saved_views_error: bool,
    pub renaming_view: Option<SavedViewRename>,
    // Sorting rules & Auto Labels
    pub rule_draft: RuleDraft,
    pub sorting_details_open: bool,
    pub auto_label_editor: Option<AutoLabelEditor>,
    // Follow-up reminders
    pub reminder_time_draft: String,
    pub reminder_weekdays_draft: bool,
    pub reminder_prefs_seeded: bool,
    // Sender logos
    pub logo_sync: Option<LogoSyncResult>,
    pub logos_about_open: bool,
    // AI & agents
    pub mcp: Option<McpSettings>,
    pub mcp_loading: bool,
    pub mcp_open: bool,
    pub mcp_open_seeded: bool,
    pub grants: Option<Vec<AgentGrant>>,
    pub grants_loading: bool,
    pub add_agent_open: bool,
    pub add_agent_open_seeded: bool,
    pub add_agent_tools_open: bool,
    pub new_agent_name: String,
    pub new_agent_accounts: BTreeSet<String>,
    pub new_agent_tools: BTreeSet<String>,
    pub confirm_remove_grant: Option<String>,
    pub open_grant_permissions: BTreeSet<String>,
    pub editing_grant: Option<GrantEditDraft>,
    pub open_grant_providers: BTreeSet<String>,
    pub grant_providers: BTreeMap<String, AgentProviderDraft>,
    pub grant_automations: BTreeMap<String, AgentAutomationDraft>,
    pub open_grant_automation_options: BTreeSet<String>,
    pub open_grant_opencode: BTreeSet<String>,
    pub open_grant_opencode_manual: BTreeSet<String>,
    pub revealed_grant_token: Option<String>,
    // Encrypted workspace backup
    pub backup_passphrase: String,
    pub backup_confirm_passphrase: String,
    pub backup_file: Option<String>,
    pub backup_file_name: Option<String>,
    pub backup_preview: Option<BackupPreview>,
    pub backup_busy: bool,
    pub backup_status: Option<String>,
    pub backup_error: Option<String>,
    // Google & connections
    pub google_setup_open: bool,
    pub microsoft_setup_open: bool,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub microsoft_client_id: String,
    pub microsoft_client_secret: String,
    pub microsoft_tenant_id: String,
    pub jev_provider: Option<String>,
    pub jev_provider_menu_open: bool,
    pub jev_api_key: String,
    // Phone access
    pub phone_access: Option<PhoneAccessStatus>,
    pub phone_loading: bool,
    pub phone_help_open: bool,
    // Custom theme editor / import / delete dialog
    pub theme_dialog: Option<theme_editor::ThemeDialog>,
    // Notifications
    pub notifications: notifications::NotificationSettings,
    // Privacy word lists
    pub privacy_hidden_input: String,
    pub privacy_visible_input: String,
}

impl SettingsState {
    pub(crate) fn new() -> Self {
        Self {
            active_field: None,
            shortcut_capture: None,
            interaction_help_mail_gestures: false,
            interaction_help_sequences: false,
            interaction_help_fixed: false,
            busy: false,
            status: None,
            error: None,
            history: vec![Section::Accounts],
            history_index: 0,
            section_filter: String::new(),
            renaming_account: None,
            confirm_disconnect: None,
            history_imports: BTreeMap::new(),
            history_loading: BTreeSet::new(),
            history_pending: BTreeSet::new(),
            signature_drafts: BTreeMap::new(),
            editing_template: None,
            saved_views: None,
            saved_views_loading: false,
            saved_views_error: false,
            renaming_view: None,
            rule_draft: RuleDraft::default(),
            sorting_details_open: false,
            auto_label_editor: None,
            reminder_time_draft: "09:00".to_owned(),
            reminder_weekdays_draft: false,
            reminder_prefs_seeded: false,
            logo_sync: None,
            logos_about_open: false,
            mcp: None,
            mcp_loading: false,
            mcp_open: false,
            mcp_open_seeded: false,
            grants: None,
            grants_loading: false,
            add_agent_open: false,
            add_agent_open_seeded: false,
            add_agent_tools_open: false,
            new_agent_name: String::new(),
            new_agent_accounts: BTreeSet::new(),
            new_agent_tools: agents::default_agent_tools(),
            confirm_remove_grant: None,
            open_grant_permissions: BTreeSet::new(),
            editing_grant: None,
            open_grant_providers: BTreeSet::new(),
            grant_providers: BTreeMap::new(),
            grant_automations: BTreeMap::new(),
            open_grant_automation_options: BTreeSet::new(),
            open_grant_opencode: BTreeSet::new(),
            open_grant_opencode_manual: BTreeSet::new(),
            revealed_grant_token: None,
            backup_passphrase: String::new(),
            backup_confirm_passphrase: String::new(),
            backup_file: None,
            backup_file_name: None,
            backup_preview: None,
            backup_busy: false,
            backup_status: None,
            backup_error: None,
            google_setup_open: false,
            microsoft_setup_open: false,
            google_client_id: String::new(),
            google_client_secret: String::new(),
            microsoft_client_id: String::new(),
            microsoft_client_secret: String::new(),
            microsoft_tenant_id: String::new(),
            jev_provider: None,
            jev_provider_menu_open: false,
            jev_api_key: String::new(),
            phone_access: None,
            phone_loading: false,
            phone_help_open: false,
            theme_dialog: None,
            notifications: notifications::NotificationSettings::default(),
            privacy_hidden_input: String::new(),
            privacy_visible_input: String::new(),
        }
    }

    pub(crate) fn clear_feedback(&mut self) {
        self.status = None;
        self.error = None;
        self.active_field = None;
        self.jev_provider_menu_open = false;
        self.shortcut_capture = None;
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.history_index > 0
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }
}

fn mask_secret(value: &str) -> String {
    let count = value.chars().count();
    if count == 0 {
        String::new()
    } else {
        "•".repeat(count.min(24))
    }
}

pub(super) fn disclosure_header(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    open: bool,
    trailing: Option<AnyElement>,
) -> gpui::Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .w_full()
        .min_h(px(44.))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .cursor_pointer()
        .tab_index(0)
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(theme::focus_ring)
        .hover(move |row| row.bg(rgb(palette.control_hover)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(palette.muted))
                .child(theme::icon(if open { "chevron" } else { "chevron-right" }))
                .child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(title.into()),
                ),
        )
        .when_some(trailing, |row, trailing| row.child(trailing))
}

pub(super) fn help_disclosure_toggle(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    open: bool,
) -> gpui::Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .px_1()
        .py_1()
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .tab_index(0)
        .focus(theme::focus_ring)
        .text_color(rgb(palette.muted))
        .hover(move |row| row.text_color(rgb(palette.ink)))
        .child(theme::icon(if open { "chevron" } else { "chevron-right" }))
        .child(
            div()
                .text_size(px(theme::LABEL_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette.ink))
                .child(title.into()),
        )
}

impl Inbox {
    pub(crate) fn select_settings_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.settings_pages.history.get(self.settings_pages.history_index) != Some(&section) {
            self.settings_pages
                .history
                .truncate(self.settings_pages.history_index + 1);
            self.settings_pages.history.push(section);
            self.settings_pages.history_index = self.settings_pages.history.len() - 1;
        }
        if section != Section::Appearance {
            self.close_theme_dialog(cx);
        }
        self.settings_page = Some(section);
        self.settings_pages.clear_feedback();
        self.load_settings_section(section, cx);
        cx.notify();
    }

    pub(crate) fn settings_go_back(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.can_go_back() {
            self.settings_pages.history_index -= 1;
            let section = self.settings_pages.history[self.settings_pages.history_index];
            if section != Section::Appearance {
                self.close_theme_dialog(cx);
            }
            self.settings_page = Some(section);
            self.settings_pages.clear_feedback();
            self.load_settings_section(section, cx);
            cx.notify();
        }
    }

    pub(crate) fn settings_go_forward(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.can_go_forward() {
            self.settings_pages.history_index += 1;
            let section = self.settings_pages.history[self.settings_pages.history_index];
            if section != Section::Appearance {
                self.close_theme_dialog(cx);
            }
            self.settings_page = Some(section);
            self.settings_pages.clear_feedback();
            self.load_settings_section(section, cx);
            cx.notify();
        }
    }

    pub(crate) fn load_settings_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if !self.preview {
            return;
        }
        match section {
            Section::Accounts => {
                self.fetch_history_imports(cx);
            }
            Section::Templates => {
                if let Some(snapshot) = &self.snapshot {
                    for account in &snapshot.accounts {
                        self.settings_pages
                            .signature_drafts
                            .entry(account.id.clone())
                            .or_insert_with(|| {
                                snapshot
                                    .compose_preferences
                                    .signatures
                                    .get(&account.id)
                                    .cloned()
                                    .unwrap_or_default()
                            });
                    }
                }
            }
            Section::Inbox => {
                self.fetch_saved_views(cx);
            }
            Section::Reminders => {
                if let Some(snapshot) = &self.snapshot
                    && !self.settings_pages.reminder_prefs_seeded
                {
                    self.settings_pages.reminder_time_draft =
                        snapshot.reply_reminder_preferences.time.clone();
                    self.settings_pages.reminder_weekdays_draft =
                        snapshot.reply_reminder_preferences.weekdays_only;
                    self.settings_pages.reminder_prefs_seeded = true;
                }
            }
            Section::Agents => {
                self.fetch_mcp_settings(cx);
                self.fetch_agent_grants(cx);
            }
            Section::Connections => {}
            Section::PhoneAccess => {
                self.fetch_phone_access(cx);
            }
            Section::Notifications => {
                self.load_notification_settings(cx);
            }
            _ => {}
        }
    }

    pub(crate) fn settings_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if self.settings_page.is_none() {
            return false;
        }
        if self.settings_page == Some(Section::Interaction)
            && self.settings_pages.shortcut_capture.is_some()
        {
            return self.handle_shortcut_capture(event, cx);
        }
        let Some(field) = self.settings_pages.active_field.clone() else {
            return false;
        };
        let key = &event.keystroke;
        if key.key == "escape" {
            self.settings_pages.active_field = None;
            cx.stop_propagation();
            cx.notify();
            return true;
        }
        if key.key == "tab" {
            self.settings_pages.active_field = None;
            cx.notify();
            return false;
        }
        let multiline = field.multiline();
        let max_chars = field.max_chars();
        let Some(target) = self.settings_field_mut(&field) else {
            return false;
        };
        let mut text_changed = false;
        if key.key == "backspace" {
            text_changed = target.pop().is_some();
        } else if key.key == "enter" {
            if multiline && target.chars().count() < max_chars {
                target.push('\n');
                text_changed = true;
            } else if field == SettingsField::PrivacyHiddenInput {
                self.submit_privacy_hidden(cx);
                cx.stop_propagation();
                return true;
            } else if field == SettingsField::PrivacyVisibleInput {
                self.submit_privacy_visible(cx);
                cx.stop_propagation();
                return true;
            } else {
                self.settings_pages.active_field = None;
            }
        } else if key.modifiers.secondary() && key.key == "a" {
            text_changed = !target.is_empty();
            target.clear();
        } else if key.modifiers.secondary() && key.key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let before = target.len();
                let remaining = max_chars.saturating_sub(target.chars().count());
                target.extend(
                    text.chars()
                        .filter(|c| !c.is_control() || (multiline && *c == '\n'))
                        .take(remaining),
                );
                text_changed = target.len() != before;
            }
        } else if !key.modifiers.control && !key.modifiers.platform && !key.modifiers.alt {
            if let Some(text) = &key.key_char {
                let before = target.len();
                let remaining = max_chars.saturating_sub(target.chars().count());
                target.extend(
                    text.chars()
                        .filter(|c| !c.is_control() || (multiline && *c == '\n'))
                        .take(remaining),
                );
                text_changed = target.len() != before;
            }
        } else {
            return false;
        }
        if text_changed
            && let SettingsField::CustomThemeColor(palette_field) = field
        {
            self.on_custom_theme_color_changed(palette_field, cx);
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    fn settings_field_mut(&mut self, field: &SettingsField) -> Option<&mut String> {
        match field {
            SettingsField::SectionFilter => Some(&mut self.settings_pages.section_filter),
            SettingsField::Signature(account_id) => Some(
                self.settings_pages
                    .signature_drafts
                    .entry(account_id.clone())
                    .or_default(),
            ),
            SettingsField::TemplateName => self
                .settings_pages
                .editing_template
                .as_mut()
                .map(|t| &mut t.name),
            SettingsField::TemplateSubject => self
                .settings_pages
                .editing_template
                .as_mut()
                .map(|t| &mut t.subject),
            SettingsField::TemplateBody => self
                .settings_pages
                .editing_template
                .as_mut()
                .map(|t| &mut t.body),
            SettingsField::SavedViewRename => self
                .settings_pages
                .renaming_view
                .as_mut()
                .map(|v| &mut v.name),
            SettingsField::RuleSender => Some(&mut self.settings_pages.rule_draft.sender),
            SettingsField::RuleInstruction => Some(&mut self.settings_pages.rule_draft.instruction),
            SettingsField::AccountName => self
                .settings_pages
                .renaming_account
                .as_mut()
                .map(|rename| &mut rename.name),
            SettingsField::AutoLabelName => {
                let editor = self.settings_pages.auto_label_editor.as_mut()?;
                editor.clear_preview();
                Some(&mut editor.definition.name)
            }
            SettingsField::AutoLabelQuery => {
                let editor = self.settings_pages.auto_label_editor.as_mut()?;
                editor.clear_preview();
                match &mut editor.definition.match_rule {
                    AutoLabelMatch::Filter { query } => Some(query),
                    AutoLabelMatch::Ai { .. } => None,
                }
            }
            SettingsField::AutoLabelPrompt => {
                let editor = self.settings_pages.auto_label_editor.as_mut()?;
                editor.clear_preview();
                match &mut editor.definition.match_rule {
                    AutoLabelMatch::Ai { prompt } => Some(prompt),
                    AutoLabelMatch::Filter { .. } => None,
                }
            }
            SettingsField::AutoLabelExcept => {
                let editor = self.settings_pages.auto_label_editor.as_mut()?;
                editor.clear_preview();
                Some(editor.definition.except.get_or_insert_with(String::new))
            }
            SettingsField::ReminderDefaultTime => {
                Some(&mut self.settings_pages.reminder_time_draft)
            }
            SettingsField::AgentName => Some(&mut self.settings_pages.new_agent_name),
            SettingsField::AgentProviderBaseUrl(id) => Some(
                &mut self
                    .settings_pages
                    .grant_providers
                    .entry(id.clone())
                    .or_default()
                    .base_url,
            ),
            SettingsField::AgentProviderModel(id) => Some(
                &mut self
                    .settings_pages
                    .grant_providers
                    .entry(id.clone())
                    .or_default()
                    .model,
            ),
            SettingsField::AgentProviderApiKey(id) => Some(
                &mut self
                    .settings_pages
                    .grant_providers
                    .entry(id.clone())
                    .or_default()
                    .api_key,
            ),
            SettingsField::AgentAutoInstruction(id) => Some(
                &mut self
                    .settings_pages
                    .grant_automations
                    .entry(id.clone())
                    .or_default()
                    .instruction,
            ),
            SettingsField::AgentAutoDailyLimit(id) => Some(
                &mut self
                    .settings_pages
                    .grant_automations
                    .entry(id.clone())
                    .or_default()
                    .daily_limit,
            ),
            SettingsField::BackupPassphrase => Some(&mut self.settings_pages.backup_passphrase),
            SettingsField::BackupConfirmPassphrase => {
                Some(&mut self.settings_pages.backup_confirm_passphrase)
            }
            SettingsField::GoogleClientId => Some(&mut self.settings_pages.google_client_id),
            SettingsField::GoogleClientSecret => {
                Some(&mut self.settings_pages.google_client_secret)
            }
            SettingsField::MicrosoftClientId => Some(&mut self.settings_pages.microsoft_client_id),
            SettingsField::MicrosoftClientSecret => {
                Some(&mut self.settings_pages.microsoft_client_secret)
            }
            SettingsField::MicrosoftTenantId => Some(&mut self.settings_pages.microsoft_tenant_id),
            SettingsField::JevApiKey => Some(&mut self.settings_pages.jev_api_key),
            SettingsField::CustomThemeName => match &mut self.settings_pages.theme_dialog {
                Some(theme_editor::ThemeDialog::Editor(editor)) => Some(&mut editor.theme.name),
                _ => None,
            },
            SettingsField::CustomThemeColor(palette_field) => {
                match &mut self.settings_pages.theme_dialog {
                    Some(theme_editor::ThemeDialog::Editor(editor)) => {
                        Some(editor.color_input_mut(*palette_field))
                    }
                    _ => None,
                }
            }
            SettingsField::ImportThemeJson => match &mut self.settings_pages.theme_dialog {
                Some(theme_editor::ThemeDialog::Import(import)) => Some(&mut import.json),
                _ => None,
            },
            SettingsField::QuietStart => Some(&mut self.settings_pages.notifications.quiet_start),
            SettingsField::QuietEnd => Some(&mut self.settings_pages.notifications.quiet_end),
            SettingsField::QuietTimeZone => Some(&mut self.settings_pages.notifications.quiet_zone),
            SettingsField::NotificationSender => {
                Some(&mut self.settings_pages.notifications.sender)
            }
            SettingsField::NotificationConversation => {
                Some(&mut self.settings_pages.notifications.conversation)
            }
            SettingsField::PrivacyHiddenInput => {
                Some(&mut self.settings_pages.privacy_hidden_input)
            }
            SettingsField::PrivacyVisibleInput => {
                Some(&mut self.settings_pages.privacy_visible_input)
            }
        }
    }

    pub(crate) fn settings_text_box(
        &self,
        id: impl Into<ElementId>,
        field: SettingsField,
        value: &str,
        placeholder: &'static str,
        masked: bool,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let palette = theme::palette();
        let active = self.settings_pages.active_field.as_ref() == Some(&field);
        let privacy_hidden = self.settings.privacy && !active && !masked && !value.is_empty();
        let shown = if masked {
            mask_secret(value)
        } else if privacy_hidden {
            "Hidden in privacy mode".to_owned()
        } else {
            value.to_owned()
        };
        let empty = value.is_empty();
        let text = if empty {
            if active {
                "|".to_owned()
            } else {
                placeholder.to_owned()
            }
        } else if active {
            format!("{shown}|")
        } else {
            shown
        };
        keep_pointer_focus(div().id(id.into()))
            .w_full()
            .when(multiline, |box_| box_.min_h(px(76.)).items_start().py_2())
            .when(!multiline, |box_| box_.h(px(34.)).items_center())
            .px_3()
            .flex()
            .rounded(px(theme::CONTROL_RADIUS))
            .border_1()
            .border_color(rgb(if active {
                palette.accent
            } else {
                palette.control_border
            }))
            .bg(rgb(palette.pane))
            .text_size(px(theme::LABEL_SIZE))
            .text_color(rgb(if empty && !active {
                palette.muted
            } else {
                palette.ink
            }))
            .cursor_text()
            .tab_index(0)
            .focus(theme::focus_ring)
            .on_click(cx.listener(move |inbox, _, window, cx| {
                if inbox
                    .account_fields
                    .iter()
                    .any(|account_field| account_field.is_focused(window))
                {
                    inbox.focus.focus(window);
                }
                inbox.settings_pages.active_field = Some(field.clone());
                cx.notify();
            }))
            .child(div().w_full().min_w_0().child(text))
    }

    fn csrf(&self) -> Option<String> {
        self.snapshot.as_ref().map(|s| s.csrf.clone())
    }

    pub(crate) fn settings_feedback_banner(&self) -> Option<Div> {
        if let Some(err) = self.settings_pages.error.as_ref() {
            return Some(feedback_banner(err.clone(), true));
        }
        self.settings_pages
            .status
            .as_ref()
            .map(|msg| feedback_banner(msg.clone(), false))
    }
}
