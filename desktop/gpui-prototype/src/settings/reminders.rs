use emc2_gpui_prototype::mail::{MailView, ReplyReminderPreferences};
use gpui::{Context, Div, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, now_millis, theme};

use super::{
    ActionKind, SettingsField, compact_button, section_heading, setting_row, settings_card, switch,
};

impl Inbox {
    pub(crate) fn seed_reminder_preferences(&mut self) {
        if self.settings_pages.reminder_prefs_seeded {
            return;
        }
        if let Some(snapshot) = &self.snapshot {
            self.settings_pages.reminder_time_draft =
                snapshot.reply_reminder_preferences.time.clone();
            self.settings_pages.reminder_weekdays_draft =
                snapshot.reply_reminder_preferences.weekdays_only;
            self.settings_pages.reminder_prefs_seeded = true;
        }
    }

    fn save_reminder_preferences(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let time = self.settings_pages.reminder_time_draft.trim().to_owned();
        if !ReplyReminderPreferences::is_valid_time(&time) {
            self.settings_pages.error =
                Some("Enter a 24-hour time like 09:00 or 14:30.".to_owned());
            cx.notify();
            return;
        }
        let next = ReplyReminderPreferences {
            time,
            weekdays_only: self.settings_pages.reminder_weekdays_draft,
        };
        let previous = self
            .snapshot
            .as_ref()
            .map(|s| s.reply_reminder_preferences.clone())
            .unwrap_or_default();
        if let Some(snapshot) = &mut self.snapshot {
            snapshot.reply_reminder_preferences = next.clone();
        }
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.save_reply_reminder_preferences(&csrf, &next) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(saved) => {
                        inbox.settings_pages.reminder_time_draft = saved.time.clone();
                        inbox.settings_pages.reminder_weekdays_draft = saved.weekdays_only;
                        inbox.settings_pages.reminder_prefs_seeded = true;
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.reply_reminder_preferences = saved;
                        }
                        inbox.settings_pages.status =
                            Some("Follow-up reminder preferences saved.".to_owned());
                    }
                    Err(err) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.reply_reminder_preferences = previous;
                        }
                        inbox.settings_pages.error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn reminders_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let saved = self
            .snapshot
            .as_ref()
            .map(|s| s.reply_reminder_preferences.clone())
            .unwrap_or_default();
        let time_value = if self.settings_pages.reminder_prefs_seeded {
            self.settings_pages.reminder_time_draft.as_str()
        } else {
            saved.time.as_str()
        };
        let weekdays_only = if self.settings_pages.reminder_prefs_seeded {
            self.settings_pages.reminder_weekdays_draft
        } else {
            saved.weekdays_only
        };

        let now = now_millis();
        let reminders = self
            .snapshot
            .as_ref()
            .map_or(&[][..], |snapshot| &snapshot.reply_reminders);
        let waiting = reminders
            .iter()
            .filter(|reminder| reminder.waiting())
            .count();
        let due = reminders
            .iter()
            .filter(|reminder| reminder.due(now))
            .count();

        let prefs_card = settings_card(vec![
            setting_row(
                "Default reminder time",
                Some("24-hour time (HH:MM) used when scheduling new follow-up reminders.".into()),
                div().w(px(120.)).child(self.settings_text_box(
                    "reminder-default-time-input",
                    SettingsField::ReminderDefaultTime,
                    time_value,
                    "09:00",
                    false,
                    false,
                    cx,
                )),
            ),
            setting_row(
                "Weekdays only",
                Some("Move Saturday and Sunday follow-up reminders to Monday.".into()),
                switch("reminder-weekdays-only", weekdays_only).on_click(cx.listener(
                    |inbox, _, _, cx| {
                        inbox.seed_reminder_preferences();
                        inbox.settings_pages.reminder_weekdays_draft ^= true;
                        cx.notify();
                    },
                )),
            ),
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .justify_end()
                .child(
                    compact_button(
                        "reminder-prefs-save-btn",
                        "Save preferences",
                        ActionKind::Primary,
                        !busy,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            inbox.seed_reminder_preferences();
                            inbox.save_reminder_preferences(cx);
                        }
                    })),
                )
                .into_any_element(),
        ]);

        let waiting_card = settings_card(vec![
            setting_row(
                "Waiting for a reply",
                Some(SharedString::from(format!(
                    "{waiting} active · {due} due now"
                ))),
                div()
                    .flex_none()
                    .text_size(px(theme::LABEL_SIZE))
                    .text_color(rgb(palette.muted))
                    .child(format!("{waiting}")),
            ),
            setting_row(
                "Open Waiting",
                Some("Review threads you are waiting on.".into()),
                compact_button(
                    "settings-open-waiting",
                    "Open Waiting",
                    ActionKind::Secondary,
                    true,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.settings_page = None;
                    inbox.work_page = None;
                    inbox.drafts_page = false;
                    inbox.switch_view(MailView::Waiting, cx);
                })),
            ),
        ]);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(prefs_card)
            .child(section_heading("Active reminders"))
            .child(waiting_card)
    }
}
