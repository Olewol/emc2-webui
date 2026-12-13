use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb,
};

use crate::{Inbox, theme};

use super::{
    ActionKind, compact_button, help_disclosure_toggle, section_heading, setting_row,
    settings_card, status_pill,
};

fn help_step(text: &'static str) -> Div {
    let palette = theme::palette();
    div()
        .text_size(px(theme::PREVIEW_SIZE))
        .text_color(rgb(palette.muted))
        .child(text)
}

impl Inbox {
    pub(super) fn fetch_phone_access(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.phone_loading {
            return;
        }
        self.settings_pages.phone_loading = true;
        self.settings_pages.error = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.phone_access() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.phone_loading = false;
                match result {
                    Ok(status) => inbox.settings_pages.phone_access = Some(status),
                    Err(_) => {
                        inbox.settings_pages.phone_access = None;
                        inbox.settings_pages.error =
                            Some("Could not check phone access. Refresh to try again.".to_owned());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_phone_access(&mut self, enable: bool, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.set_phone_access(&csrf, enable) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(status) => {
                        inbox.settings_pages.phone_access = Some(status);
                        inbox.settings_pages.status = Some(if enable {
                            "Phone access enabled.".to_owned()
                        } else {
                            "Phone access disabled.".to_owned()
                        });
                    }
                    Err(_) => {
                        inbox.settings_pages.phone_access = None;
                        inbox.settings_pages.error = Some(
                            "Phone access could not be confirmed. Refresh to check its status on the host."
                                .to_owned(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn phone_access_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy || self.settings_pages.phone_loading;
        let privacy = self.settings.privacy;
        let help_open = self.settings_pages.phone_help_open;

        let mut root = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_heading("Private browser access"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div().flex().child(
                            help_disclosure_toggle("phone-help-toggle", "Connection help", help_open)
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_pages.phone_help_open =
                                        !inbox.settings_pages.phone_help_open;
                                    cx.notify();
                                })),
                        ),
                    )
                    .when(help_open, |section| {
                        section.child(
                            div()
                                .w_full()
                                .p_3()
                                .rounded(px(theme::CONTROL_RADIUS))
                                .border_1()
                                .border_color(rgb(palette.rule))
                                .bg(rgb(palette.soft))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(help_step(
                                    "1. Keep Emc² on this computer running and connect both devices to Tailscale.",
                                ))
                                .child(help_step(
                                    "2. Enable phone access here, then choose Connect phone.",
                                ))
                                .child(help_step(
                                    "3. Scan the QR from another screen, or open the setup link on your phone.",
                                ))
                                .child(help_step(
                                    "4. Compare the code, approve here and save the passkey on your phone.",
                                ))
                                .child(help_step(
                                    "5. Open invitations within two minutes, then approve and save the passkey within ten minutes.",
                                )),
                        )
                    }),
            );

        let show_browser_host_notice = self
            .settings_pages
            .phone_access
            .as_ref()
            .is_some_and(|status| !status.supported);

        if show_browser_host_notice {
            root = root.child(settings_card(vec![
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child("Start the browser host first"),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Phone access uses the protected browser host, not the desktop app. Start it using the Local browser access instructions in the README, then open its localhost address and unlock with your recovery passphrase. Return to Settings → Phone access there."),
                    )
                    .into_any_element(),
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .text_color(rgb(palette.muted))
                    .child("The browser host has a separate encrypted profile. Your desktop accounts do not move automatically.")
                    .into_any_element(),
            ]));
        }

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut manage_note = false;

        match &self.settings_pages.phone_access {
            None if self.settings_pages.phone_loading => {
                rows.push(setting_row("Checking phone access…", None, div()));
            }
            None => {
                rows.push(setting_row(
                    "Phone access",
                    Some("Could not check phone access. Refresh to try again.".into()),
                    status_pill("Unavailable", false),
                ));
            }
            Some(status) => {
                let active = matches!(status.state.as_str(), "ready" | "enabled");
                let label = match status.state.as_str() {
                    "ready" | "enabled" => "Enabled",
                    "off" | "disabled" => "Off",
                    _ => "Unavailable",
                };
                let detail = status.message.clone().unwrap_or_else(|| {
                    "Phone access is configured in the browser web app running on a Tailscale host."
                        .to_owned()
                });
                rows.push(setting_row(
                    "Tailscale HTTPS access",
                    Some(SharedString::from(detail)),
                    status_pill(label, active),
                ));
                if let Some(url) = status.url.clone().filter(|u| !u.is_empty() && active) {
                    if privacy {
                        rows.push(setting_row(
                            "Private HTTPS address",
                            Some("Address hidden while Privacy is on.".into()),
                            div(),
                        ));
                    } else {
                        let copy_url = url.clone();
                        rows.push(setting_row(
                            "Private HTTPS address",
                            Some(SharedString::from(url)),
                            compact_button(
                                "phone-copy-url",
                                "Copy URL",
                                ActionKind::Secondary,
                                true,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_url.clone(),
                                    ));
                                    inbox.settings_pages.error = None;
                                    inbox.settings_pages.status =
                                        Some("Phone address copied.".to_owned());
                                    cx.notify();
                                },
                            )),
                        ));
                    }
                }
                if status.supported && !status.can_manage {
                    manage_note = true;
                }
            }
        }

        let toggle_button = self
            .settings_pages
            .phone_access
            .as_ref()
            .filter(|status| status.supported && status.can_manage)
            .map(|status| {
                let has_route =
                    status.has_route || matches!(status.state.as_str(), "ready" | "enabled");
                let can_toggle =
                    !busy && (has_route || matches!(status.state.as_str(), "off" | "disabled"));
                compact_button(
                    "settings-phone-toggle",
                    if has_route {
                        "Disable phone access"
                    } else {
                        "Enable phone access"
                    },
                    if has_route {
                        ActionKind::Secondary
                    } else {
                        ActionKind::Primary
                    },
                    can_toggle,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    if can_toggle {
                        inbox.set_phone_access(!has_route, cx);
                    }
                }))
            });

        rows.push(
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    compact_button("phone-refresh", "Refresh", ActionKind::Secondary, !busy)
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            if !inbox.settings_pages.busy && !inbox.settings_pages.phone_loading {
                                inbox.fetch_phone_access(cx);
                            }
                        })),
                )
                .when_some(toggle_button, |row, button| row.child(button))
                .into_any_element(),
        );

        root = root.child(settings_card(rows));

        if manage_note {
            root = root.child(
                div()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .text_color(rgb(palette.muted))
                    .child("Manage this route from Settings on the host."),
            );
        }

        root
    }
}
