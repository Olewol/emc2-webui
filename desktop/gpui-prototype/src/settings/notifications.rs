use std::{
    fs,
    path::{Path, PathBuf},
};

use emc2_gpui_prototype::{
    notification_policy::{
        EXCEPTION_LIMIT, NotificationMode, NotificationPolicy, PolicyPatch, QuietHours,
        ThreadException, local_time_zone, normalize_sender, valid_time,
    },
    sidebar_layout::{NoticeDuration, NoticePosition, NotificationPrefs, NotificationSound},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme};

use super::{
    ActionKind, SettingsField, compact_button, section_heading, segment_tab, segmented_group,
    setting_row, settings_card, switch,
};

const AUDIO_TYPES: [&str; 3] = ["wav", "mp3", "ogg"];
const AUDIO_LIMIT: u64 = 2 * 1024 * 1024;
const CONVERSATION_MATCHES: usize = 6;

/// Account policy editor and local delivery state for Settings > Notifications.
#[derive(Default)]
pub(crate) struct NotificationSettings {
    pub account: Option<String>,
    pub policies: std::collections::BTreeMap<String, NotificationPolicy>,
    pub loading: std::collections::BTreeSet<String>,
    pub load_failed: std::collections::BTreeSet<String>,
    pub saving: bool,
    pub quiet_start: String,
    pub quiet_end: String,
    pub quiet_zone: String,
    pub sender: String,
    pub conversation: String,
    pub exceptions_open: bool,
    pub audio_help_open: bool,
    pub preview_open: bool,
    pub custom_audio: bool,
    pub audio_busy: bool,
}

/// Audio type from the file's leading bytes, matching the Electron import check.
fn audio_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        Some("wav")
    } else if bytes.starts_with(b"OggS") {
        Some("ogg")
    } else if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] & 0xe0 == 0xe0)
    {
        Some("mp3")
    } else {
        None
    }
}

/// Copies a chosen WAV, MP3 or Ogg file up to 2 MB beside the profile's preferences.
/// The previous custom sound is only removed once the new one is in place.
fn import_audio(source: &Path, preference: &Path) -> Result<(), String> {
    source
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|value| AUDIO_TYPES.contains(&value.as_str()))
        .ok_or("Choose a WAV, MP3 or Ogg audio file.")?;
    let size = fs::metadata(source)
        .map_err(|_| "The audio file could not be read.")?
        .len();
    if size == 0 || size > AUDIO_LIMIT {
        return Err("Choose an audio file up to 2 MB.".into());
    }
    let bytes = fs::read(source).map_err(|_| "The audio file could not be read.")?;
    let extension = audio_kind(&bytes).ok_or("Choose a WAV, MP3 or Ogg audio file.")?;
    let staged = audio_path(preference, "tmp");
    let target = audio_path(preference, extension);
    let saved = staged
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&staged, bytes))
        .and_then(|()| fs::rename(&staged, &target));
    if saved.is_err() {
        let _ = fs::remove_file(&staged);
        return Err("The audio file could not be saved.".into());
    }
    remove_audio_except(preference, Some(extension))
}

fn remove_audio(preference: &Path) -> Result<(), String> {
    remove_audio_except(preference, None)
}

fn remove_audio_except(preference: &Path, keep: Option<&str>) -> Result<(), String> {
    for extension in AUDIO_TYPES
        .into_iter()
        .filter(|extension| Some(*extension) != keep)
    {
        match fs::remove_file(audio_path(preference, extension)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err("The custom audio could not be removed.".into());
            }
            _ => {}
        }
    }
    Ok(())
}

fn audio_path(preference: &Path, extension: &str) -> PathBuf {
    preference.with_file_name(format!("gpui-notification-sound.{extension}"))
}

fn has_audio(preference: &Path) -> bool {
    AUDIO_TYPES
        .iter()
        .any(|extension| audio_path(preference, extension).is_file())
}

/// Plain-text body a new-mail notice would show for these preferences.
fn notice_text(prefs: &NotificationPrefs, privacy: bool) -> String {
    let parts: Vec<&str> = [
        (prefs.sender, "Sample sender"),
        (prefs.subject, "Sample subject"),
        (prefs.preview, "A short sample email preview."),
    ]
    .into_iter()
    .filter_map(|(on, text)| on.then_some(text))
    .collect();
    if privacy || parts.is_empty() {
        "1 new unread email.".into()
    } else {
        parts.join("\n")
    }
}

fn quiet_hours_error(start: &str, end: &str, zone: &str) -> Option<&'static str> {
    if !valid_time(start) || !valid_time(end) {
        Some("Enter both quiet-hour times as HH:MM, for example 22:00.")
    } else if start == end {
        Some("Choose different start and end times.")
    } else if zone.trim().is_empty() {
        Some("Enter a time zone, for example Europe/Paris or UTC.")
    } else {
        None
    }
}

impl Inbox {
    fn notification_account(&self) -> Option<String> {
        let accounts = self.rail_accounts();
        let chosen = self.settings_pages.notifications.account.as_deref();
        accounts
            .iter()
            .find(|account| Some(account.id.as_str()) == chosen)
            .or(accounts.first())
            .map(|account| account.id.clone())
    }

    pub(super) fn load_notification_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_pages.notifications.custom_audio =
            self.preference.as_deref().is_some_and(has_audio);
        if let Some(account) = self.notification_account() {
            self.fetch_notification_policy(account, cx);
        }
    }

    fn select_notification_account(&mut self, account: String, cx: &mut Context<Self>) {
        let state = &mut self.settings_pages.notifications;
        state.account = Some(account.clone());
        state.sender.clear();
        state.conversation.clear();
        self.settings_pages.active_field = None;
        self.settings_pages.clear_feedback();
        self.seed_quiet_hours(&account);
        self.fetch_notification_policy(account, cx);
        cx.notify();
    }

    fn seed_quiet_hours(&mut self, account: &str) {
        let state = &mut self.settings_pages.notifications;
        let hours = state
            .policies
            .get(account)
            .and_then(|policy| policy.quiet_hours.clone());
        state.quiet_start = hours.as_ref().map_or("22:00".into(), |h| h.start.clone());
        state.quiet_end = hours.as_ref().map_or("07:00".into(), |h| h.end.clone());
        state.quiet_zone = hours.map_or_else(local_time_zone, |h| h.time_zone);
    }

    fn fetch_notification_policy(&mut self, account: String, cx: &mut Context<Self>) {
        let state = &mut self.settings_pages.notifications;
        if state.policies.contains_key(&account) || !state.loading.insert(account.clone()) {
            return;
        }
        state.load_failed.remove(&account);
        let api = self.api.clone();
        let id = account.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.notification_policy(&id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let state = &mut inbox.settings_pages.notifications;
                state.loading.remove(&account);
                match result {
                    Ok(policy) => {
                        state.policies.insert(account.clone(), policy);
                        if inbox.notification_account().as_deref() == Some(account.as_str()) {
                            inbox.seed_quiet_hours(&account);
                        }
                    }
                    Err(_) => {
                        state.load_failed.insert(account);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_notification_policy(
        &mut self,
        account: String,
        patch: PolicyPatch,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        let state = &mut self.settings_pages.notifications;
        if state.saving {
            return;
        }
        let Some(policy) = state.policies.get_mut(&account) else {
            return;
        };
        let previous = policy.clone();
        let schedule_changed = patch.quiet_hours.is_some();
        patch.apply_to(policy);
        state.saving = true;
        self.settings_pages.clear_feedback();
        cx.notify();
        let api = self.api.clone();
        let id = account.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.patch_notification_policy(&csrf, &id, &patch) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let pages = &mut inbox.settings_pages;
                pages.notifications.saving = false;
                match result {
                    Ok(saved) => {
                        pages.notifications.policies.insert(account.clone(), saved);
                        pages.status = Some("Policy saved.".into());
                        if schedule_changed {
                            inbox.seed_quiet_hours(&account);
                        }
                    }
                    Err(error) => {
                        pages
                            .notifications
                            .policies
                            .insert(account.clone(), previous);
                        pages.error = Some(format!(
                            "Could not save this account’s notification policy. {error}"
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_quiet_hours(&mut self, account: String, cx: &mut Context<Self>) {
        let state = &self.settings_pages.notifications;
        if quiet_hours_error(&state.quiet_start, &state.quiet_end, &state.quiet_zone).is_some() {
            return;
        }
        let hours = QuietHours {
            start: state.quiet_start.clone(),
            end: state.quiet_end.clone(),
            time_zone: state.quiet_zone.trim().to_owned(),
        };
        self.settings_pages.active_field = None;
        self.save_notification_policy(
            account,
            PolicyPatch {
                quiet_hours: Some(Some(hours)),
                ..PolicyPatch::default()
            },
            cx,
        );
    }

    fn add_notification_sender(&mut self, account: String, cx: &mut Context<Self>) {
        let Some(policy) = self.settings_pages.notifications.policies.get(&account) else {
            return;
        };
        let Some(sender) = normalize_sender(&self.settings_pages.notifications.sender) else {
            self.settings_pages.error = Some("Enter one complete sender email address.".into());
            cx.notify();
            return;
        };
        let mut senders = policy.senders.clone();
        self.settings_pages.notifications.sender.clear();
        self.settings_pages.active_field = None;
        if senders.contains(&sender) || senders.len() >= EXCEPTION_LIMIT {
            cx.notify();
            return;
        }
        senders.push(sender);
        self.save_notification_policy(
            account,
            PolicyPatch {
                senders: Some(senders),
                ..PolicyPatch::default()
            },
            cx,
        );
    }

    fn update_notifications(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut NotificationPrefs),
    ) {
        edit(&mut self.sidebar.notifications);
        self.save_sidebar();
        cx.notify();
    }

    fn choose_notification_audio(&mut self, cx: &mut Context<Self>) {
        let Some(preference) = self.preference.clone() else {
            return;
        };
        if self.settings_pages.notifications.audio_busy {
            return;
        }
        self.settings_pages.notifications.audio_busy = true;
        self.settings_pages.clear_feedback();
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose audio file".into()),
        });
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => {
                        executor
                            .spawn(async move { import_audio(&path, &preference).map(|()| true) })
                            .await
                    }
                    None => Ok(false),
                },
                Ok(Ok(None)) => Ok(false),
                _ => Err("The file picker could not open.".to_owned()),
            };
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.notifications.audio_busy = false;
                match result {
                    Ok(true) => {
                        inbox.settings_pages.notifications.custom_audio = true;
                        inbox.update_notifications(cx, |prefs| {
                            prefs.sound = NotificationSound::Custom
                        });
                    }
                    Ok(false) => {}
                    Err(error) => inbox.settings_pages.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Deletes the custom audio file; with `reset` also restores every delivery default.
    fn remove_notification_audio(&mut self, reset: bool, cx: &mut Context<Self>) {
        if let Some(preference) = self.preference.as_deref()
            && let Err(error) = remove_audio(preference)
        {
            self.settings_pages.error = Some(error);
            cx.notify();
            return;
        }
        self.settings_pages.notifications.custom_audio = false;
        self.settings_pages.error = None;
        self.update_notifications(cx, |prefs| {
            if reset {
                *prefs = NotificationPrefs::default();
            } else if prefs.sound == NotificationSound::Custom {
                prefs.sound = NotificationSound::System;
            }
        });
        if reset {
            self.settings_pages.status = Some("Notification defaults restored.".into());
        }
    }

    pub(crate) fn notifications_section(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_heading("Account policies"))
            .child(self.notification_note(
                "These rules apply to both in-app and system new-mail notices. They do not change your inbox, unread counts, errors or send status.",
            ))
            .children(self.account_policy_cards(cx))
            .child(section_heading("Delivery and appearance"))
            .child(self.notification_note(
                "In-app notices appear inside Emc². Desktop new mail uses your operating system’s notifications. Each switch controls its own channel after the account policy is applied. Preferences are saved on this computer.",
            ))
            .child(settings_card(self.delivery_rows(cx)))
            .child(settings_card(self.desktop_rows(cx)))
            .when(self.settings_pages.notifications.preview_open, |section| {
                section.child(settings_card(self.notification_preview_rows()))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        compact_button(
                            "notif-preview",
                            "Preview notification",
                            ActionKind::Secondary,
                            true,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.settings_pages.notifications.preview_open = true;
                            cx.notify();
                        })),
                    )
                    .child(
                        compact_button(
                            "notif-reset",
                            "Reset notification defaults",
                            ActionKind::Secondary,
                            !self.settings_pages.notifications.audio_busy,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.remove_notification_audio(true, cx);
                        })),
                    ),
            )
    }

    fn notification_note(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(theme::PREVIEW_SIZE))
            .text_color(rgb(theme::palette().muted))
            .child(text.into())
    }

    fn account_policy_cards(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let accounts = self.rail_accounts();
        let Some(account_id) = self.notification_account() else {
            return vec![
                self.notification_note("Connect an account to set its notification policy."),
            ];
        };
        let state = &self.settings_pages.notifications;
        let mut cards = Vec::new();
        if accounts.len() > 1 {
            cards.push(settings_card(vec![setting_row(
                "Account",
                None,
                div().flex().flex_wrap().justify_end().gap_1().children(
                    accounts.iter().enumerate().map(|(index, account)| {
                        let id = account.id.clone();
                        super::toggle_chip(
                            SharedString::from(format!("notif-account-{index}")),
                            self.account_label(index, account),
                            id == account_id,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.select_notification_account(id.clone(), cx);
                        }))
                    }),
                ),
            )]));
        }
        let Some(policy) = state.policies.get(&account_id) else {
            let failed = state.load_failed.contains(&account_id);
            let id = account_id.clone();
            cards.push(settings_card(vec![if failed {
                setting_row(
                    "Could not load this account’s notification policy.",
                    None,
                    compact_button("notif-policy-retry", "Retry", ActionKind::Secondary, true)
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.fetch_notification_policy(id.clone(), cx);
                            cx.notify();
                        })),
                )
            } else {
                setting_row("Loading account policy…", None, div())
            }]));
            return cards;
        };
        let editable = !state.saving;
        let mut rows = vec![setting_row(
            "New-mail policy",
            Some("Needs attention alerts for new unread mail in Primary. Off blocks all new-mail alerts for this account, including exceptions.".into()),
            segmented_group(NotificationMode::ALL.into_iter().map(|mode| {
                let id = account_id.clone();
                let tab = segment_tab(
                    SharedString::from(format!("notif-mode-{mode:?}")),
                    mode.label(),
                    None,
                    policy.mode == mode,
                );
                if editable && policy.mode != mode {
                    tab.on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.save_notification_policy(
                            id.clone(),
                            PolicyPatch { mode: Some(mode), ..PolicyPatch::default() },
                            cx,
                        );
                    }))
                } else {
                    tab
                }
            })),
        )];
        let quiet_on = policy.quiet_hours.is_some();
        let id = account_id.clone();
        rows.push(setting_row(
            "Quiet hours",
            Some("Pause new-mail alerts for this account during these hours.".into()),
            switch("notif-quiet", quiet_on).on_click(cx.listener(move |inbox, _, _, cx| {
                if inbox.settings_pages.notifications.saving {
                    return;
                }
                let hours = (!quiet_on).then(|| QuietHours {
                    start: "22:00".into(),
                    end: "07:00".into(),
                    time_zone: local_time_zone(),
                });
                inbox.save_notification_policy(
                    id.clone(),
                    PolicyPatch {
                        quiet_hours: Some(hours),
                        ..PolicyPatch::default()
                    },
                    cx,
                );
            })),
        ));
        if let Some(saved) = &policy.quiet_hours {
            let field = |id: &'static str,
                         field: SettingsField,
                         value: &str,
                         hint: &'static str,
                         width: f32,
                         cx: &mut Context<Self>| {
                div()
                    .w(px(width))
                    .child(self.settings_text_box(id, field, value, hint, false, false, cx))
            };
            rows.push(setting_row(
                "From",
                None,
                field(
                    "notif-quiet-start",
                    SettingsField::QuietStart,
                    &state.quiet_start,
                    "22:00",
                    96.,
                    cx,
                ),
            ));
            rows.push(setting_row(
                "Until",
                None,
                field(
                    "notif-quiet-end",
                    SettingsField::QuietEnd,
                    &state.quiet_end,
                    "07:00",
                    96.,
                    cx,
                ),
            ));
            rows.push(setting_row(
                "Time zone",
                Some("IANA name such as Europe/Paris or UTC.".into()),
                field(
                    "notif-quiet-zone",
                    SettingsField::QuietTimeZone,
                    &state.quiet_zone,
                    "UTC",
                    220.,
                    cx,
                ),
            ));
            let error = quiet_hours_error(&state.quiet_start, &state.quiet_end, &state.quiet_zone);
            let changed = saved.start != state.quiet_start
                || saved.end != state.quiet_end
                || saved.time_zone != state.quiet_zone.trim();
            let id = account_id.clone();
            rows.push(setting_row(
                if changed {
                    "Unsaved quiet hours"
                } else {
                    "Quiet hours saved"
                },
                error.map(SharedString::from),
                compact_button(
                    "notif-quiet-save",
                    "Save quiet hours",
                    ActionKind::Primary,
                    editable && changed && error.is_none(),
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.save_quiet_hours(id.clone(), cx);
                })),
            ));
        }
        rows.push(setting_row(
            "Sender and conversation exceptions",
            Some("Exceptions bypass quiet hours and Needs attention, but not Off or the global channel switches.".into()),
            compact_button(
                "notif-exceptions-toggle",
                if state.exceptions_open { "Hide" } else { "Show" },
                ActionKind::Ghost,
                true,
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.settings_pages.notifications.exceptions_open ^= true;
                cx.notify();
            })),
        ));
        if state.exceptions_open {
            rows.extend(self.exception_rows(&account_id, policy, editable, cx));
        }
        if state.saving {
            rows.push(setting_row("Saving policy…", None, div()));
        }
        cards.push(settings_card(rows));
        cards
    }

    fn exception_rows(
        &self,
        account_id: &str,
        policy: &NotificationPolicy,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.settings.privacy {
            return vec![setting_row(
                "Turn off Privacy to view or edit exceptions.",
                None,
                div(),
            )];
        }
        let state = &self.settings_pages.notifications;
        let mut rows = Vec::new();
        let sender_room = policy.senders.len() < EXCEPTION_LIMIT;
        let id = account_id.to_owned();
        rows.push(setting_row(
            "Sender address",
            None,
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().w(px(240.)).child(self.settings_text_box(
                    "notif-sender-input",
                    SettingsField::NotificationSender,
                    &state.sender,
                    "alerts@example.com",
                    false,
                    false,
                    cx,
                )))
                .child(
                    compact_button(
                        "notif-sender-add",
                        "Add sender",
                        ActionKind::Secondary,
                        editable && sender_room && !state.sender.trim().is_empty(),
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.add_notification_sender(id.clone(), cx);
                    })),
                ),
        ));
        for (index, address) in policy.senders.iter().enumerate() {
            let id = account_id.to_owned();
            let remaining: Vec<String> = policy
                .senders
                .iter()
                .filter(|item| *item != address)
                .cloned()
                .collect();
            rows.push(setting_row(
                address.clone(),
                None,
                compact_button(
                    SharedString::from(format!("notif-sender-remove-{index}")),
                    "Remove",
                    ActionKind::Ghost,
                    editable,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.save_notification_policy(
                        id.clone(),
                        PolicyPatch {
                            senders: Some(remaining.clone()),
                            ..PolicyPatch::default()
                        },
                        cx,
                    );
                })),
            ));
        }
        let conversations = self.cached_conversations(account_id);
        rows.push(setting_row(
            "Conversation",
            Some("Search cached conversations to always alert for a thread.".into()),
            div().w(px(240.)).child(self.settings_text_box(
                "notif-conversation-input",
                SettingsField::NotificationConversation,
                &state.conversation,
                "Search cached conversations…",
                false,
                false,
                cx,
            )),
        ));
        let query = state.conversation.trim().to_lowercase();
        let thread_room = policy.threads.len() < EXCEPTION_LIMIT;
        if !query.is_empty() {
            let matches: Vec<_> = conversations
                .iter()
                .filter(|(rule, label)| {
                    !policy.threads.contains(rule) && label.to_lowercase().contains(&query)
                })
                .take(CONVERSATION_MATCHES)
                .collect();
            if matches.is_empty() {
                rows.push(setting_row("No matching conversations", None, div()));
            }
            for (index, (rule, label)) in matches.into_iter().enumerate() {
                let id = account_id.to_owned();
                let mut threads = policy.threads.clone();
                threads.push(rule.clone());
                rows.push(setting_row(
                    label.clone(),
                    None,
                    compact_button(
                        SharedString::from(format!("notif-thread-add-{index}")),
                        "Add",
                        ActionKind::Secondary,
                        editable && thread_room,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.settings_pages.notifications.conversation.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.save_notification_policy(
                            id.clone(),
                            PolicyPatch {
                                threads: Some(threads.clone()),
                                ..PolicyPatch::default()
                            },
                            cx,
                        );
                    })),
                ));
            }
        }
        for (index, rule) in policy.threads.iter().enumerate() {
            let id = account_id.to_owned();
            let remaining: Vec<ThreadException> = policy
                .threads
                .iter()
                .filter(|item| *item != rule)
                .cloned()
                .collect();
            let label = conversations
                .iter()
                .find(|(cached, _)| cached == rule)
                .map_or_else(
                    || format!("Saved conversation {}", index + 1),
                    |(_, label)| label.clone(),
                );
            rows.push(setting_row(
                label,
                None,
                compact_button(
                    SharedString::from(format!("notif-thread-remove-{index}")),
                    "Remove",
                    ActionKind::Ghost,
                    editable,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.save_notification_policy(
                        id.clone(),
                        PolicyPatch {
                            threads: Some(remaining.clone()),
                            ..PolicyPatch::default()
                        },
                        cx,
                    );
                })),
            ));
        }
        rows
    }

    /// Latest cached message per conversation rule for one account, newest first.
    fn cached_conversations(&self, account_id: &str) -> Vec<(ThreadException, String)> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut latest: Vec<(ThreadException, u64, String)> = Vec::new();
        for mail in snapshot
            .messages
            .iter()
            .filter(|mail| mail.account_id == account_id)
        {
            let Some(rule) = ThreadException::for_summary(mail) else {
                continue;
            };
            let subject = if mail.subject.trim().is_empty() {
                "No subject"
            } else {
                mail.subject.as_str()
            };
            let label = format!("{subject} — {}", mail.sender);
            match latest.iter_mut().find(|(cached, _, _)| *cached == rule) {
                Some(entry) if entry.1 < mail.date => *entry = (rule, mail.date, label),
                Some(_) => {}
                None => latest.push((rule, mail.date, label)),
            }
        }
        latest.sort_by(|a, b| b.1.cmp(&a.1));
        latest
            .into_iter()
            .map(|(rule, _, label)| (rule, label))
            .collect()
    }

    fn notification_switch(
        &self,
        id: &'static str,
        label: &'static str,
        on: bool,
        flip: fn(&mut NotificationPrefs),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        setting_row(
            label,
            None,
            switch(id, on).on_click(cx.listener(move |inbox, _, _, cx| {
                inbox.update_notifications(cx, flip);
            })),
        )
    }

    fn delivery_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let prefs = self.sidebar.notifications;
        vec![
            self.notification_switch(
                "notif-in-app",
                "In-app new mail",
                prefs.new_mail,
                |p| p.new_mail ^= true,
                cx,
            ),
            self.notification_switch(
                "notif-confirmations",
                "Action confirmations",
                prefs.confirmations,
                |p| p.confirmations ^= true,
                cx,
            ),
            setting_row(
                "Position",
                None,
                segmented_group(NoticePosition::ALL.into_iter().map(|position| {
                    segment_tab(
                        SharedString::from(format!("notif-position-{}", position.id())),
                        position.label(),
                        None,
                        prefs.position == position,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.update_notifications(cx, |p| p.position = position);
                    }))
                })),
            ),
            setting_row(
                "Duration",
                None,
                segmented_group(NoticeDuration::ALL.into_iter().map(|duration| {
                    segment_tab(
                        SharedString::from(format!("notif-duration-{}", duration.millis())),
                        duration.label(),
                        None,
                        prefs.duration == duration,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.update_notifications(cx, |p| p.duration = duration);
                    }))
                })),
            ),
        ]
    }

    fn desktop_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let prefs = self.sidebar.notifications;
        let state = &self.settings_pages.notifications;
        let custom = state.custom_audio;
        let busy = state.audio_busy;
        let mut rows = vec![
            self.notification_switch("notif-desktop", "Desktop new mail", prefs.desktop, |p| p.desktop ^= true, cx),
            self.notification_switch("notif-sender", "Show sender", prefs.sender, |p| p.sender ^= true, cx),
            self.notification_switch("notif-subject", "Show subject", prefs.subject, |p| p.subject ^= true, cx),
            self.notification_switch("notif-preview-text", "Show email preview", prefs.preview, |p| p.preview ^= true, cx),
            self.notification_switch("notif-open-mail", "Click to open the email", prefs.open_mail, |p| p.open_mail ^= true, cx),
            setting_row(
                "New-mail sound",
                None,
                segmented_group(NotificationSound::ALL.into_iter().map(|sound| {
                    let tab = segment_tab(
                        SharedString::from(format!("notif-sound-{}", sound.id())),
                        sound.label(),
                        None,
                        prefs.sound == sound,
                    );
                    if busy || (sound == NotificationSound::Custom && !custom) {
                        tab.opacity(0.5).cursor_default()
                    } else {
                        tab.on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.update_notifications(cx, |p| p.sound = sound);
                        }))
                    }
                })),
            ),
            setting_row(
                if custom { "Custom audio selected" } else { "Local audio file" },
                None,
                div()
                    .flex()
                    .gap_2()
                    .child(
                        compact_button(
                            "notif-audio-choose",
                            "Choose audio file",
                            ActionKind::Secondary,
                            self.preference.is_some() && !busy,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.choose_notification_audio(cx);
                        })),
                    )
                    .when(custom, |buttons| {
                        buttons.child(
                            compact_button("notif-audio-remove", "Remove audio", ActionKind::Ghost, !busy)
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.remove_notification_audio(false, cx);
                                })),
                        )
                    }),
            ),
            setting_row(
                "Audio file requirements",
                state.audio_help_open.then(|| {
                    "Choose a WAV, MP3 or Ogg file up to 2 MB. Playback stops after 30 seconds. Custom audio replaces the system sound, including while the window is hidden.".into()
                }),
                compact_button(
                    "notif-audio-help",
                    if state.audio_help_open { "Hide" } else { "Show" },
                    ActionKind::Ghost,
                    true,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.settings_pages.notifications.audio_help_open ^= true;
                    cx.notify();
                })),
            ),
        ];
        rows.shrink_to_fit();
        rows
    }

    fn notification_preview_rows(&self) -> Vec<AnyElement> {
        let prefs = self.sidebar.notifications;
        let privacy = self.settings.privacy;
        let any = prefs.new_mail || prefs.desktop;
        let on_off = |on: bool| if on { "On" } else { "Off" }.to_owned();
        let value = |text: String| {
            div()
                .flex_none()
                .text_size(px(theme::LABEL_SIZE))
                .text_color(rgb(theme::palette().muted))
                .child(text)
        };
        let details: Vec<&str> = [
            (prefs.sender, "Sender"),
            (prefs.subject, "Subject"),
            (prefs.preview, "Preview"),
        ]
        .into_iter()
        .filter_map(|(on, label)| on.then_some(label))
        .collect();
        let sound = if !any || prefs.sound == NotificationSound::Off {
            "Off"
        } else {
            prefs.sound.label()
        };
        vec![
            setting_row(
                if any {
                    "New-mail preview"
                } else {
                    "New-mail notifications are off"
                },
                any.then(|| notice_text(&prefs, privacy).into()),
                div(),
            ),
            setting_row(
                "In-app",
                None,
                value(if prefs.new_mail {
                    format!(
                        "{} · {}",
                        prefs.position.label(),
                        prefs.duration.label().to_lowercase()
                    )
                } else {
                    "Off".into()
                }),
            ),
            setting_row("Desktop", None, value(on_off(prefs.desktop))),
            setting_row("Sound", None, value(sound.into())),
            setting_row(
                "Details",
                None,
                value(if privacy {
                    "Hidden by privacy mode".into()
                } else if details.is_empty() {
                    "Hidden".into()
                } else {
                    details.join(", ")
                }),
            ),
            setting_row("Open email", None, value(on_off(prefs.open_mail))),
            setting_row("Confirmations", None, value(on_off(prefs.confirmations))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("emc2-notif-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn custom_audio_imports_replaces_and_removes() {
        let dir = scratch("audio");
        let preference = dir.join("profile").join("preferences");
        let wav = dir.join("chime.WAV");
        fs::write(&wav, b"RIFF0000WAVEfmt synthetic").unwrap();
        import_audio(&wav, &preference).unwrap();
        assert!(has_audio(&preference));
        assert!(audio_path(&preference, "wav").is_file());

        let ogg = dir.join("bell.ogg");
        fs::write(&ogg, b"OggS synthetic").unwrap();
        import_audio(&ogg, &preference).unwrap();
        assert!(!audio_path(&preference, "wav").exists());
        assert!(audio_path(&preference, "ogg").is_file());

        let fake = dir.join("fake.mp3");
        fs::write(&fake, b"not audio").unwrap();
        assert!(import_audio(&fake, &preference).is_err());
        assert!(audio_path(&preference, "ogg").is_file());

        remove_audio(&preference).unwrap();
        assert!(!has_audio(&preference));
        remove_audio(&preference).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_audio_rejects_wrong_type_size_or_missing_file() {
        let dir = scratch("reject");
        let preference = dir.join("preferences");
        let text = dir.join("notes.txt");
        fs::write(&text, b"hello").unwrap();
        assert!(import_audio(&text, &preference).is_err());
        let empty = dir.join("empty.mp3");
        fs::write(&empty, b"").unwrap();
        assert!(import_audio(&empty, &preference).is_err());
        let large = dir.join("large.mp3");
        fs::write(&large, vec![0_u8; AUDIO_LIMIT as usize + 1]).unwrap();
        assert!(import_audio(&large, &preference).is_err());
        assert!(import_audio(&dir.join("missing.wav"), &preference).is_err());
        assert!(!has_audio(&preference));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn audio_kind_reads_file_signatures() {
        assert_eq!(audio_kind(b"RIFF\0\0\0\0WAVEfmt "), Some("wav"));
        assert_eq!(audio_kind(b"RIFF\0\0\0\0AVI LIST"), None);
        assert_eq!(audio_kind(b"OggS\0"), Some("ogg"));
        assert_eq!(audio_kind(b"ID3\x04"), Some("mp3"));
        assert_eq!(audio_kind(&[0xff, 0xfb, 0x90]), Some("mp3"));
        assert_eq!(audio_kind(b"hello"), None);
        assert_eq!(audio_kind(b""), None);
    }

    #[test]
    fn notice_text_follows_detail_switches_and_privacy() {
        let mut prefs = NotificationPrefs::default();
        assert_eq!(notice_text(&prefs, false), "1 new unread email.");
        prefs.sender = true;
        prefs.preview = true;
        assert_eq!(
            notice_text(&prefs, false),
            "Sample sender\nA short sample email preview."
        );
        assert_eq!(notice_text(&prefs, true), "1 new unread email.");
    }

    #[test]
    fn quiet_hours_need_two_different_times_and_a_zone() {
        assert_eq!(quiet_hours_error("22:00", "07:00", "UTC"), None);
        assert!(quiet_hours_error("22:00", "22:00", "UTC").is_some());
        assert!(quiet_hours_error("25:00", "07:00", "UTC").is_some());
        assert!(quiet_hours_error("22:00", "07:00", " ").is_some());
    }
}
