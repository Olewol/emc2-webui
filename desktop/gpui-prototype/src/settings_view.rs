//! Settings shell layout (left section rail + right section content router).

use emc2_gpui_prototype::{
    settings_sections::{Group, Section},
    updates::{self, UpdateStatus},
};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    Inbox, now_millis,
    sidebar::rail_control,
    theme,
    ui::{
        ActionKind, action_button as account_action, card as settings_card, icon_button,
        keep_pointer_focus, setting_row, shortcut_hint, switch,
    },
};

const SETTINGS_SHORTCUT: &str = if cfg!(target_os = "macos") {
    "⌘,"
} else {
    "Ctrl+,"
};


impl Inbox {
    pub(crate) fn settings_view(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let rail = div()
            .id("settings-rail")
            .w(px(theme::SETTINGS_RAIL_WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .px_3()
            .py_4()
            .border_r_1()
            .border_color(rgb(palette.rule))
            .flex()
            .flex_col()
            .gap_4()
            .children(Group::ALL.into_iter().map(|group| {
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.muted))
                            .child(group.label()),
                    )
                    .children(group.sections().map(|item| {
                        keep_pointer_focus(rail_control(item.label(), item.icon(), item.label()))
                            .tab_index(0)
                            .border_1()
                            .focus(theme::focus_ring)
                            .when(item == section, |row| {
                                row.bg(rgba(palette.nav_selected))
                                    .text_color(rgb(palette.ink))
                            })
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                inbox.select_settings_section(item, cx);
                            }))
                    }))
            }));
        let can_back = self.settings_pages.can_go_back();
        let can_forward = self.settings_pages.can_go_forward();
        let top_bar = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette.muted))
                    .child(section.group().label()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon_button("settings-back", "back", "Previous settings section")
                            .when(!can_back, |b| b.opacity(0.4).cursor_default())
                            .when(can_back, |b| {
                                b.on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_go_back(cx);
                                }))
                            }),
                    )
                    .child(
                        icon_button("settings-forward", "chevron-right", "Next settings section")
                            .when(!can_forward, |b| b.opacity(0.4).cursor_default())
                            .when(can_forward, |b| {
                                b.on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_go_forward(cx);
                                }))
                            }),
                    )
                    .child(
                        icon_button("settings-close", "close", "Close settings").on_click(
                            cx.listener(|inbox, _, window, cx| {
                                inbox.settings_pages.clear_feedback();
                                inbox.toggle_settings(window, cx);
                            }),
                        ),
                    ),
            );
        let body = div()
            .id("settings-body")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .px_8()
            .py_6()
            .child(
                div()
                    .max_w(px(theme::SETTINGS_MEASURE))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(top_bar)
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.ink))
                                    .child(section.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::LABEL_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(section.description()),
                            ),
                    )
                    .child(self.settings_content(section, cx)),
            );
        div().size_full().flex().child(rail).child(body)
    }

    fn settings_content(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let accounts = self.rail_accounts();
        let note = |text: &'static str| {
            div()
                .text_size(px(theme::PREVIEW_SIZE))
                .text_color(rgb(palette.muted))
                .child(text)
        };
        let value = |text: String| {
            div()
                .flex_none()
                .text_size(px(theme::LABEL_SIZE))
                .text_color(rgb(palette.muted))
                .child(text)
        };
        let banner = self.settings_feedback_banner();
        let content = match section {
            Section::Templates => self.templates_section(cx),
            Section::Inbox => self.inbox_section(cx),
            Section::Sorting => self.sorting_section(cx),
            Section::Branding => self.branding_section(cx),
            Section::Notifications => self.notifications_section(cx),
            Section::Appearance => self.appearance_section(cx),
            Section::Agents => self.agents_section(cx),
            Section::Connections => self.connections_section(cx),
            Section::PhoneAccess => self.phone_access_section(cx),
            Section::Accounts
            | Section::Privacy
            | Section::Interaction
            | Section::Reminders
            | Section::About => {
                let rows: Vec<gpui::AnyElement> = match section {
                    Section::Accounts => accounts
                        .iter()
                        .enumerate()
                        .map(|(index, account)| {
                            setting_row(
                                self.account_label(index, account),
                                Some(
                                    account
                                        .error
                                        .as_ref()
                                        .map(|_| "Sync failed".to_owned())
                                        .or_else(|| account.sync_status.clone())
                                        .unwrap_or_else(|| "Connected".to_owned())
                                        .into(),
                                ),
                                div()
                                    .size(px(8.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(palette.category_ink[index % 6])),
                            )
                        })
                        .chain([setting_row(
                            "Add account",
                            Some("Connect Gmail, Outlook or any IMAP mailbox.".into()),
                            account_action(
                                "settings-add-account",
                                "Add account",
                                &self.rail_focus[3],
                                ActionKind::Secondary,
                                !self.setup_pending,
                            )
                            .on_click(cx.listener(
                                |inbox, _, window, cx| inbox.show_account_form(window, cx),
                            )),
                        )])
                        .collect(),
                    Section::Privacy => vec![
                        setting_row(
                            "Hide personal information",
                            Some(
                                "Hides names, addresses and mail text until you turn it off."
                                    .into(),
                            ),
                            switch("settings-privacy", self.settings.privacy).on_click(
                                cx.listener(|inbox, _, _, cx| {
                                    inbox.update_reader_settings(true, cx)
                                }),
                            ),
                        ),
                        setting_row(
                            "Load remote images",
                            Some(
                                if self.settings.privacy {
                                    "Shown only for this privacy session."
                                } else {
                                    "Saved on this computer."
                                }
                                .into(),
                            ),
                            switch("settings-images", self.settings.images()).on_click(
                                cx.listener(|inbox, _, _, cx| {
                                    inbox.update_reader_settings(false, cx)
                                }),
                            ),
                        ),
                    ],
                    Section::Interaction => [
                        ("Settings", SETTINGS_SHORTCUT),
                        ("Show or hide the sidebar", "["),
                        ("All accounts, or account 1 to 9", "0–9"),
                        ("Move through mail", "↑ ↓"),
                        ("Open mail", "Enter"),
                        ("Archive", "E"),
                        ("Move to Inbox", "V"),
                        ("Reply or forward", "R  F"),
                        ("Compose", "C"),
                        ("Close", "Esc"),
                    ]
                    .into_iter()
                    .map(|(label, key)| setting_row(label, None, shortcut_hint(key.into())))
                    .collect(),
                    Section::Reminders => {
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
                        vec![
                            setting_row(
                                "Waiting for a reply",
                                Some("Sent mail with a reminder and no answer yet.".into()),
                                value(waiting.to_string()),
                            ),
                            setting_row(
                                "Due now",
                                Some("Shown beside Waiting in the sidebar.".into()),
                                value(due.to_string()),
                            ),
                        ]
                    }
                    Section::About => {
                        let update_control = match &self.update_status {
                            UpdateStatus::Available(update) => {
                                let url = update.download_url.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        account_action(
                                            "settings-download-update",
                                            "Download",
                                            &self.update_focus[0],
                                            ActionKind::Primary,
                                            true,
                                        )
                                        .on_click(move |_, _, cx| cx.open_url(&url)),
                                    )
                                    .child(
                                        account_action(
                                            "settings-check-updates",
                                            "Check again",
                                            &self.update_focus[1],
                                            ActionKind::Secondary,
                                            true,
                                        )
                                        .on_click(
                                            cx.listener(|inbox, _, _, cx| inbox.check_updates(cx)),
                                        ),
                                    )
                                    .into_any_element()
                            }
                            _ => account_action(
                                "settings-check-updates",
                                "Check for updates",
                                &self.update_focus[1],
                                ActionKind::Secondary,
                                !self.update_status.is_checking(),
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| inbox.check_updates(cx)))
                            .into_any_element(),
                        };
                        vec![
                    setting_row(
                        "Version",
                        None,
                        value(format!("Emc² {}", updates::app_version())),
                    ),
                    setting_row(
                        "Updates",
                        Some(self.update_status.description(self.update_channel).into()),
                        update_control,
                    ),
                    setting_row(
                        "Receive nightly updates",
                        Some(
                            "Nightlies can be less reliable and use the same local data. Back up first. Switching back to stable does not downgrade the app."
                                .into(),
                        ),
                        switch(
                            "settings-nightly-channel",
                            self.update_channel.is_nightly(),
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_update_channel(cx))),
                    ),
                    setting_row(
                        "Storage",
                        Some("Mail, accounts and settings stay encrypted on this computer.".into()),
                        value(format!(
                            "{} account{}",
                            accounts.len(),
                            if accounts.len() == 1 { "" } else { "s" }
                        )),
                    ),
                ]
                    }
                    Section::Templates
                    | Section::Inbox
                    | Section::Sorting
                    | Section::Branding
                    | Section::Notifications
                    | Section::Appearance
                    | Section::Agents
                    | Section::Connections
                    | Section::PhoneAccess => unreachable!(),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(settings_card(rows))
                    .when(
                        section == Section::Accounts && accounts.is_empty(),
                        |content| content.child(note("No accounts yet.")),
                    )
            }
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when_some(banner, |container, banner| container.child(banner))
            .child(content)
    }

}
