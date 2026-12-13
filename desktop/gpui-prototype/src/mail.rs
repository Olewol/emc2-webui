use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, HashSet},
    env,
    error::Error,
    fmt::Write,
    time::Duration,
};

use crate::reader_model::Reader;

/// The service's attachment download limit.
pub const ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024;

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Talks to the per-run loopback service that the launcher owns.
#[derive(Clone)]
pub struct MailApi {
    port: u16,
    token: String,
    client: ureq::Agent,
}

/// The response uses the same mail-summary snapshot as the React interface.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub messages: Vec<Summary>,
    pub accounts: Vec<Account>,
    pub mail_cursor: String,
    mail_mode: MailMode,
    removed_mail_ids: Vec<String>,
    pub csrf: String,
    pub syncing: bool,
    pub last_sync: Option<u64>,
    pub draft_count: Option<usize>,
    pub google_configured: bool,
    #[serde(default)]
    pub google_client_id: Option<String>,
    #[serde(default)]
    pub microsoft_configured: bool,
    #[serde(default)]
    pub microsoft_client_id: Option<String>,
    #[serde(default)]
    pub microsoft_tenant_id: Option<String>,
    #[serde(default)]
    pub jev_configured: bool,
    #[serde(default)]
    pub jev_provider: String,
    #[serde(default)]
    pub compose_preferences: ComposePreferences,
    #[serde(default)]
    pub inbox_autopilot: InboxAutopilot,
    #[serde(default)]
    pub rules: Vec<SenderRule>,
    #[serde(default)]
    pub privacy_words: PrivacyWords,
    #[serde(default)]
    pub reply_reminders: Vec<ReplyReminder>,
    #[serde(default)]
    pub reply_reminder_preferences: ReplyReminderPreferences,
    #[serde(default)]
    pub auto_labels: Vec<AutoLabel>,
    #[serde(default)]
    pub auto_label_runs: Vec<AutoLabelRun>,
}

#[derive(Deserialize, Serialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComposePreferences {
    #[serde(default)]
    pub templates: Vec<MessageTemplate>,
    #[serde(default)]
    pub signatures: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_send_seconds: Option<u64>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct MessageTemplate {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub body: String,
}

#[derive(Deserialize, Serialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InboxAutopilot {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub tabs: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SenderRule {
    pub id: String,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub instruction: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub relevance: u8,
}

#[derive(Deserialize, Serialize, Clone, Default, Debug, PartialEq, Eq)]
pub struct PrivacyWords {
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub visible: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedViewDefinition {
    #[serde(default)]
    pub view: String,
    #[serde(default)]
    pub tab: String,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub account_filter: String,
    #[serde(default)]
    pub label_filter: String,
    #[serde(default)]
    pub read_filter: String,
    #[serde(default)]
    pub relevance_filter: String,
    #[serde(default)]
    pub sort: String,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub definition: Option<SavedViewDefinition>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplyReminderPreferences {
    #[serde(default = "default_reminder_time")]
    pub time: String,
    #[serde(default)]
    pub weekdays_only: bool,
}

fn default_reminder_time() -> String {
    "09:00".to_owned()
}

impl Default for ReplyReminderPreferences {
    fn default() -> Self {
        Self {
            time: default_reminder_time(),
            weekdays_only: false,
        }
    }
}

impl ReplyReminderPreferences {
    /// Matches the backend `^(?:[01]\d|2[0-3]):[0-5]\d$` validation.
    pub fn is_valid_time(value: &str) -> bool {
        let bytes = value.as_bytes();
        if bytes.len() != 5 || bytes[2] != b':' {
            return false;
        }
        let Ok(hours) = value[0..2].parse::<u8>() else {
            return false;
        };
        let Ok(minutes) = value[3..5].parse::<u8>() else {
            return false;
        };
        bytes[0].is_ascii_digit()
            && bytes[1].is_ascii_digit()
            && bytes[3].is_ascii_digit()
            && bytes[4].is_ascii_digit()
            && hours < 24
            && minutes < 60
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AutoLabelMatch {
    Filter { query: String },
    Ai { prompt: String },
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutoLabelDefinition {
    pub account_id: String,
    pub name: String,
    #[serde(rename = "match")]
    pub match_rule: AutoLabelMatch,
    pub tab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except: Option<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutoLabel {
    pub id: String,
    pub account_id: String,
    pub name: String,
    #[serde(rename = "match")]
    pub match_rule: AutoLabelMatch,
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub except: Option<String>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub order: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub revision: String,
}

impl AutoLabel {
    pub fn sort_key(&self) -> (i64, i64, &str) {
        (
            self.order.unwrap_or(i64::MAX),
            self.created_at,
            self.id.as_str(),
        )
    }

    pub fn definition(&self) -> AutoLabelDefinition {
        AutoLabelDefinition {
            account_id: self.account_id.clone(),
            name: self.name.clone(),
            match_rule: self.match_rule.clone(),
            tab: self.tab.clone(),
            except: self.except.clone().filter(|s| !s.trim().is_empty()),
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutoLabelRun {
    pub id: String,
    pub account_id: String,
    pub label_id: String,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub undone_at: Option<i64>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AutoLabelPreviewMatch {
    pub id: String,
    #[serde(default)]
    pub subject: String,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AutoLabelPreviewChange {
    pub id: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub date: i64,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AutoLabelPreview {
    pub token: String,
    #[serde(default)]
    pub examined: usize,
    #[serde(default)]
    pub matches: Vec<AutoLabelPreviewMatch>,
    #[serde(default)]
    pub changes: Vec<AutoLabelPreviewChange>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct LogoSyncResult {
    pub total: usize,
    pub found: usize,
    pub missing: usize,
    pub failed: usize,
}

#[derive(Deserialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub allow_sending: bool,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentGrant {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub account_ids: Vec<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentProviderSettings {
    pub provider: String,
    #[serde(rename = "baseURL", default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub has_key: bool,
    #[serde(default)]
    pub revision: String,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentAutomationSettings {
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub instruction: String,
    #[serde(default)]
    pub daily_limit: u32,
    #[serde(default)]
    pub revision: String,
    #[serde(default)]
    pub day: Option<String>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub last_run_at: Option<u64>,
    #[serde(default)]
    pub last_result: Option<String>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgentAutomationScanResult {
    #[serde(default)]
    pub queued: usize,
}

pub const BACKUP_MAX_BYTES: usize = 128 * 1024 * 1024;
const BACKUP_RESPONSE_LIMIT: usize = 132 * 1024 * 1024;

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BackupExportResult {
    pub file: String,
}

#[derive(Deserialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    #[serde(default)]
    pub format_version: u32,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub counts: BTreeMap<String, usize>,
}

#[derive(Deserialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupInboxSkipped {
    #[serde(default)]
    pub account: usize,
    #[serde(default)]
    pub message: usize,
    #[serde(default)]
    pub local: usize,
    #[serde(default)]
    pub limit: usize,
    #[serde(default)]
    pub filter: usize,
}

impl BackupInboxSkipped {
    pub fn any(&self) -> bool {
        self.account > 0 || self.message > 0 || self.local > 0 || self.limit > 0 || self.filter > 0
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub manifest: BackupManifest,
    #[serde(default)]
    pub added: BTreeMap<String, usize>,
    #[serde(default)]
    pub skipped: BTreeMap<String, usize>,
    #[serde(default)]
    pub missing_accounts: usize,
    #[serde(default)]
    pub inbox_skipped: BackupInboxSkipped,
    #[serde(default)]
    pub preview_token: String,
}

#[derive(Deserialize, Clone, Default, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PhoneAccessStatus {
    #[serde(default)]
    pub supported: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub can_manage: bool,
    #[serde(default)]
    pub has_route: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// A no-reply reminder on a sent message; `reply` is set once someone answers.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReplyReminder {
    pub source: ReminderSource,
    pub due_at: u64,
    pub reply: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSource {
    pub account_id: String,
    pub id: String,
    /// Links a reminder set in Compose, keyed by its outbox entry, to the synced Sent copy.
    pub message_id: Option<String>,
}

impl ReplyReminder {
    pub fn waiting(&self) -> bool {
        self.reply.is_none()
    }

    pub fn due(&self, now: u64) -> bool {
        self.waiting() && self.due_at <= now
    }

    /// Matches a copy of the email the reminder was set on, as the Electron `reminderFor` does.
    pub fn is_for(&self, mail: &Summary) -> bool {
        mail.account_id == self.source.account_id
            && (mail.id == self.source.id
                || mail
                    .message_id
                    .as_ref()
                    .is_some_and(|id| self.source.message_id.as_ref() == Some(id)))
    }

    /// The one row Waiting shows for the reminder: its sent copy, else any copy.
    ///
    /// A self-cc'd IMAP send also lands in Inbox, while Gmail keeps one received-looking
    /// message for a send that carries both `SENT` and `INBOX` labels.
    pub fn source_in(&self, messages: &[Summary]) -> Option<usize> {
        let mut copies = (0..messages.len()).filter(|&index| self.is_for(&messages[index]));
        let first = copies.next()?;
        Some(
            std::iter::once(first)
                .chain(copies)
                .find(|&index| messages[index].direction.as_deref() == Some("sent"))
                .unwrap_or(first),
        )
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum MailMode {
    Snapshot,
    Delta,
}

impl Snapshot {
    pub fn merge(&mut self, mut next: Snapshot) {
        if matches!(next.mail_mode, MailMode::Delta) {
            let changed: HashSet<_> = next
                .messages
                .iter()
                .map(|mail| mail.id.as_str())
                .chain(next.removed_mail_ids.iter().map(String::as_str))
                .collect();
            self.messages
                .retain(|mail| !changed.contains(mail.id.as_str()));
            self.messages.append(&mut next.messages);
            next.messages = std::mem::take(&mut self.messages);
        }
        *self = next;
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    #[serde(default)]
    pub provider: String,
    pub name: Option<String>,
    pub email: String,
    pub sync_status: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub sync_failure: Option<serde_json::Value>,
}

impl Account {
    pub fn needs_attention(&self) -> bool {
        self.error.is_some()
            || self
                .sync_failure
                .as_ref()
                .is_some_and(|value| !value.is_null())
    }
}

/// One folder's history import checkpoint as the service reports it.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryProgress {
    pub folder: String,
    pub label: String,
    pub status: String,
    #[serde(default)]
    pub examined: u64,
    #[serde(default)]
    pub imported: u64,
    #[serde(default)]
    pub skipped_oversized: u64,
    #[serde(default)]
    pub explanation: Option<String>,
}

#[derive(Deserialize)]
struct HistoryFolders {
    folders: Vec<HistoryProgress>,
}

#[derive(Deserialize)]
struct HistoryActionResult {
    progress: HistoryProgress,
}

#[derive(Deserialize)]
pub struct SyncResult {
    pub errors: Vec<String>,
}

#[derive(Deserialize)]
struct OAuthLaunch {
    url: String,
}

#[derive(Deserialize)]
struct ApiError {
    error: String,
}

/// Stores envelope data. The body arrives only when a message is opened.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub account_id: String,
    pub content_version: String,
    pub sender: String,
    pub address: Option<String>,
    pub reply_to: Option<String>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub thread_id: Option<String>,
    pub references: Option<Vec<String>>,
    pub to: Option<String>,
    #[serde(default)]
    pub cc: Option<String>,
    pub subject: String,
    pub preview: String,
    pub date: u64,
    pub unread: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub relevance: u8,
    pub archived: bool,
    pub snoozed_until: Option<u64>,
    pub direction: Option<String>,
    pub inbox_tab: String,
    pub handled: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

/// Attachment metadata from the mail summary; bytes download on request.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub unavailable: bool,
    #[serde(default)]
    pub size_is_estimate: bool,
}

/// Resolve a rendered row only while it still represents the same message.
pub fn row_target<'a>(
    messages: &'a [Summary],
    rows: &[usize],
    row: usize,
    expected: (&str, &str),
) -> Option<&'a Summary> {
    let mail = messages.get(*rows.get(row)?)?;
    (mail.id == expected.0 && mail.account_id == expected.1).then_some(mail)
}

#[derive(Deserialize)]
struct SearchResult {
    matches: Vec<SearchMatch>,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum SearchMatch {
    #[serde(rename_all = "camelCase")]
    Mail {
        id: String,
        account_id: String,
    },
    Draft,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MailView {
    Attention,
    Primary,
    Social,
    Promotions,
    Newsletters,
    Transactions,
    Updates,
    Snoozed,
    Done,
    Handled,
    Sent,
    Waiting,
    Cached,
}

impl MailView {
    pub const INBOX: [Self; 6] = [
        Self::Primary,
        Self::Social,
        Self::Promotions,
        Self::Newsletters,
        Self::Transactions,
        Self::Updates,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Attention => "Needs attention",
            Self::Primary => "Primary",
            Self::Social => "Social",
            Self::Promotions => "Promotions",
            Self::Newsletters => "Newsletters",
            Self::Transactions => "Transactions",
            Self::Updates => "Updates",
            Self::Snoozed => "Snoozed",
            Self::Done => "Archive",
            Self::Handled => "Handled",
            Self::Sent => "Sent",
            Self::Waiting => "Waiting",
            Self::Cached => "All cached",
        }
    }

    pub fn inbox_tab(self) -> Option<&'static str> {
        Some(match self {
            Self::Primary => "primary",
            Self::Social => "social",
            Self::Promotions => "promotions",
            Self::Newsletters => "newsletters",
            Self::Transactions => "transactions",
            Self::Updates => "updates",
            Self::Attention
            | Self::Snoozed
            | Self::Done
            | Self::Handled
            | Self::Sent
            | Self::Waiting
            | Self::Cached => return None,
        })
    }

    /// Whether the sidebar shows a count for this view, even a zero one while it is open.
    pub fn counted(self) -> bool {
        matches!(
            self,
            Self::Attention | Self::Snoozed | Self::Handled | Self::Waiting
        )
    }

    /// Whether `mail` belongs in this view. Waiting lists reminder sources, so
    /// the caller matches it against the snapshot's reminders instead.
    pub fn includes(self, mail: &Summary, now: u64) -> bool {
        if self == Self::Waiting {
            return false;
        }
        let sent = mail.direction.as_deref() == Some("sent");
        if self == Self::Cached || self == Self::Sent {
            return self == Self::Cached || sent;
        }
        if sent {
            return false;
        }
        let snoozed = mail.snoozed_until.is_some_and(|until| until > now);
        match self {
            Self::Snoozed => !mail.archived && snoozed,
            Self::Done => mail.archived,
            Self::Handled => !mail.archived && !snoozed && mail.handled.is_some(),
            Self::Attention => {
                Self::Primary.includes(mail, now)
                    && (mail.unread || mail.relevance == 3 || mail.pinned)
            }
            tab => {
                !mail.archived
                    && !snoozed
                    && mail.handled.is_none()
                    && tab.inbox_tab() == Some(mail.inbox_tab.as_str())
            }
        }
    }

    pub fn allows(self, mail: &Summary, action: MailAction, now: u64) -> bool {
        if matches!(action, MailAction::Pin | MailAction::Unpin) {
            return mail.pinned == matches!(action, MailAction::Unpin);
        }
        if mail.direction.as_deref() == Some("sent") {
            return matches!(action, MailAction::Trash);
        }
        let snoozed = mail.snoozed_until.is_some_and(|until| until > now);
        match action {
            MailAction::Archive => !mail.archived,
            MailAction::Inbox => mail.archived,
            MailAction::Snooze { .. } => !mail.archived && !snoozed && self != Self::Snoozed,
            MailAction::Unsnooze => !mail.archived && snoozed && self == Self::Snoozed,
            MailAction::Read => mail.unread,
            MailAction::Unread => !mail.unread,
            MailAction::Trash => true,
            MailAction::Pin | MailAction::Unpin => unreachable!(),
        }
    }
}

#[derive(Serialize, Clone, Copy)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum MailAction {
    Read,
    Unread,
    Archive,
    Inbox,
    Snooze { until: u64 },
    Unsnooze,
    Trash,
    Pin,
    Unpin,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Undo {
    #[serde(skip_serializing)]
    id: String,
    account_id: String,
    token: String,
}

#[derive(Deserialize)]
pub struct ActionReceipt {
    pub undo: Option<Undo>,
}

#[derive(Deserialize)]
struct BatchResult {
    results: Vec<BatchItemResult>,
}

#[derive(Serialize)]
struct BatchAction<'a> {
    items: Vec<BatchItem<'a>>,
    operation: MailAction,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchItem<'a> {
    id: &'a str,
    account_id: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchItemResult {
    id: String,
    account_id: String,
    status: String,
}

impl MailApi {
    pub fn batch(
        &self,
        csrf: &str,
        targets: &[(String, String)],
        operation: MailAction,
    ) -> Result<usize> {
        let response: BatchResult = self.write(
            "POST",
            "messages/batch",
            csrf,
            &BatchAction {
                items: targets
                    .iter()
                    .map(|(id, account_id)| BatchItem { id, account_id })
                    .collect(),
                operation,
            },
        )?;
        let done = response
            .results
            .into_iter()
            .filter(|entry| entry.status == "done")
            .map(|entry| (entry.id, entry.account_id))
            .collect::<HashSet<_>>();
        Ok(targets
            .iter()
            .filter(|identity| done.contains(*identity))
            .count())
    }
    pub fn search(&self, query: &str) -> Result<HashSet<(String, String)>> {
        let result: SearchResult = self.get("messages/search", &[("query", query)])?;
        if let Some(error) = result.error {
            return Err(error.into());
        }
        Ok(result
            .matches
            .into_iter()
            .filter_map(|entry| match entry {
                SearchMatch::Mail { id, account_id } => Some((account_id, id)),
                SearchMatch::Draft => None,
            })
            .collect())
    }
    pub fn drafts(&self, accounts: &[String]) -> Result<Vec<crate::compose::DraftSummary>> {
        crate::compose::collect_drafts(accounts, |account| {
            self.get(&draft_route(account, None)?, &[])
        })
    }

    pub fn open_draft(&self, account: &str, id: &str) -> Result<crate::compose::Draft> {
        self.get(&draft_route(account, Some(id))?, &[])
    }

    pub fn save_draft(
        &self,
        csrf: &str,
        account: &str,
        draft: Option<&crate::compose::Draft>,
        content: &crate::compose::Content,
    ) -> Result<crate::compose::Draft> {
        match draft {
            Some(draft) => self.write(
                "PUT",
                &draft_route(account, Some(&draft.id))?,
                csrf,
                &crate::compose::Save {
                    revision: draft.revision,
                    content,
                },
            ),
            None => self.write("POST", &draft_route(account, None)?, csrf, content),
        }
    }

    pub fn queue_draft(
        &self,
        csrf: &str,
        draft: &crate::compose::Draft,
        schedule_at: Option<u64>,
    ) -> Result<crate::compose::Outbox> {
        let receipt: crate::compose::QueueReceipt = self.write(
            "POST",
            "send",
            csrf,
            &crate::compose::Enqueue {
                source_draft_id: &draft.id,
                source_revision: draft.revision,
                schedule_at,
                payload: crate::compose::Payload {
                    account_id: &draft.account_id,
                    content: &draft.content,
                },
            },
        )?;
        if receipt.queued {
            Ok(receipt.entry)
        } else {
            Err("Queue acknowledgement missing.".into())
        }
    }

    pub fn forward(&self, csrf: &str, id: &str) -> Result<crate::compose::Draft> {
        self.write(
            "POST",
            &format!("{}/forward", message_route(id)?),
            csrf,
            &serde_json::json!({}),
        )
    }

    pub fn delete_draft(
        &self,
        csrf: &str,
        draft: &crate::compose::Draft,
    ) -> Result<serde_json::Value> {
        self.delete_draft_by_id(csrf, &draft.account_id, &draft.id, draft.revision)
    }

    pub fn delete_draft_by_id(
        &self,
        csrf: &str,
        account_id: &str,
        id: &str,
        revision: u64,
    ) -> Result<serde_json::Value> {
        self.write(
            "DELETE",
            &draft_route(account_id, Some(id))?,
            csrf,
            &serde_json::json!({"revision": revision}),
        )
    }

    pub fn preferences(&self) -> Result<serde_json::Value> {
        self.get("compose-preferences", &[])
    }

    pub fn reschedule(&self, csrf: &str, id: &str, at: u64) -> Result<serde_json::Value> {
        self.write(
            "POST",
            &format!("outbox/{}/reschedule", segment(id)?),
            csrf,
            &serde_json::json!({"at": at}),
        )
    }

    pub fn upload(
        &self,
        csrf: &str,
        account: &str,
        path: &std::path::Path,
        remaining: u64,
    ) -> Result<crate::compose::Attachment> {
        use std::io::Read;
        let file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        if !file.metadata()?.is_file() || size > remaining {
            return Err("Attachments must be regular files and total at most 25 MiB.".into());
        }
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Unsupported filename.")?;
        let mut bytes = Vec::new();
        file.take(size + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size {
            return Err("The selected file changed while it was being read.".into());
        }
        Ok(self
            .client
            .post(format!(
                "http://127.0.0.1:{}/api/accounts/{}/attachments",
                self.port,
                segment(account)?
            ))
            .header("X-Desktop-Token", &self.token)
            .header("X-CSRF-Token", csrf)
            .header("Content-Type", "application/octet-stream")
            .query("filename", filename)
            .query("contentType", attachment_type(path))
            .send(&bytes[..])?
            .body_mut()
            .with_config()
            .limit(8192)
            .read_json()?)
    }

    pub fn outbox(&self) -> Result<Vec<crate::compose::Outbox>> {
        self.get("outbox", &[])
    }
    pub fn edit_outbox(
        &self,
        csrf: &str,
        id: &str,
        account_id: &str,
        draft_id: &str,
    ) -> Result<Option<crate::compose::Draft>> {
        if !self.open_draft(account_id, draft_id)?.is_supported() {
            return Ok(None);
        }
        self.write(
            "POST",
            &format!("outbox/{}/edit", segment(id)?),
            csrf,
            &serde_json::json!({}),
        )
        .map(Some)
    }
    pub fn send_outbox(&self, csrf: &str, id: &str) -> Result<serde_json::Value> {
        self.write(
            "POST",
            &format!("outbox/{}/send", segment(id)?),
            csrf,
            &serde_json::json!({}),
        )
    }
    pub fn discard_outbox(&self, csrf: &str, id: &str) -> Result<serde_json::Value> {
        self.write(
            "DELETE",
            &format!("outbox/{}", segment(id)?),
            csrf,
            &serde_json::json!({}),
        )
    }
    pub fn act(
        &self,
        csrf: &str,
        id: &str,
        account_id: &str,
        action: MailAction,
    ) -> Result<ActionReceipt> {
        if matches!(
            action,
            MailAction::Snooze { .. } | MailAction::Unsnooze | MailAction::Pin | MailAction::Unpin
        ) {
            return self.write("PATCH", &message_route(id)?, csrf, &action);
        }
        let response: BatchResult = self.write(
            "POST",
            "messages/batch",
            csrf,
            &BatchAction {
                items: vec![BatchItem { id, account_id }],
                operation: action,
            },
        )?;
        match response.results.as_slice() {
            [result] if result.id == id && result.account_id == account_id => match result
                .status
                .as_str()
            {
                "done" => Ok(ActionReceipt { undo: None }),
                "failed" => Err("The message changed or the action is no longer available.".into()),
                _ => Err(
                    "Provider outcome is unknown. Check the refreshed mailbox before trying again."
                        .into(),
                ),
            },
            _ => Err("The service returned an unexpected action result.".into()),
        }
    }

    pub fn undo(&self, csrf: &str, undo: &Undo) -> Result<()> {
        let _: serde::de::IgnoredAny = self.write(
            "POST",
            &format!("{}/undo", message_route(&undo.id)?),
            csrf,
            undo,
        )?;
        Ok(())
    }
    /// Connects only to the explicit launcher's authenticated loopback session.
    pub fn from_launcher() -> Result<Self> {
        let port: u16 = env::var("EMC2_PROTOTYPE_PORT")?.parse()?;
        let token = env::var("MAIL_DESKTOP_TOKEN")?;
        Self::connect(port, token)
    }

    pub fn connect(port: u16, token: String) -> Result<Self> {
        if port == 0 || token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Use the GPUI preview launcher.".into());
        }
        let client = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .new_agent();
        Ok(Self {
            port,
            token,
            client,
        })
    }

    /// Loads the mailbox index during startup.
    pub fn snapshot(&self) -> Result<Snapshot> {
        self.get("state", &[])
    }

    #[cfg(target_os = "linux")]
    pub fn drain(&self) -> Result<()> {
        #[derive(Deserialize)]
        struct Session {
            csrf: String,
        }
        let session: Session = self.get("csrf", &[])?;
        let _: serde::de::IgnoredAny = self.write("POST", "lifecycle/drain", &session.csrf, &())?;
        Ok(())
    }

    pub fn refresh(&self, cursor: &str) -> Result<Snapshot> {
        self.get("state", &[("mailCursor", cursor)])
    }

    pub fn workspace(&self) -> Result<crate::workspace::Workspace> {
        self.get("workspace", &[])
    }

    pub fn calendar(&self, from: &str, to: &str) -> Result<crate::workspace::CalendarFeed> {
        self.get("calendar/events", &[("from", from), ("to", to)])
    }

    pub fn contacts(&self) -> Result<crate::workspace::ContactList> {
        self.get("contacts", &[])
    }

    pub fn save_compose_preferences(
        &self,
        csrf: &str,
        prefs: &ComposePreferences,
    ) -> Result<ComposePreferences> {
        self.write("PUT", "compose-preferences", csrf, prefs)
    }

    pub fn save_inbox_autopilot(
        &self,
        csrf: &str,
        autopilot: &InboxAutopilot,
    ) -> Result<InboxAutopilot> {
        self.write("PUT", "inbox-autopilot", csrf, autopilot)
    }

    pub fn save_privacy_words(&self, csrf: &str, words: &PrivacyWords) -> Result<PrivacyWords> {
        self.write("PUT", "privacy-words", csrf, words)
    }

    pub fn save_reply_reminder_preferences(
        &self,
        csrf: &str,
        prefs: &ReplyReminderPreferences,
    ) -> Result<ReplyReminderPreferences> {
        self.write("PUT", "reply-reminders/preferences", csrf, prefs)
    }

    pub fn preview_auto_label(
        &self,
        csrf: &str,
        definition: &AutoLabelDefinition,
        edit: Option<(&str, &str)>,
        bulk: bool,
    ) -> Result<AutoLabelPreview> {
        let mut payload = serde_json::json!({
            "definition": definition,
        });
        if let Some((id, revision)) = edit {
            payload["edit"] = serde_json::json!({ "id": id, "revision": revision });
        }
        if bulk {
            payload["bulk"] = serde_json::json!(true);
        }
        self.write("POST", "auto-labels/preview", csrf, &payload)
    }

    pub fn save_auto_label(
        &self,
        csrf: &str,
        token: &str,
        apply_preview: bool,
    ) -> Result<AutoLabel> {
        self.write(
            "POST",
            "auto-labels",
            csrf,
            &serde_json::json!({ "token": token, "applyPreview": apply_preview }),
        )
    }

    pub fn control_auto_label(
        &self,
        csrf: &str,
        id: &str,
        revision: &str,
        action: &str,
        position: usize,
    ) -> Result<()> {
        let route = format!("auto-labels/{}/control", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "PATCH",
            &route,
            csrf,
            &serde_json::json!({
                "revision": revision,
                "action": action,
                "position": position,
            }),
        )?;
        Ok(())
    }

    pub fn delete_auto_label(&self, csrf: &str, id: &str, revision: &str) -> Result<()> {
        let route = format!("auto-labels/{}", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "DELETE",
            &route,
            csrf,
            &serde_json::json!({ "revision": revision }),
        )?;
        Ok(())
    }

    pub fn undo_auto_label_run(&self, csrf: &str, id: &str, account_id: &str) -> Result<()> {
        let route = format!("auto-label-runs/{}/undo", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "POST",
            &route,
            csrf,
            &serde_json::json!({ "accountId": account_id }),
        )?;
        Ok(())
    }

    pub fn saved_views(&self) -> Result<Vec<SavedView>> {
        self.get("saved-views", &[])
    }

    pub fn rename_saved_view(
        &self,
        csrf: &str,
        id: &str,
        revision: u64,
        name: &str,
    ) -> Result<SavedView> {
        let route = format!("saved-views/{}", segment(id)?);
        self.write(
            "PATCH",
            &route,
            csrf,
            &serde_json::json!({ "revision": revision, "name": name }),
        )
    }

    pub fn delete_saved_view(&self, csrf: &str, id: &str, revision: u64) -> Result<()> {
        let route = format!("saved-views/{}", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "DELETE",
            &route,
            csrf,
            &serde_json::json!({ "revision": revision }),
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_rule(
        &self,
        csrf: &str,
        account_id: &str,
        sender: &str,
        instruction: &str,
        category: &str,
        tab: Option<&str>,
        relevance: u8,
        apply_existing: bool,
    ) -> Result<()> {
        #[derive(Deserialize)]
        struct Preview {
            digest: String,
        }
        let mut payload = serde_json::json!({
            "accountId": account_id,
            "sender": sender,
            "instruction": instruction,
            "category": category,
            "relevance": relevance,
        });
        if let Some(tab) = tab {
            payload["tab"] = serde_json::json!(tab);
        }
        let preview: Preview = self.write("POST", "rules/preview", csrf, &payload)?;
        payload["previewDigest"] = serde_json::json!(preview.digest);
        payload["applyExisting"] = serde_json::json!(apply_existing);
        let _: serde::de::IgnoredAny = self.write("POST", "rules", csrf, &payload)?;
        Ok(())
    }

    pub fn delete_rule(&self, csrf: &str, id: &str) -> Result<()> {
        let route = format!("rules/{}", segment(id)?);
        let _: serde::de::IgnoredAny =
            self.write("DELETE", &route, csrf, &BTreeMap::<String, String>::new())?;
        Ok(())
    }

    pub fn sync_logos(&self, csrf: &str) -> Result<LogoSyncResult> {
        self.write(
            "POST",
            "logos/sync",
            csrf,
            &BTreeMap::<String, String>::new(),
        )
    }

    pub fn mcp_settings(&self) -> Result<McpSettings> {
        self.get("mcp", &[])
    }

    pub fn update_mcp_settings(
        &self,
        csrf: &str,
        enabled: Option<bool>,
        allow_sending: Option<bool>,
        regenerate_token: bool,
    ) -> Result<McpSettings> {
        let mut body = serde_json::Map::new();
        if let Some(v) = enabled {
            body.insert("enabled".into(), v.into());
        }
        if let Some(v) = allow_sending {
            body.insert("allowSending".into(), v.into());
        }
        if regenerate_token {
            body.insert("regenerateToken".into(), true.into());
        }
        self.write("PATCH", "mcp", csrf, &serde_json::Value::Object(body))
    }

    pub fn agent_grants(&self) -> Result<Vec<AgentGrant>> {
        self.get("agent/grants", &[])
    }

    pub fn create_agent_grant(
        &self,
        csrf: &str,
        name: &str,
        account_ids: &[String],
        tools: &[String],
    ) -> Result<AgentGrant> {
        self.write(
            "POST",
            "agent/grants",
            csrf,
            &serde_json::json!({
                "name": name,
                "accountIds": account_ids,
                "tools": tools,
            }),
        )
    }

    pub fn update_agent_grant(
        &self,
        csrf: &str,
        id: &str,
        account_ids: &[String],
        tools: &[String],
    ) -> Result<AgentGrant> {
        let route = format!("agent/grants/{}", segment(id)?);
        self.write(
            "PATCH",
            &route,
            csrf,
            &serde_json::json!({ "accountIds": account_ids, "tools": tools }),
        )
    }

    pub fn delete_agent_grant(&self, csrf: &str, id: &str) -> Result<()> {
        let route = format!("agent/grants/{}", segment(id)?);
        let _: serde::de::IgnoredAny =
            self.write("DELETE", &route, csrf, &BTreeMap::<String, String>::new())?;
        Ok(())
    }

    pub fn oauth_redirect_uri(&self, provider: &str) -> String {
        format!("http://127.0.0.1:{}/api/oauth/{provider}/callback", self.port)
    }

    pub fn agent_provider(&self, id: &str) -> Result<Option<AgentProviderSettings>> {
        let route = format!("agent/grants/{}/provider", segment(id)?);
        self.get(&route, &[])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_agent_provider(
        &self,
        csrf: &str,
        id: &str,
        provider: &str,
        base_url: Option<&str>,
        model: &str,
        api_key: Option<&str>,
        revision: Option<&str>,
    ) -> Result<AgentProviderSettings> {
        let route = format!("agent/grants/{}/provider", segment(id)?);
        let mut body = serde_json::Map::new();
        body.insert("provider".into(), provider.into());
        if let Some(url) = base_url {
            body.insert("baseURL".into(), url.into());
        }
        body.insert("model".into(), model.into());
        if let Some(key) = api_key.filter(|k| !k.is_empty()) {
            body.insert("apiKey".into(), key.into());
        }
        body.insert(
            "revision".into(),
            revision.map_or(serde_json::Value::Null, Into::into),
        );
        self.write("PUT", &route, csrf, &serde_json::Value::Object(body))
    }

    pub fn delete_agent_provider(&self, csrf: &str, id: &str, revision: &str) -> Result<()> {
        let route = format!("agent/grants/{}/provider", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "DELETE",
            &route,
            csrf,
            &serde_json::json!({ "revision": revision }),
        )?;
        Ok(())
    }

    pub fn agent_automation(&self, id: &str) -> Result<Option<AgentAutomationSettings>> {
        let route = format!("agent/grants/{}/automation", segment(id)?);
        self.get(&route, &[])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_agent_automation(
        &self,
        csrf: &str,
        id: &str,
        enabled: bool,
        scope: &str,
        instruction: &str,
        daily_limit: u32,
        revision: Option<&str>,
    ) -> Result<AgentAutomationSettings> {
        let route = format!("agent/grants/{}/automation", segment(id)?);
        self.write(
            "PUT",
            &route,
            csrf,
            &serde_json::json!({
                "enabled": enabled,
                "scope": scope,
                "instruction": instruction,
                "dailyLimit": daily_limit,
                "revision": revision,
            }),
        )
    }

    pub fn scan_agent_automation(&self, csrf: &str, id: &str) -> Result<AgentAutomationScanResult> {
        let route = format!("agent/grants/{}/automation/scan", segment(id)?);
        self.write("POST", &route, csrf, &serde_json::json!({}))
    }

    pub fn export_workspace_backup(
        &self,
        csrf: &str,
        passphrase: &str,
    ) -> Result<BackupExportResult> {
        self.write_with_limit(
            "POST",
            "workspace-backup/export",
            csrf,
            &serde_json::json!({ "passphrase": passphrase }),
            BACKUP_RESPONSE_LIMIT,
        )
    }

    pub fn preview_workspace_backup(
        &self,
        csrf: &str,
        file: &str,
        passphrase: &str,
    ) -> Result<BackupPreview> {
        self.write(
            "POST",
            "workspace-backup/preview",
            csrf,
            &serde_json::json!({ "file": file, "passphrase": passphrase }),
        )
    }

    pub fn import_workspace_backup(
        &self,
        csrf: &str,
        file: &str,
        passphrase: &str,
        preview_token: &str,
    ) -> Result<BackupPreview> {
        self.write(
            "POST",
            "workspace-backup/import",
            csrf,
            &serde_json::json!({
                "file": file,
                "passphrase": passphrase,
                "previewToken": preview_token,
            }),
        )
    }

    pub fn save_config(
        &self,
        csrf: &str,
        google_client_id: Option<&str>,
        google_client_secret: Option<&str>,
        jev_provider: Option<&str>,
        jev_api_key: Option<&str>,
    ) -> Result<()> {
        let mut body = serde_json::Map::new();
        if let Some(v) = google_client_id.filter(|s| !s.trim().is_empty()) {
            body.insert("googleClientId".into(), v.trim().into());
        }
        if let Some(v) = google_client_secret.filter(|s| !s.trim().is_empty()) {
            body.insert("googleClientSecret".into(), v.trim().into());
        }
        if let Some(v) = jev_provider.filter(|s| !s.trim().is_empty()) {
            body.insert("jevProvider".into(), v.trim().into());
        }
        if let Some(v) = jev_api_key.filter(|s| !s.trim().is_empty()) {
            body.insert("jevApiKey".into(), v.trim().into());
        }
        let _: serde::de::IgnoredAny =
            self.write("POST", "config", csrf, &serde_json::Value::Object(body))?;
        Ok(())
    }

    pub fn save_microsoft_config(
        &self,
        csrf: &str,
        client_id: Option<&str>,
        client_secret: Option<&str>,
        tenant_id: Option<&str>,
    ) -> Result<()> {
        let mut body = serde_json::Map::new();
        if let Some(v) = client_id.filter(|s| !s.trim().is_empty()) {
            body.insert("microsoftClientId".into(), v.trim().into());
        }
        if let Some(v) = client_secret.filter(|s| !s.trim().is_empty()) {
            body.insert("microsoftClientSecret".into(), v.trim().into());
        }
        if let Some(v) = tenant_id.filter(|s| !s.trim().is_empty()) {
            body.insert("microsoftTenantId".into(), v.trim().into());
        }
        let _: serde::de::IgnoredAny =
            self.write("POST", "config", csrf, &serde_json::Value::Object(body))?;
        Ok(())
    }

    pub fn phone_access(&self) -> Result<PhoneAccessStatus> {
        self.get("phone-access", &[])
    }

    pub fn set_phone_access(&self, csrf: &str, enable: bool) -> Result<PhoneAccessStatus> {
        let route = if enable {
            "phone-access/enable"
        } else {
            "phone-access/disable"
        };
        self.write("POST", route, csrf, &serde_json::json!({ "confirm": true }))
    }

    pub fn approve_proposal(&self, csrf: &str, id: &str, digest: &str) -> Result<()> {
        let route = format!("agent/proposals/{}/approve", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "POST",
            &route,
            csrf,
            &serde_json::json!({ "digest": digest }),
        )?;
        Ok(())
    }

    pub fn reject_proposal(&self, csrf: &str, id: &str, digest: &str) -> Result<()> {
        let route = format!("agent/proposals/{}/reject", segment(id)?);
        let _: serde::de::IgnoredAny = self.write(
            "POST",
            &route,
            csrf,
            &serde_json::json!({ "digest": digest }),
        )?;
        Ok(())
    }

    pub fn sync(&self, csrf: &str) -> Result<SyncResult> {
        self.write(
            "POST",
            "sync",
            csrf,
            &std::collections::BTreeMap::<String, String>::new(),
        )
    }

    pub fn add_imap(&self, csrf: &str, input: &crate::account::ImapSetup<'_>) -> Result<()> {
        let _: serde::de::IgnoredAny = self.write("POST", "accounts/imap", csrf, input)?;
        Ok(())
    }

    pub fn oauth_launch(&self, csrf: &str) -> Result<String> {
        self.sign_in_launch("google", csrf, BTreeMap::new())
    }

    /// Starts Microsoft sign-in, or reconnects an existing Microsoft account.
    pub fn microsoft_launch(&self, csrf: &str, account_id: Option<&str>) -> Result<String> {
        let body = account_id
            .map(|id| BTreeMap::from([("accountId".to_owned(), id.to_owned())]))
            .unwrap_or_default();
        self.sign_in_launch("microsoft", csrf, body)
    }

    fn sign_in_launch(
        &self,
        provider: &str,
        csrf: &str,
        body: BTreeMap<String, String>,
    ) -> Result<String> {
        let launch: OAuthLaunch =
            self.write("POST", &format!("oauth/{provider}/start"), csrf, &body)?;
        let base = format!("http://127.0.0.1:{}", self.port);
        let url = url::Url::parse(&base)?.join(&launch.url)?;
        if url.origin().ascii_serialization() != base
            || url.path() != format!("/api/oauth/{provider}")
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Invalid sign-in link.".into());
        }
        Ok(url.into())
    }

    pub fn rename_account(&self, csrf: &str, id: &str, name: &str) -> Result<()> {
        let route = format!("accounts/{}", segment(id)?);
        let _: serde::de::IgnoredAny =
            self.write("PATCH", &route, csrf, &BTreeMap::from([("name", name)]))?;
        Ok(())
    }

    pub fn remove_account(&self, csrf: &str, id: &str) -> Result<()> {
        let route = format!("accounts/{}", segment(id)?);
        let _: serde::de::IgnoredAny =
            self.write("DELETE", &route, csrf, &BTreeMap::<String, String>::new())?;
        Ok(())
    }

    /// Retries the connection with the saved credentials.
    pub fn reconnect_account(&self, csrf: &str, id: &str) -> Result<()> {
        let route = format!("accounts/{}/reconnect", segment(id)?);
        let _: serde::de::IgnoredAny =
            self.write("POST", &route, csrf, &BTreeMap::<String, String>::new())?;
        Ok(())
    }

    pub fn history_import(&self, id: &str) -> Result<Vec<HistoryProgress>> {
        let route = format!("accounts/{}/history-import", segment(id)?);
        Ok(self.get::<HistoryFolders>(&route, &[])?.folders)
    }

    pub fn history_import_action(
        &self,
        csrf: &str,
        id: &str,
        folder: &str,
        action: &str,
    ) -> Result<HistoryProgress> {
        if !matches!(folder, "sent" | "archive") || !matches!(action, "start" | "stop" | "resume") {
            return Err("Invalid history import request.".into());
        }
        let route = format!("accounts/{}/history-import/{folder}/{action}", segment(id)?);
        let result: HistoryActionResult =
            self.write("POST", &route, csrf, &BTreeMap::<String, String>::new())?;
        Ok(result.progress)
    }

    pub fn write<T: DeserializeOwned>(
        &self,
        method: &str,
        route: &str,
        csrf: &str,
        body: &impl Serialize,
    ) -> Result<T> {
        self.write_with_limit(method, route, csrf, body, 2 * 1024 * 1024)
    }

    fn write_with_limit<T: DeserializeOwned>(
        &self,
        method: &str,
        route: &str,
        csrf: &str,
        body: &impl Serialize,
        limit: usize,
    ) -> Result<T> {
        let client = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .new_agent();
        let url = format!("http://127.0.0.1:{}/api/{route}", self.port);
        let request = match method {
            "POST" => client.post(url),
            "PATCH" => client.patch(url),
            "PUT" => client.put(url),
            "DELETE" => client.delete(url).force_send_body(),
            _ => return Err("Unsupported write method.".into()),
        };
        let mut response = request
            .header("X-Desktop-Token", &self.token)
            .header("X-CSRF-Token", csrf)
            .send_json(body)?;
        if !response.status().is_success() {
            let status = response.status();
            return Err(response
                .body_mut()
                .with_config()
                .limit(8192)
                .read_json::<ApiError>()
                .map(|body| body.error)
                .unwrap_or_else(|_| format!("Mail service returned {status}."))
                .into());
        }
        Ok(response
            .body_mut()
            .with_config()
            .limit(limit as u64)
            .read_json()?)
    }

    /// Fetches a body tied to the exact summary the inbox displayed.
    pub fn body(
        &self,
        id: &str,
        account: &str,
        version: &str,
        privacy: bool,
        images: bool,
    ) -> Result<Reader> {
        self.get(
            &body_route(id)?,
            &[
                ("accountId", account),
                ("contentVersion", version),
                ("view", "native"),
                ("privacy", if privacy { "1" } else { "0" }),
                ("images", if images { "1" } else { "0" }),
            ],
        )
    }

    /// Fetches an attachment's bytes, first asking the service to download a
    /// file it has not cached from the provider.
    pub fn attachment(&self, csrf: &str, id: &str, file: &Attachment) -> Result<Vec<u8>> {
        let route = format!("{}/attachments/{}", message_route(id)?, segment(&file.id)?);
        if file.unavailable {
            let _: serde::de::IgnoredAny = self.write(
                "POST",
                &format!("{route}/download"),
                csrf,
                &serde_json::json!({}),
            )?;
        }
        Ok(self
            .client
            .get(format!("http://127.0.0.1:{}/api/{route}", self.port))
            .header("X-Desktop-Token", &self.token)
            .call()?
            .body_mut()
            .with_config()
            .limit(ATTACHMENT_BYTES)
            .read_to_vec()?)
    }

    pub fn image(&self, id: &str, source: &str) -> Result<(String, Vec<u8>)> {
        let mut response = self
            .client
            .get(format!(
                "http://127.0.0.1:{}/api/{}/remote-image",
                self.port,
                message_route(id)?
            ))
            .header("X-Desktop-Token", &self.token)
            .query("src", source)
            .call()?;
        let mime = response
            .headers()
            .get("content-type")
            .ok_or("Image has no type.")?
            .to_str()?
            .to_owned();
        let bytes = response
            .body_mut()
            .with_config()
            .limit(5 * 1024 * 1024)
            .read_to_vec()?;
        Ok((mime, bytes))
    }

    /// Logos use the existing authenticated, DNS-pinned service route, never a
    /// sender-supplied URL. Keep the same byte budget as the service.
    pub fn logo(&self, domain: &str) -> Result<(String, Vec<u8>)> {
        let domain = crate::sender::logo_domain(domain).ok_or("Invalid logo domain")?;
        let mut response = self
            .client
            .get(format!("http://127.0.0.1:{}/api/logo/{domain}", self.port))
            .header("X-Desktop-Token", &self.token)
            .call()?;
        let mime = response
            .headers()
            .get("content-type")
            .ok_or("Logo has no type")?
            .to_str()?
            .to_owned();
        let bytes = response
            .body_mut()
            .with_config()
            .limit(512 * 1024)
            .read_to_vec()?;
        Ok((mime, bytes))
    }

    /// Uses GET and the same per-run desktop token as the baseline.
    pub(crate) fn get<T: DeserializeOwned>(
        &self,
        route: &str,
        query: &[(&str, &str)],
    ) -> Result<T> {
        let mut body = self
            .client
            .get(format!("http://127.0.0.1:{}/api/{route}", self.port))
            .header("X-Desktop-Token", &self.token)
            .query_pairs(query.iter().copied())
            .call()?
            .body_mut()
            .with_config()
            .limit(12 * 1024 * 1024)
            .read_to_vec()?;
        match serde_json::from_slice(&body) {
            Ok(value) => Ok(value),
            Err(_) if replace_unpaired_surrogates(&mut body) => Ok(serde_json::from_slice(&body)?),
            Err(error) => Err(error.into()),
        }
    }
}

fn escaped_unit(bytes: &[u8]) -> Option<u16> {
    let hex = bytes.strip_prefix(b"\\u")?.get(..4)?;
    hex.iter().try_fold(0, |unit, &digit| {
        Some((unit << 4) | char::from(digit).to_digit(16)? as u16)
    })
}

fn replace_unpaired_surrogates(body: &mut [u8]) -> bool {
    let mut changed = false;
    let mut offset = 0;
    while let Some(backslash) = body[offset..].iter().position(|&byte| byte == b'\\') {
        offset += backslash;
        let tail = &mut body[offset..];
        match escaped_unit(tail) {
            Some(0xd800..=0xdbff) if matches!(escaped_unit(&tail[6..]), Some(0xdc00..=0xdfff)) => {
                offset += 12;
            }
            Some(0xd800..=0xdfff) => {
                tail[..6].copy_from_slice(b"\\ufffd");
                offset += 6;
                changed = true;
            }
            _ => offset += tail.len().min(2),
        }
    }
    changed
}

fn attachment_type(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

fn body_route(id: &str) -> Result<String> {
    Ok(format!("{}/body", message_route(id)?))
}

fn message_route(id: &str) -> Result<String> {
    Ok(format!("messages/{}", segment(id)?))
}

fn draft_route(account: &str, id: Option<&str>) -> Result<String> {
    let root = format!("accounts/{}/drafts", segment(account)?);
    Ok(match id {
        Some(id) => format!("{root}/{}", segment(id)?),
        None => root,
    })
}

pub(crate) fn segment(id: &str) -> Result<String> {
    if matches!(id, "" | "." | "..") {
        return Err("Invalid message ID.".into());
    }
    let mut route = String::new();
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            route.push(char::from(byte));
        } else {
            write!(route, "%{byte:02X}").unwrap();
        }
    }
    Ok(route)
}

#[cfg(test)]
mod tests {
    use super::{MailAction, MailView, Summary, body_route};

    #[test]
    fn rendered_row_target_is_invalidated_by_refresh_or_account_change() {
        let message = |id: &str, account: &str| -> Summary {
            serde_json::from_value(serde_json::json!({
                "id": id, "accountId": account, "contentVersion": "v1", "sender": "Synthetic",
                "subject": "Subject", "preview": "", "date": 100, "unread": true,
                "archived": false, "inboxTab": "primary"
            }))
            .unwrap()
        };
        let mut messages = vec![message("first", "account"), message("second", "account")];
        let rows = vec![0, 1];
        let expected = ("first", "account");
        assert_eq!(
            super::row_target(&messages, &rows, 0, expected).unwrap().id,
            "first"
        );
        assert!(super::row_target(&messages, &[1, 0], 0, expected).is_none());
        messages[0].content_version = "v2".into();
        assert!(super::row_target(&messages, &rows, 0, expected).is_some());
        // Refresh inserts/reorders mail while the old row listener is queued.
        messages.swap(0, 1);
        assert!(super::row_target(&messages, &rows, 0, expected).is_none());
        messages[0] = message("first", "another-account");
        assert!(super::row_target(&messages, &rows, 0, expected).is_none());
        assert!(super::row_target(&messages, &[], 0, expected).is_none());
        assert!(super::row_target(&messages, &[100], 0, expected).is_none());
    }

    #[test]
    fn inbox_accepts_legacy_unpaired_utf16_in_previews() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            time::Duration,
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let api = super::MailApi::connect(port, "a".repeat(64)).unwrap();
        let start = r#"{"accounts":[],"mailCursor":"v1","mailMode":"snapshot","removedMailIds":[],"csrf":"fixture","syncing":false,"googleConfigured":false,"messages":[{"id":"mail","accountId":"account","contentVersion":"v1","sender":"Synthetic","subject":""#;
        let boundary = 2 * 1024 * 1024;
        let padding = boundary - start.len() - 3;
        let prefix = "a".repeat(padding);
        let end = r#"\ud83d\ude00 \\ud83d","preview":"preview\ud83d end\ude00","date":100,"unread":true,"archived":false,"inboxTab":"primary"}]}"#;
        let body = format!("{start}{prefix}{end}");
        let server = std::thread::spawn(move || {
            let valid = body.replace("preview\\ud83d end\\ude00", "preview\\ufffd end\\ufffd");
            for body in [&valid, &body, &body] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.starts_with("GET /api/state "));
                while !line.is_empty() && line != "\r\n" {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                }
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                let (before, after) = body.as_bytes().split_at(boundary);
                stream.write_all(before).unwrap();
                stream.write_all(after).unwrap();
            }
        });

        let original_snapshot = || {
            api.client
                .get(format!("http://127.0.0.1:{port}/api/state"))
                .header("X-Desktop-Token", &api.token)
                .call()
                .unwrap()
                .body_mut()
                .with_config()
                .limit(12 * 1024 * 1024)
                .read_json::<super::Snapshot>()
        };
        let control = original_snapshot().unwrap();
        let error = original_snapshot()
            .err()
            .expect("original parser should reject the lone surrogate");
        assert!(
            error.to_string().contains("unexpected end of hex escape"),
            "{error}"
        );
        let snapshot = api.snapshot();
        server.join().unwrap();
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot.messages[0].preview, "preview� end�");
        assert_eq!(snapshot.messages[0].subject, control.messages[0].subject);
        assert_eq!(
            snapshot.messages[0].subject.len(),
            padding + r"😀 \ud83d".len()
        );
        assert!(snapshot.messages[0].subject.ends_with(r"😀 \ud83d"));
    }

    #[test]
    fn logo_uses_the_authenticated_local_route_and_rejects_path_input() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let api =
            super::MailApi::connect(listener.local_addr().unwrap().port(), "a".repeat(64)).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
            assert!(request.starts_with("get /api/logo/github.com "));
            assert!(request.contains(&format!("x-desktop-token: {}\r\n", "a".repeat(64))));
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 4\r\nConnection: close\r\n\r\nlogo").unwrap();
        });
        assert!(api.logo("../../state").is_err());
        assert_eq!(
            api.logo("GitHub.com").unwrap(),
            ("image/png".into(), b"logo".to_vec())
        );
        server.join().unwrap();
    }

    #[test]
    fn outbox_edit_does_not_release_an_unsupported_calendar_draft() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            time::Duration,
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let api = super::MailApi {
            port: listener.local_addr().unwrap().port(),
            token: "fixture".into(),
            client: ureq::Agent::config_builder()
                .proxy(None)
                .timeout_global(Some(Duration::from_secs(2)))
                .build()
                .new_agent(),
        };
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            drop(listener);
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            assert!(request.starts_with("GET /api/accounts/account/drafts/draft "));
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                    break;
                }
            }
            let body = r#"{"id":"draft","accountId":"account","revision":1,"sendUnknown":false,"to":[],"subject":"Meeting","body":"Invite","invitation":{}}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        assert!(
            api.edit_outbox("csrf", "send", "account", "draft")
                .unwrap()
                .is_none()
        );
        server.join().unwrap();
    }

    #[test]
    fn cached_and_specialized_views_gate_actions_by_message_state() {
        let mut mail: Summary = serde_json::from_value(serde_json::json!({
            "id": "mail", "accountId": "account", "contentVersion": "v1", "sender": "Synthetic",
            "subject": "Subject", "preview": "", "date": 100, "unread": true,
            "archived": true, "inboxTab": "primary"
        }))
        .unwrap();
        let snooze = MailAction::Snooze { until: 200 };
        assert!(!MailView::Cached.allows(&mail, snooze, 100));
        assert!(!MailView::Cached.allows(&mail, MailAction::Archive, 100));
        assert!(MailView::Cached.allows(&mail, MailAction::Inbox, 100));
        mail.archived = false;
        assert!(MailView::Cached.allows(&mail, snooze, 100));
        mail.snoozed_until = Some(200);
        assert!(!MailView::Cached.allows(&mail, snooze, 100));
        assert!(!MailView::Cached.allows(&mail, MailAction::Unsnooze, 100));
        assert!(MailView::Snoozed.allows(&mail, MailAction::Unsnooze, 100));
        mail.direction = Some("sent".into());
        assert!(!MailView::Sent.allows(&mail, MailAction::Read, 100));
        assert!(MailView::Sent.allows(&mail, MailAction::Trash, 100));
    }

    #[test]
    fn inbox_categories_use_disjoint_server_tabs_and_existing_visibility_rules() {
        let mut mail: Summary = serde_json::from_value(serde_json::json!({
            "id": "mail", "accountId": "account", "contentVersion": "v1", "sender": "Synthetic",
            "subject": "Subject", "preview": "", "date": 100, "unread": true,
            "archived": false, "inboxTab": "transactions"
        }))
        .unwrap();
        for tab in MailView::INBOX {
            assert_eq!(tab.includes(&mail, 100), tab == MailView::Transactions);
        }
        mail.snoozed_until = Some(200);
        assert!(MailView::Snoozed.includes(&mail, 100));
        assert!(!MailView::Transactions.includes(&mail, 100));
        assert!(MailView::Transactions.includes(&mail, 200));
        mail.archived = true;
        assert!(MailView::Done.includes(&mail, 200));
        assert!(!MailView::Transactions.includes(&mail, 200));
        assert!(MailView::Cached.includes(&mail, 200));
        mail.archived = false;
        mail.handled = Some(serde::de::IgnoredAny);
        assert!(MailView::Handled.includes(&mail, 200));
        assert!(!MailView::Transactions.includes(&mail, 200));
        mail.direction = Some("sent".into());
        assert!(MailView::Sent.includes(&mail, 200));
        assert!(!MailView::Handled.includes(&mail, 200));
    }

    #[test]
    fn message_ids_are_single_opaque_segments() {
        assert_eq!(body_route("mail-123").unwrap(), "messages/mail-123/body");
        assert_eq!(
            body_route("abc:inbox/1%?#+é").unwrap(),
            "messages/abc%3Ainbox%2F1%25%3F%23%2B%C3%A9/body"
        );
        for id in ["", ".", ".."] {
            assert!(body_route(id).is_err());
        }
    }

    #[test]
    fn compose_reminders_match_the_synced_sent_copy_by_message_id() {
        let reminder: super::ReplyReminder = serde_json::from_str(
            r#"{"source":{"accountId":"a","id":"outbox-1","messageId":"<outbox-1@emc2.local>"},"dueAt":1}"#,
        )
        .unwrap();
        let sent = |account: &str, id: &str, message_id: Option<&str>| -> Summary {
            serde_json::from_value(serde_json::json!({
                "id": id, "accountId": account, "contentVersion": "v1", "sender": "Synthetic",
                "subject": "Hello", "preview": "", "date": 1, "unread": false, "archived": false,
                "inboxTab": "primary", "direction": "sent", "messageId": message_id,
            }))
            .unwrap()
        };
        assert!(reminder.is_for(&sent("a", "outbox-1", None)));
        assert!(reminder.is_for(&sent("a", "imap-9", Some("<outbox-1@emc2.local>"))));
        assert!(!reminder.is_for(&sent("b", "imap-9", Some("<outbox-1@emc2.local>"))));
        assert!(!reminder.is_for(&sent("a", "imap-9", Some("<other@emc2.local>"))));
        assert!(!reminder.is_for(&sent("a", "imap-9", None)));
        let copy = || {
            let mut copy = sent("a", "inbox-3", Some("<outbox-1@emc2.local>"));
            copy.direction = Some("received".into());
            copy
        };
        let synced = sent("a", "imap-9", Some("<outbox-1@emc2.local>"));
        assert_eq!(
            reminder.source_in(&[copy(), synced]),
            Some(1),
            "a self-cc'd Inbox copy gives way to the sent copy"
        );
        assert_eq!(
            reminder.source_in(&[copy()]),
            Some(0),
            "a Gmail send labelled SENT and INBOX arrives as received"
        );
    }

    #[test]
    fn settings_payloads_deserialize_service_shapes() {
        let compose: super::ComposePreferences = serde_json::from_value(serde_json::json!({
            "templates": [{ "id": "tpl-1", "name": "Intro", "subject": "Hi", "body": "Hello" }],
            "signatures": { "acc-1": "Best,\nAda" },
            "undoSendSeconds": 10
        }))
        .unwrap();
        assert_eq!(compose.templates.len(), 1);
        assert_eq!(
            compose.signatures.get("acc-1").map(String::as_str),
            Some("Best,\nAda")
        );
        assert_eq!(compose.undo_send_seconds, Some(10));

        let autopilot: super::InboxAutopilot = serde_json::from_value(serde_json::json!({
            "enabled": true,
            "tabs": ["promotions", "newsletters"]
        }))
        .unwrap();
        assert!(autopilot.enabled);
        assert_eq!(autopilot.tabs, vec!["promotions", "newsletters"]);

        let mcp: super::McpSettings = serde_json::from_value(serde_json::json!({
            "enabled": true,
            "allowSending": false,
            "token": "secret-token",
            "endpoint": "http://127.0.0.1:32145/mcp"
        }))
        .unwrap();
        assert!(mcp.enabled);
        assert!(!mcp.allow_sending);
        assert_eq!(mcp.endpoint.as_deref(), Some("http://127.0.0.1:32145/mcp"));

        let phone: super::PhoneAccessStatus = serde_json::from_value(serde_json::json!({
            "supported": true,
            "state": "ready",
            "canManage": true,
            "hasRoute": true,
            "url": "https://example.ts.net"
        }))
        .unwrap();
        assert!(phone.supported);
        assert_eq!(phone.state, "ready");
        assert!(phone.can_manage);
        assert!(phone.has_route);
        assert_eq!(phone.url.as_deref(), Some("https://example.ts.net"));

        let api = super::MailApi::connect(32145, "0".repeat(64)).unwrap();
        assert_eq!(
            api.oauth_redirect_uri("google"),
            "http://127.0.0.1:32145/api/oauth/google/callback"
        );
        assert_eq!(
            api.oauth_redirect_uri("microsoft"),
            "http://127.0.0.1:32145/api/oauth/microsoft/callback"
        );

        let privacy: super::PrivacyWords = serde_json::from_value(serde_json::json!({
            "hidden": ["Alex Rivera"],
            "visible": ["Acme Corp"]
        }))
        .unwrap();
        assert_eq!(privacy.hidden, vec!["Alex Rivera"]);
        assert_eq!(privacy.visible, vec!["Acme Corp"]);

        let summary: Summary = serde_json::from_value(serde_json::json!({
            "id": "m-cc",
            "accountId": "acc-1",
            "contentVersion": "v1",
            "sender": "Sender",
            "to": "Alex <alex@example.com>",
            "cc": "Alex Rivera <alex@example.com>",
            "subject": "Subject",
            "preview": "",
            "date": 100,
            "unread": false,
            "archived": false,
            "inboxTab": "primary"
        }))
        .unwrap();
        assert_eq!(
            summary.cc.as_deref(),
            Some("Alex Rivera <alex@example.com>")
        );
    }

    #[test]
    fn save_privacy_words_puts_payload_and_parses_response() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
            thread,
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            assert!(request_line.starts_with("PUT /api/privacy-words HTTP/1.1"));
            let mut content_length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    content_length = value.trim().parse().unwrap();
                }
            }
            let req_body = if content_length > 0 {
                let mut buf = vec![0u8; content_length];
                reader.read_exact(&mut buf).unwrap();
                String::from_utf8(buf).unwrap()
            } else {
                let mut collected = Vec::new();
                loop {
                    let mut size_line = String::new();
                    reader.read_line(&mut size_line).unwrap();
                    let size = usize::from_str_radix(size_line.trim(), 16).unwrap();
                    if size == 0 {
                        break;
                    }
                    let mut chunk = vec![0u8; size];
                    reader.read_exact(&mut chunk).unwrap();
                    collected.extend_from_slice(&chunk);
                    let mut crlf = [0u8; 2];
                    reader.read_exact(&mut crlf).unwrap();
                }
                String::from_utf8(collected).unwrap()
            };
            let parsed: super::PrivacyWords = serde_json::from_str(&req_body).unwrap();
            assert_eq!(parsed.hidden, vec!["Jane Doe"]);
            assert_eq!(parsed.visible, vec!["Acme Corp"]);
            let body = r#"{"hidden":["Jane Doe"],"visible":["Acme Corp"]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
        });

        let api = super::MailApi::connect(port, "a".repeat(64)).unwrap();
        let saved = api
            .save_privacy_words(
                "csrf-token",
                &super::PrivacyWords {
                    hidden: vec!["Jane Doe".into()],
                    visible: vec!["Acme Corp".into()],
                },
            )
            .unwrap();
        server.join().unwrap();
        assert_eq!(saved.hidden, vec!["Jane Doe"]);
        assert_eq!(saved.visible, vec!["Acme Corp"]);
    }

    #[test]
    fn account_endpoints_use_service_routes_and_empty_action_bodies() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
            time::Duration,
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let api = super::MailApi::connect(port, "a".repeat(64)).unwrap();
        let progress = r#"{"accountId":"a/b","folder":"sent","label":"Sent","status":"running","examined":4,"imported":2}"#;
        let responses = [
            ("200 OK", r#"{"ok":true}"#.to_owned()),
            ("200 OK", r#"{"ok":true}"#.to_owned()),
            ("202 Accepted", r#"{"status":"queued"}"#.to_owned()),
            (
                "200 OK",
                format!(
                    r#"{{"folders":[{progress},{{"accountId":"a/b","folder":"archive","label":"Archive","status":"idle","examined":0,"imported":0}}]}}"#
                ),
            ),
            ("200 OK", format!(r#"{{"progress":{progress}}}"#)),
            (
                "200 OK",
                r#"{"url":"/api/oauth/microsoft?launch=ticket"}"#.to_owned(),
            ),
            (
                "400 Bad Request",
                r#"{"error":"Account not found."}"#.to_owned(),
            ),
        ];
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                let mut length = 0;
                let mut csrf = false;
                let mut line = String::new();
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    csrf |= lower.starts_with("x-csrf-token: fixture");
                }
                let mut content = vec![0; length];
                reader.read_exact(&mut content).unwrap();
                seen.push((
                    request.split(' ').take(2).collect::<Vec<_>>().join(" "),
                    String::from_utf8(content).unwrap(),
                    csrf,
                ));
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            seen
        });

        api.rename_account("fixture", "a/b", "Work").unwrap();
        api.remove_account("fixture", "a/b").unwrap();
        api.reconnect_account("fixture", "a/b").unwrap();
        let folders = api.history_import("a/b").unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].label, "Sent");
        assert_eq!((folders[0].examined, folders[0].imported), (4, 2));
        assert_eq!(folders[1].status, "idle");
        let progress = api
            .history_import_action("fixture", "a/b", "sent", "stop")
            .unwrap();
        assert_eq!(progress.status, "running");
        assert!(
            api.microsoft_launch("fixture", Some("a/b"))
                .unwrap()
                .ends_with("/api/oauth/microsoft?launch=ticket")
        );
        assert_eq!(
            api.rename_account("fixture", "a/b", "Work")
                .unwrap_err()
                .to_string(),
            "Account not found."
        );
        assert!(
            api.history_import_action("fixture", "a/b", "inbox", "start")
                .is_err()
        );
        assert!(api.reconnect_account("fixture", "..").is_err());

        let seen = server.join().unwrap();
        let expected = [
            ("PATCH /api/accounts/a%2Fb", r#"{"name":"Work"}"#, true),
            ("DELETE /api/accounts/a%2Fb", "{}", true),
            ("POST /api/accounts/a%2Fb/reconnect", "{}", true),
            ("GET /api/accounts/a%2Fb/history-import", "", false),
            (
                "POST /api/accounts/a%2Fb/history-import/sent/stop",
                "{}",
                true,
            ),
            (
                "POST /api/oauth/microsoft/start",
                r#"{"accountId":"a/b"}"#,
                true,
            ),
            ("PATCH /api/accounts/a%2Fb", r#"{"name":"Work"}"#, true),
        ];
        assert_eq!(seen.len(), expected.len());
        for ((request, body, csrf), (want_request, want_body, want_csrf)) in
            seen.iter().zip(expected)
        {
            assert_eq!(request, want_request);
            if want_body.is_empty() {
                assert!(body.is_empty());
            } else {
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(body).unwrap(),
                    serde_json::from_str::<serde_json::Value>(want_body).unwrap()
                );
            }
            assert_eq!(*csrf, want_csrf);
        }

        let reminder_prefs: super::ReplyReminderPreferences =
            serde_json::from_value(serde_json::json!({
                "time": "14:30",
                "weekdaysOnly": true
            }))
            .unwrap();
        assert_eq!(reminder_prefs.time, "14:30");
        assert!(reminder_prefs.weekdays_only);
        assert!(super::ReplyReminderPreferences::is_valid_time("00:00"));
        assert!(super::ReplyReminderPreferences::is_valid_time("23:59"));
        assert!(!super::ReplyReminderPreferences::is_valid_time("24:00"));
        assert!(!super::ReplyReminderPreferences::is_valid_time("9:00"));
        assert!(!super::ReplyReminderPreferences::is_valid_time("09:60"));

        let auto_label: super::AutoLabel = serde_json::from_value(serde_json::json!({
            "id": "lbl-1",
            "accountId": "acc-1",
            "name": "CI failures",
            "match": { "kind": "filter", "query": "from:github.com subject:failed" },
            "tab": "updates",
            "except": "from:bot@example.com",
            "paused": false,
            "order": 0,
            "createdAt": 1700000000000i64,
            "revision": "rev-1"
        }))
        .unwrap();
        assert_eq!(auto_label.name, "CI failures");
        assert_eq!(auto_label.tab.as_deref(), Some("updates"));
        assert_eq!(
            auto_label.match_rule,
            super::AutoLabelMatch::Filter {
                query: "from:github.com subject:failed".to_owned()
            }
        );
        let def_json = serde_json::to_value(auto_label.definition()).unwrap();
        assert_eq!(def_json["match"]["kind"], "filter");
        assert_eq!(def_json["except"], "from:bot@example.com");

        let run: super::AutoLabelRun = serde_json::from_value(serde_json::json!({
            "id": "run-1",
            "accountId": "acc-1",
            "labelId": "lbl-1",
            "count": 3,
            "at": 1700000005000i64,
            "undoneAt": null
        }))
        .unwrap();
        assert_eq!(run.count, 3);
        assert_eq!(run.undone_at, None);

        let preview: super::AutoLabelPreview = serde_json::from_value(serde_json::json!({
            "token": "tok-1",
            "examined": 10,
            "matches": [{ "id": "m-1", "subject": "Build failed" }],
            "changes": [{ "id": "m-1", "subject": "Build failed", "date": 1700000000000i64 }]
        }))
        .unwrap();
        assert_eq!(preview.examined, 10);
        assert_eq!(preview.matches.len(), 1);
        assert_eq!(preview.changes.len(), 1);
    }

    #[test]
    fn auto_label_and_reminder_api_wrappers_hit_expected_routes() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut requests = Vec::new();
            for response_body in [
                r#"{"time":"08:30","weekdaysOnly":true}"#,
                r#"{"token":"tok-1","examined":5,"matches":[{"id":"m1","subject":"Hi"}],"changes":[]}"#,
                r#"{"id":"lbl-1","accountId":"acc-1","name":"Receipts","match":{"kind":"filter","query":"receipt"},"tab":null,"paused":false,"order":0,"createdAt":1,"revision":"rev-1"}"#,
                r#"{"ok":true}"#,
                r#"{"ok":true}"#,
                r#"{"ok":true}"#,
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut chunk = [0u8; 1024];
                let mut header_end = None;
                let mut content_length = 0usize;
                loop {
                    let n = stream.read(&mut chunk).unwrap();
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&chunk[..n]);
                    if header_end.is_none()
                        && let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        let end = pos + 4;
                        header_end = Some(end);
                        let headers = String::from_utf8_lossy(&raw[..end]);
                        for line in headers.lines() {
                            if let Some((name, val)) = line.split_once(':')
                                && name.eq_ignore_ascii_case("content-length")
                            {
                                content_length = val.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && raw.len() >= end + content_length
                    {
                        break;
                    }
                }
                let raw_str = String::from_utf8_lossy(&raw);
                let first_line = raw_str.lines().next().unwrap_or("").to_owned();
                requests.push(first_line);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response_body.len(),
                    response_body
                );
                stream.write_all(reply.as_bytes()).unwrap();
                stream.flush().unwrap();
                let _ = stream.shutdown(std::net::Shutdown::Write);
            }
            requests
        });

        let api = super::MailApi::connect(port, "0".repeat(64)).unwrap();
        let prefs = api
            .save_reply_reminder_preferences(
                "csrf-1",
                &super::ReplyReminderPreferences {
                    time: "08:30".to_owned(),
                    weekdays_only: true,
                },
            )
            .unwrap();
        assert_eq!(prefs.time, "08:30");
        assert!(prefs.weekdays_only);

        let def = super::AutoLabelDefinition {
            account_id: "acc-1".to_owned(),
            name: "Receipts".to_owned(),
            match_rule: super::AutoLabelMatch::Filter {
                query: "receipt".to_owned(),
            },
            tab: None,
            except: None,
        };
        let preview = api.preview_auto_label("csrf-1", &def, None, false).unwrap();
        assert_eq!(preview.token, "tok-1");

        let saved = api.save_auto_label("csrf-1", "tok-1", true).unwrap();
        assert_eq!(saved.id, "lbl-1");

        api.control_auto_label("csrf-1", "lbl-1", "rev-1", "pause", 0)
            .unwrap();
        api.delete_auto_label("csrf-1", "lbl-1", "rev-1").unwrap();
        api.undo_auto_label_run("csrf-1", "run-1", "acc-1").unwrap();

        let requests = server.join().unwrap();
        assert_eq!(
            requests,
            vec![
                "PUT /api/reply-reminders/preferences HTTP/1.1",
                "POST /api/auto-labels/preview HTTP/1.1",
                "POST /api/auto-labels HTTP/1.1",
                "PATCH /api/auto-labels/lbl-1/control HTTP/1.1",
                "DELETE /api/auto-labels/lbl-1 HTTP/1.1",
                "POST /api/auto-label-runs/run-1/undo HTTP/1.1",
            ]
        );

        let provider: super::AgentProviderSettings = serde_json::from_value(serde_json::json!({
            "provider": "openai",
            "baseURL": "https://api.openai.com/v1",
            "model": "gpt-4.1-mini",
            "hasKey": true,
            "revision": "rev-1"
        }))
        .unwrap();
        assert_eq!(provider.provider, "openai");
        assert_eq!(provider.base_url, "https://api.openai.com/v1");
        assert_eq!(provider.model, "gpt-4.1-mini");
        assert!(provider.has_key);
        assert_eq!(provider.revision, "rev-1");

        let automation: super::AgentAutomationSettings =
            serde_json::from_value(serde_json::json!({
                "agentId": "ag-1",
                "enabled": true,
                "scope": "important",
                "instruction": "Keep replies brief.",
                "dailyLimit": 20,
                "revision": "rev-2",
                "count": 3
            }))
            .unwrap();
        assert_eq!(automation.agent_id, "ag-1");
        assert!(automation.enabled);
        assert_eq!(automation.scope, "important");
        assert_eq!(automation.daily_limit, 20);
        assert_eq!(automation.count, Some(3));

        let preview: super::BackupPreview = serde_json::from_value(serde_json::json!({
            "manifest": {
                "formatVersion": 1,
                "appVersion": "0.5.2",
                "createdAt": "2026-12-13T10:00:00Z",
                "counts": { "commitment": 4, "rule": 2 }
            },
            "added": { "commitment": 3, "rule": 2 },
            "skipped": { "commitment": 1, "rule": 0 },
            "missingAccounts": 0,
            "inboxSkipped": { "account": 0, "message": 1, "local": 0, "limit": 0, "filter": 0 },
            "previewToken": "tok-abc"
        }))
        .unwrap();
        assert_eq!(preview.manifest.app_version, "0.5.2");
        assert_eq!(preview.manifest.counts.get("commitment"), Some(&4));
        assert_eq!(preview.added.get("commitment"), Some(&3));
        assert_eq!(preview.skipped.get("commitment"), Some(&1));
        assert!(preview.inbox_skipped.any());
        assert_eq!(preview.inbox_skipped.message, 1);
        assert_eq!(preview.preview_token, "tok-abc");
    }
}
