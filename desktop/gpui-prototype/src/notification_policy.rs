//! Per-account new-mail notification policy served by the Rust mail service.

use serde::{Deserialize, Serialize};

use crate::mail::{MailApi, Result, Summary, segment};

/// Most sender or conversation exceptions the service accepts per account.
pub const EXCEPTION_LIMIT: usize = 50;

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum NotificationMode {
    All,
    Attention,
    Off,
}

impl NotificationMode {
    pub const ALL: [Self; 3] = [Self::All, Self::Attention, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All mail",
            Self::Attention => "Needs attention",
            Self::Off => "Off",
        }
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QuietHours {
    pub start: String,
    pub end: String,
    pub time_zone: String,
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ThreadKind {
    Provider,
    Message,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Eq, Debug)]
pub struct ThreadException {
    pub kind: ThreadKind,
    pub id: String,
}

impl ThreadException {
    /// The conversation rule for a cached message: provider thread first, then the
    /// root of its `References` chain, then its parent, then its own Message-ID.
    pub fn for_summary(mail: &Summary) -> Option<Self> {
        if let Some(id) = mail.thread_id.as_deref().filter(|id| valid_thread_id(id)) {
            return Some(Self {
                kind: ThreadKind::Provider,
                id: id.to_owned(),
            });
        }
        mail.references
            .as_ref()
            .and_then(|refs| refs.first())
            .or(mail.in_reply_to.as_ref())
            .or(mail.message_id.as_ref())
            .filter(|id| valid_thread_id(id))
            .map(|id| Self {
                kind: ThreadKind::Message,
                id: id.clone(),
            })
    }
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPolicy {
    pub mode: NotificationMode,
    pub quiet_hours: Option<QuietHours>,
    #[serde(default)]
    pub senders: Vec<String>,
    #[serde(default)]
    pub threads: Vec<ThreadException>,
}

impl Default for NotificationPolicy {
    fn default() -> Self {
        Self {
            mode: NotificationMode::All,
            quiet_hours: None,
            senders: Vec::new(),
            threads: Vec::new(),
        }
    }
}

/// Partial update for `PATCH /api/accounts/{id}/notification-policy`; omitted fields stay.
#[derive(Serialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PolicyPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<NotificationMode>,
    /// `Some(None)` clears quiet hours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet_hours: Option<Option<QuietHours>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub senders: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threads: Option<Vec<ThreadException>>,
}

impl PolicyPatch {
    /// The policy as it would read after the service accepts this patch.
    pub fn apply_to(&self, policy: &mut NotificationPolicy) {
        if let Some(mode) = self.mode {
            policy.mode = mode;
        }
        if let Some(hours) = &self.quiet_hours {
            policy.quiet_hours = hours.clone();
        }
        if let Some(senders) = &self.senders {
            policy.senders = senders.clone();
        }
        if let Some(threads) = &self.threads {
            policy.threads = threads.clone();
        }
    }
}

pub fn policy_route(account_id: &str) -> Result<String> {
    Ok(format!(
        "accounts/{}/notification-policy",
        segment(account_id)?
    ))
}

impl MailApi {
    pub fn notification_policy(&self, account_id: &str) -> Result<NotificationPolicy> {
        self.get(&policy_route(account_id)?, &[])
    }

    pub fn patch_notification_policy(
        &self,
        csrf: &str,
        account_id: &str,
        patch: &PolicyPatch,
    ) -> Result<NotificationPolicy> {
        self.write("PATCH", &policy_route(account_id)?, csrf, patch)
    }
}

/// `HH:MM` on a 24-hour clock, matching the service's quiet-hours check.
pub fn valid_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 5
        && bytes[2] == b':'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 2 || b.is_ascii_digit())
        && value[..2].parse::<u8>().is_ok_and(|hour| hour < 24)
        && value[3..].parse::<u8>().is_ok_and(|minute| minute < 60)
}

/// Lower-cased sender address when it looks like one complete email address.
pub fn normalize_sender(input: &str) -> Option<String> {
    let value = input.trim().to_lowercase();
    let (local, domain) = value.split_once('@')?;
    let valid = value.len() <= 254
        && !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !value.chars().any(|c| c.is_whitespace() || c.is_control());
    valid.then_some(value)
}

fn valid_thread_id(id: &str) -> bool {
    (1..=998).contains(&id.chars().count())
        && !id.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// IANA zone name from a `/etc/localtime`-style link target such as
/// `/usr/share/zoneinfo/Asia/Dubai` or `/var/db/timezone/zoneinfo/Europe/Paris`.
pub fn zone_from_link(target: &str) -> Option<String> {
    let (_, zone) = target.rsplit_once("zoneinfo/")?;
    let zone = zone.trim_matches('/');
    (!zone.is_empty() && !zone.starts_with(['+', '-']) && !zone.contains(".."))
        .then(|| zone.to_owned())
}

/// Best-effort local IANA zone for new quiet hours; the service validates it.
pub fn local_time_zone() -> String {
    std::env::var("TZ")
        .ok()
        .map(|tz| tz.trim_start_matches(':').to_owned())
        .and_then(|tz| {
            zone_from_link(&tz).or_else(|| {
                (tz == "UTC" || (tz.contains('/') && !tz.starts_with('/'))).then_some(tz)
            })
        })
        .or_else(|| {
            std::fs::read_link("/etc/localtime")
                .ok()
                .and_then(|path| zone_from_link(&path.to_string_lossy()))
        })
        .unwrap_or_else(|| "UTC".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(
        thread: Option<&str>,
        references: Option<&[&str]>,
        message: Option<&str>,
    ) -> Summary {
        reply(thread, references, None, message)
    }

    fn reply(
        thread: Option<&str>,
        references: Option<&[&str]>,
        parent: Option<&str>,
        message: Option<&str>,
    ) -> Summary {
        serde_json::from_value(serde_json::json!({
            "id": "m1", "accountId": "acc-1", "contentVersion": "v1", "sender": "Synthetic",
            "subject": "Subject", "preview": "", "date": 100, "unread": true,
            "archived": false, "inboxTab": "primary",
            "threadId": thread, "references": references, "inReplyTo": parent,
            "messageId": message
        }))
        .unwrap()
    }

    #[test]
    fn policy_deserializes_service_shape_and_default() {
        let policy: NotificationPolicy = serde_json::from_value(serde_json::json!({
            "mode": "attention",
            "quietHours": { "start": "22:00", "end": "07:00", "timeZone": "Europe/Paris" },
            "senders": ["alerts@example.com"],
            "threads": [{ "kind": "provider", "id": "t-1" }, { "kind": "message", "id": "<a@example.com>" }]
        }))
        .unwrap();
        assert_eq!(policy.mode, NotificationMode::Attention);
        assert_eq!(
            policy.quiet_hours,
            Some(QuietHours {
                start: "22:00".into(),
                end: "07:00".into(),
                time_zone: "Europe/Paris".into(),
            })
        );
        assert_eq!(policy.senders, ["alerts@example.com"]);
        assert_eq!(policy.threads[1].kind, ThreadKind::Message);

        let fresh: NotificationPolicy = serde_json::from_value(serde_json::json!({
            "mode": "all", "quietHours": null, "senders": [], "threads": []
        }))
        .unwrap();
        assert_eq!(fresh, NotificationPolicy::default());
    }

    #[test]
    fn patch_serializes_only_changed_fields() {
        let mode = PolicyPatch {
            mode: Some(NotificationMode::Off),
            ..PolicyPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&mode).unwrap(),
            serde_json::json!({ "mode": "off" })
        );

        let clear = PolicyPatch {
            quiet_hours: Some(None),
            ..PolicyPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&clear).unwrap(),
            serde_json::json!({ "quietHours": null })
        );

        let full = PolicyPatch {
            quiet_hours: Some(Some(QuietHours {
                start: "21:30".into(),
                end: "06:15".into(),
                time_zone: "UTC".into(),
            })),
            senders: Some(vec!["a@example.com".into()]),
            threads: Some(vec![ThreadException {
                kind: ThreadKind::Provider,
                id: "t-9".into(),
            }]),
            ..PolicyPatch::default()
        };
        assert_eq!(
            serde_json::to_value(&full).unwrap(),
            serde_json::json!({
                "quietHours": { "start": "21:30", "end": "06:15", "timeZone": "UTC" },
                "senders": ["a@example.com"],
                "threads": [{ "kind": "provider", "id": "t-9" }]
            })
        );
        assert_eq!(
            serde_json::to_value(PolicyPatch::default()).unwrap(),
            serde_json::json!({})
        );
    }

    #[test]
    fn patch_applies_like_the_service() {
        let mut policy = NotificationPolicy {
            senders: vec!["keep@example.com".into()],
            ..NotificationPolicy::default()
        };
        PolicyPatch {
            mode: Some(NotificationMode::Attention),
            quiet_hours: Some(Some(QuietHours {
                start: "22:00".into(),
                end: "07:00".into(),
                time_zone: "UTC".into(),
            })),
            ..PolicyPatch::default()
        }
        .apply_to(&mut policy);
        assert_eq!(policy.mode, NotificationMode::Attention);
        assert!(policy.quiet_hours.is_some());
        assert_eq!(policy.senders, ["keep@example.com"]);
        PolicyPatch {
            quiet_hours: Some(None),
            ..PolicyPatch::default()
        }
        .apply_to(&mut policy);
        assert_eq!(policy.quiet_hours, None);
    }

    #[test]
    fn route_encodes_the_account_id() {
        assert_eq!(
            policy_route("acc 1/x").unwrap(),
            "accounts/acc%201%2Fx/notification-policy"
        );
        assert!(policy_route("..").is_err());
    }

    #[test]
    fn quiet_hour_times_and_senders_are_checked() {
        for good in ["00:00", "07:05", "23:59"] {
            assert!(valid_time(good), "{good}");
        }
        for bad in ["24:00", "7:00", "07:60", "07-00", "", "0700", "ab:cd"] {
            assert!(!valid_time(bad), "{bad}");
        }
        assert_eq!(
            normalize_sender("  Alerts@Example.COM "),
            Some("alerts@example.com".into())
        );
        for bad in [
            "",
            "alerts",
            "@example.com",
            "a@b",
            "a@@b.com",
            "a b@c.com",
            "a@.com",
        ] {
            assert_eq!(normalize_sender(bad), None, "{bad}");
        }
    }

    #[test]
    fn conversation_rule_prefers_provider_thread_then_references_root() {
        assert_eq!(
            ThreadException::for_summary(&summary(Some("t-1"), Some(&["<r@x>"]), Some("<m@x>"))),
            Some(ThreadException {
                kind: ThreadKind::Provider,
                id: "t-1".into()
            })
        );
        assert_eq!(
            ThreadException::for_summary(&summary(
                None,
                Some(&["<root@x>", "<b@x>"]),
                Some("<m@x>")
            )),
            Some(ThreadException {
                kind: ThreadKind::Message,
                id: "<root@x>".into()
            })
        );
        assert_eq!(
            ThreadException::for_summary(&summary(Some("has space"), None, Some("<m@x>"))),
            Some(ThreadException {
                kind: ThreadKind::Message,
                id: "<m@x>".into()
            })
        );
        assert_eq!(
            ThreadException::for_summary(&summary(None, None, None)),
            None
        );
    }

    #[test]
    fn zone_names_come_from_zoneinfo_links() {
        assert_eq!(
            zone_from_link("/usr/share/zoneinfo/Asia/Dubai").as_deref(),
            Some("Asia/Dubai")
        );
        assert_eq!(
            zone_from_link("/var/db/timezone/zoneinfo/America/Argentina/Buenos_Aires").as_deref(),
            Some("America/Argentina/Buenos_Aires")
        );
        assert_eq!(zone_from_link("/etc/localtime"), None);
        assert_eq!(zone_from_link("/usr/share/zoneinfo/"), None);
    }
}
