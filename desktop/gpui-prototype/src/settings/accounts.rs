//! Settings > Accounts: connected accounts, inline account setup and history import.

use emc2_gpui_prototype::{
    account::{
        IMAP_PROVIDERS, account_status, history_action, history_status, imap_provider,
        provider_name,
    },
    mail::{self, Account, MailApi},
    settings_sections::Section,
};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{
    AccountForm, Inbox, theme,
    ui::{action_button, section_heading},
};

use super::{ActionKind, SettingsField, compact_button, setting_row, settings_card};

const DISCONNECT_WARNING: &str = "This permanently deletes its local drafts, including messages \
    that may already have been sent, and removes its local mail cache. Your provider mailbox \
    stays intact.";

#[derive(Clone, Debug)]
pub(crate) struct AccountRename {
    pub id: String,
    pub name: String,
}

impl Inbox {
    pub(crate) fn fetch_history_imports(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let ids: Vec<String> = snapshot
            .accounts
            .iter()
            .filter(|account| account.provider != "microsoft")
            .map(|account| account.id.clone())
            .collect();
        for id in ids {
            if !self.settings_pages.history_loading.insert(id.clone()) {
                continue;
            }
            let api = self.api.clone();
            let request = id.clone();
            let work = cx
                .background_executor()
                .spawn(async move { api.history_import(&request) });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                this.update(cx, |inbox, cx| {
                    inbox.settings_pages.history_loading.remove(&id);
                    match result {
                        Ok(folders) => {
                            inbox.settings_pages.history_imports.insert(id, folders);
                        }
                        Err(_) => {
                            inbox.settings_pages.history_imports.remove(&id);
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// Reloads history progress while an import runs, since inbox refreshes don't carry it.
    pub(crate) fn refresh_running_history(&mut self, cx: &mut Context<Self>) {
        let running = self
            .settings_pages
            .history_imports
            .values()
            .flatten()
            .any(|progress| progress.status == "running");
        if running && self.settings_page == Some(Section::Accounts) {
            self.fetch_history_imports(cx);
        }
    }

    fn account_request(
        &mut self,
        success: &'static str,
        request: impl FnOnce(&MailApi, &str) -> mail::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        if self.settings_pages.busy {
            return;
        }
        self.settings_pages.busy = true;
        self.settings_pages.clear_feedback();
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { request(&api, &csrf) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.renaming_account = None;
                        inbox.settings_pages.confirm_disconnect = None;
                        inbox.settings_pages.status = Some(success.to_owned());
                        inbox.refresh(cx);
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn start_account_rename(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        if self.settings.privacy {
            return;
        }
        self.settings_pages.clear_feedback();
        self.settings_pages.confirm_disconnect = None;
        self.settings_pages.renaming_account = Some(AccountRename { id, name });
        self.settings_pages.active_field = Some(SettingsField::AccountName);
        cx.notify();
    }

    fn save_account_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.settings_pages.renaming_account.clone() else {
            return;
        };
        let name = rename.name.trim().to_owned();
        self.account_request(
            "Account renamed.",
            move |api, csrf| api.rename_account(csrf, &rename.id, &name),
            cx,
        );
    }

    fn retry_account(&mut self, id: String, cx: &mut Context<Self>) {
        self.account_request(
            "Connection retry queued.",
            move |api, csrf| api.reconnect_account(csrf, &id),
            cx,
        );
    }

    fn disconnect_account(&mut self, id: String, cx: &mut Context<Self>) {
        self.settings_pages.history_imports.remove(&id);
        self.account_request(
            "Account disconnected.",
            move |api, csrf| api.remove_account(csrf, &id),
            cx,
        );
    }

    /// Opens Google or Microsoft sign-in in the browser; `account_id` reconnects that account.
    fn start_sign_in(
        &mut self,
        microsoft: bool,
        account_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        if self.settings_pages.busy || self.setup_pending || self.composer.is_some() {
            return;
        }
        self.settings_pages.busy = true;
        self.settings_pages.clear_feedback();
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            if microsoft {
                api.microsoft_launch(&csrf, account_id.as_deref())
            } else {
                api.oauth_launch(&csrf)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(url) => {
                        cx.open_url(&url);
                        inbox.settings_pages.status = Some(
                            if microsoft {
                                "Finish signing in to Microsoft in your browser."
                            } else {
                                "Finish signing in to Google in your browser."
                            }
                            .to_owned(),
                        );
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn act_on_history(
        &mut self,
        account_id: String,
        folder: String,
        action: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        let key = (account_id.clone(), folder.clone());
        if !self.settings_pages.history_pending.insert(key.clone()) {
            return;
        }
        self.settings_pages.clear_feedback();
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.history_import_action(&csrf, &account_id, &folder, action) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.history_pending.remove(&key);
                match result {
                    Ok(progress) => {
                        if let Some(saved) = inbox
                            .settings_pages
                            .history_imports
                            .get_mut(&key.0)
                            .and_then(|folders| folders.iter_mut().find(|f| f.folder == key.1))
                        {
                            *saved = progress;
                        }
                    }
                    Err(_) => {
                        inbox.settings_pages.error = Some(
                            "Could not confirm the change. Check the current progress before trying again."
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

    pub(crate) fn accounts_section(&self, cx: &mut Context<Self>) -> Div {
        let accounts = self.rail_accounts();
        let busy = self.settings_pages.busy;
        let privacy = self.settings.privacy;
        let microsoft = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.microsoft_configured);
        let mut connected: Vec<AnyElement> = Vec::new();
        for (index, account) in accounts.iter().enumerate() {
            let label = self.account_label(index, account);
            let status = account_status(account.sync_status.as_deref(), account.needs_attention());
            let rename_id = account.id.clone();
            let rename_name = account.name.clone().unwrap_or_default();
            let retry_id = account.id.clone();
            let reconnect_id = account.id.clone();
            let disconnect_id = account.id.clone();
            let is_microsoft = account.provider == "microsoft";
            connected.push(account_row(
                label.clone().into(),
                format!("{} · {status}", provider_name(&account.provider)).into(),
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        compact_button(
                            ("account-rename", index),
                            "Rename",
                            ActionKind::Ghost,
                            !busy && !privacy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.start_account_rename(rename_id.clone(), rename_name.clone(), cx);
                        })),
                    )
                    .when(is_microsoft, |row| {
                        row.child(
                            compact_button(
                                ("account-microsoft", index),
                                "Reconnect with Microsoft",
                                ActionKind::Ghost,
                                !busy && microsoft,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    inbox.start_sign_in(true, Some(reconnect_id.clone()), cx);
                                },
                            )),
                        )
                    })
                    .child(
                        compact_button(
                            ("account-retry", index),
                            "Retry connection",
                            ActionKind::Ghost,
                            !busy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.retry_account(retry_id.clone(), cx);
                        })),
                    )
                    .child(
                        compact_button(
                            ("account-disconnect", index),
                            "Disconnect",
                            ActionKind::Secondary,
                            !busy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.settings_pages.renaming_account = None;
                            inbox.settings_pages.confirm_disconnect = Some(disconnect_id.clone());
                            cx.notify();
                        })),
                    ),
            ));
            if let Some(rename) = self
                .settings_pages
                .renaming_account
                .as_ref()
                .filter(|rename| !privacy && rename.id == account.id)
            {
                connected.push(setting_row(
                    "Account name",
                    Some("Leave empty to show the email address.".into()),
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(220.)).child(self.settings_text_box(
                            "account-rename-field",
                            SettingsField::AccountName,
                            &rename.name,
                            "Account name",
                            false,
                            false,
                            cx,
                        )))
                        .child(
                            compact_button(
                                "account-rename-cancel",
                                "Cancel",
                                ActionKind::Ghost,
                                !busy,
                            )
                            .on_click(cx.listener(
                                |inbox, _, _, cx| {
                                    inbox.settings_pages.renaming_account = None;
                                    inbox.settings_pages.active_field = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            compact_button(
                                "account-rename-save",
                                "Save",
                                ActionKind::Primary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                |inbox, _, _, cx| {
                                    inbox.save_account_rename(cx);
                                },
                            )),
                        ),
                ));
            }
            if self.settings_pages.confirm_disconnect.as_deref() == Some(account.id.as_str()) {
                let id = account.id.clone();
                connected.push(setting_row(
                    format!("Disconnect {label}?"),
                    Some(DISCONNECT_WARNING.into()),
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            compact_button(
                                "account-disconnect-cancel",
                                "Cancel",
                                ActionKind::Ghost,
                                !busy,
                            )
                            .on_click(cx.listener(
                                |inbox, _, _, cx| {
                                    inbox.settings_pages.confirm_disconnect = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            compact_button(
                                "account-disconnect-confirm",
                                "Disconnect",
                                ActionKind::Primary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    inbox.disconnect_account(id.clone(), cx);
                                },
                            )),
                        ),
                ));
            }
        }
        if connected.is_empty() {
            connected.push(setting_row(
                "No accounts yet",
                Some("Choose a provider below to connect your first mailbox.".into()),
                div(),
            ));
        }

        let add = match &self.setup {
            Some(form) => vec![self.account_setup_form(form, cx)],
            None => self.provider_rows(cx),
        };

        let history = self.history_rows(&accounts, cx);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_heading("Connected accounts"))
            .child(settings_card(connected))
            .child(section_heading("Add account"))
            .child(settings_card(add))
            .when(!history.is_empty(), |section| {
                section
                    .child(section_heading("History import"))
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(theme::palette().muted))
                            .child(
                                "Import older mail to this device. This doesn’t change mail or \
                                 flags at the provider.",
                            ),
                    )
                    .child(settings_card(history))
            })
    }

    fn provider_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let available = !self.setup_pending && !self.settings_pages.busy && self.composer.is_none();
        let (google, microsoft) = self.snapshot.as_ref().map_or((false, false), |snapshot| {
            (snapshot.google_configured, snapshot.microsoft_configured)
        });
        let mut rows = Vec::new();
        if google {
            rows.push(setting_row(
                "Gmail",
                Some("Gmail and Workspace · Sign in with Google in your browser".into()),
                compact_button(
                    "settings-google-connect",
                    "Continue with Google",
                    ActionKind::Primary,
                    available,
                )
                .on_click(cx.listener(|inbox, _, _, cx| inbox.start_sign_in(false, None, cx))),
            ));
        }
        if microsoft {
            rows.push(setting_row(
                "Outlook / Microsoft 365",
                Some("Sign in with Microsoft in your browser".into()),
                compact_button(
                    "settings-microsoft-connect",
                    "Continue with Microsoft",
                    ActionKind::Primary,
                    available,
                )
                .on_click(cx.listener(|inbox, _, _, cx| inbox.start_sign_in(true, None, cx))),
            ));
        }
        rows.extend(IMAP_PROVIDERS.iter().map(|provider| {
            let id = provider.id;
            setting_row(
                provider.name,
                Some(provider.detail.into()),
                compact_button(
                    SharedString::from(format!("settings-provider-{id}")),
                    provider.action,
                    ActionKind::Secondary,
                    available,
                )
                .on_click(cx.listener(move |inbox, _, window, cx| {
                    inbox.choose_account_provider(id, window, cx);
                })),
            )
        }));
        rows
    }

    fn account_setup_form(&self, form: &AccountForm, cx: &mut Context<Self>) -> AnyElement {
        let Some(provider) = imap_provider(form.provider) else {
            return div().into_any_element();
        };
        let palette = theme::palette();
        let pending = self.setup_pending;
        let custom = provider.servers.is_none();
        let copy = match provider.id {
            "imap" => {
                "Connect using TLS IMAP and SMTP. Server settings come from your email provider."
            }
            "gmail-imap" => {
                "For Gmail and Google Workspace, use a 16-letter Google app password, not your \
                 regular password. App passwords require 2-Step Verification and depend on account \
                 and admin policy."
            }
            _ => {
                "Generate an app password in your provider account settings. Do not use your regular password."
            }
        };
        let muted = |text: SharedString| {
            div()
                .w_full()
                .text_size(px(theme::PREVIEW_SIZE))
                .text_color(rgb(palette.muted))
                .child(text)
        };
        let server_row =
            |inbox: &Self, server: usize, port: usize, label, cx: &mut Context<Self>| {
                div()
                    .w_full()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(inbox.account_field(server, label, cx)),
                    )
                    .child(
                        div()
                            .w(px(theme::PORT_FIELD_WIDTH))
                            .flex_none()
                            .child(inbox.account_field(port, "Port", cx)),
                    )
            };
        div()
            .id("account-setup")
            .w(px(theme::ACCOUNT_FORM_WIDTH))
            .max_w_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(theme::LABEL_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette.ink))
                    .child(format!("Connect {}", provider.name)),
            )
            .child(muted(copy.into()))
            .when_some(provider.help_url, |form, url| {
                form.child(
                    div().flex().child(
                        compact_button(
                            "account-help",
                            "How to create an app password",
                            ActionKind::Ghost,
                            true,
                        )
                        .on_click(move |_, _, cx| cx.open_url(url)),
                    ),
                )
            })
            .child(self.account_field(0, "Email", cx))
            .when_some(provider.servers, |form, servers| {
                form.child(muted(
                    format!(
                        "IMAP {}:{} · SMTP {}:{}",
                        servers.imap_host, servers.imap_port, servers.smtp_host, servers.smtp_port
                    )
                    .into(),
                ))
            })
            .child(self.account_field(1, if custom { "Password" } else { "App password" }, cx))
            .when(custom, |form| {
                form.child(self.account_field(2, "IMAP username (if different)", cx))
                    .child(server_row(self, 3, 4, "IMAP server", cx))
                    .child(server_row(self, 5, 6, "SMTP server", cx))
            })
            .when_some(self.status.as_ref(), |form, status| {
                form.child(muted(status.clone().into()))
            })
            .child(
                div()
                    .pt_1()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        action_button(
                            "account-close",
                            "Back",
                            &self.account_buttons[4],
                            ActionKind::Ghost,
                            !pending,
                        )
                        .on_click(cx.listener(|inbox, _, window, cx| {
                            inbox.close_account_form(window, cx);
                        })),
                    )
                    .child(
                        action_button(
                            "imap-connect",
                            if pending {
                                "Checking connection…"
                            } else {
                                "Connect"
                            },
                            &self.account_buttons[2],
                            ActionKind::Primary,
                            !pending,
                        )
                        .on_click(
                            cx.listener(|inbox, _, window, cx| inbox.submit_setup(window, cx)),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn history_rows(&self, accounts: &[&Account], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        for (index, account) in accounts.iter().enumerate() {
            let label = self.account_label(index, account);
            if account.provider == "microsoft" {
                rows.push(setting_row(
                    label,
                    Some(
                        "History import isn’t available for Outlook and Microsoft 365 accounts."
                            .into(),
                    ),
                    div(),
                ));
                continue;
            }
            let Some(folders) = self.settings_pages.history_imports.get(&account.id) else {
                let loading = self.settings_pages.history_loading.contains(&account.id);
                rows.push(setting_row(
                    label,
                    Some(
                        if loading {
                            "Checking history import progress…"
                        } else {
                            "History import progress is unavailable."
                        }
                        .into(),
                    ),
                    compact_button(
                        ("history-refresh", index),
                        "Refresh",
                        ActionKind::Ghost,
                        !loading,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| inbox.fetch_history_imports(cx))),
                ));
                continue;
            };
            for progress in folders {
                let (action, button) = history_action(&progress.status);
                let pending = self
                    .settings_pages
                    .history_pending
                    .contains(&(account.id.clone(), progress.folder.clone()));
                let mut detail = format!(
                    "{} · {} imported · {} examined",
                    history_status(&progress.status, progress.skipped_oversized),
                    progress.imported,
                    progress.examined
                );
                if progress.skipped_oversized > 0 {
                    detail.push_str(&format!(
                        " · {} skipped for size",
                        progress.skipped_oversized
                    ));
                }
                if let Some(explanation) = &progress.explanation {
                    detail.push_str(" · ");
                    detail.push_str(explanation);
                }
                let id = account.id.clone();
                let folder = progress.folder.clone();
                rows.push(setting_row(
                    format!("{label} · {}", progress.label),
                    Some(detail.into()),
                    compact_button(
                        SharedString::from(format!("history-{index}-{folder}")),
                        button,
                        ActionKind::Secondary,
                        !pending,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.act_on_history(id.clone(), folder.clone(), action, cx);
                    })),
                ));
            }
        }
        rows
    }
}

fn account_row(label: SharedString, detail: SharedString, actions: Div) -> AnyElement {
    let palette = theme::palette();
    div()
        .w_full()
        .px_4()
        .py_2()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.muted))
                        .child(detail),
                ),
        )
        .child(actions)
        .into_any_element()
}
