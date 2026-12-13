use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb,
};

use crate::{Inbox, theme};

use super::{
    ActionKind, JEV_PROVIDERS, SettingsField, compact_button, disclosure_header, settings_card,
    status_pill,
};

const GOOGLE_CLOUD_CREDENTIALS_URL: &str = "https://console.cloud.google.com/apis/credentials";
const MICROSOFT_ENTRA_APPS_URL: &str =
    "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade";

fn field_label(label: impl Into<SharedString>) -> Div {
    let palette = theme::palette();
    div()
        .text_size(px(theme::PREVIEW_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.ink))
        .child(label.into())
}

fn note_text(text: impl Into<SharedString>) -> Div {
    let palette = theme::palette();
    div()
        .text_size(px(theme::PREVIEW_SIZE))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

fn stored_value_line(present: bool, value: Option<&str>, privacy: bool) -> Div {
    let palette = theme::palette();
    if !present {
        return div()
            .text_size(px(theme::META_SIZE + 1.))
            .text_color(rgb(palette.muted))
            .child("Not saved yet");
    }
    let display = match value {
        Some(_) if privacy => "Hidden in privacy mode",
        Some(v) => v,
        None => "••••••••••••",
    };
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_size(px(theme::META_SIZE + 1.))
        .text_color(rgb(palette.accent))
        .child(theme::icon("check"))
        .child(format!("Saved · {display}"))
}

fn setup_step(step: impl Into<SharedString>) -> Div {
    let palette = theme::palette();
    div()
        .text_size(px(theme::PREVIEW_SIZE))
        .text_color(rgb(palette.ink))
        .child(step.into())
}

impl Inbox {
    fn save_google_and_sorting_config(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let client_id = self.settings_pages.google_client_id.trim().to_owned();
        let client_secret = self.settings_pages.google_client_secret.trim().to_owned();
        let api_key = self.settings_pages.jev_api_key.trim().to_owned();
        let saved_provider = self
            .snapshot
            .as_ref()
            .map(|s| s.jev_provider.as_str())
            .filter(|v| !v.is_empty());
        let selected_provider = self.settings_pages.jev_provider.as_deref();
        let provider = if !api_key.is_empty() {
            selected_provider.or(saved_provider).map(str::to_owned)
        } else {
            selected_provider
                .filter(|selected| Some(*selected) != saved_provider)
                .map(str::to_owned)
        };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.save_config(
                &csrf,
                (!client_id.is_empty()).then_some(client_id.as_str()),
                (!client_secret.is_empty()).then_some(client_secret.as_str()),
                provider.as_deref(),
                (!api_key.is_empty()).then_some(api_key.as_str()),
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.google_client_id.clear();
                        inbox.settings_pages.google_client_secret.clear();
                        inbox.settings_pages.jev_provider = None;
                        inbox.settings_pages.jev_provider_menu_open = false;
                        inbox.settings_pages.jev_api_key.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status = Some("Connection settings saved.".to_owned());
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

    fn save_microsoft_config(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let client_id = self.settings_pages.microsoft_client_id.trim().to_owned();
        let client_secret = self
            .settings_pages
            .microsoft_client_secret
            .trim()
            .to_owned();
        let tenant_id = self.settings_pages.microsoft_tenant_id.trim().to_owned();
        if client_id.is_empty() && client_secret.is_empty() && tenant_id.is_empty() {
            self.settings_pages.error =
                Some("Enter a Microsoft client ID, client secret, or tenant to save.".to_owned());
            cx.notify();
            return;
        }
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.save_microsoft_config(
                &csrf,
                (!client_id.is_empty()).then_some(client_id.as_str()),
                (!client_secret.is_empty()).then_some(client_secret.as_str()),
                (!tenant_id.is_empty()).then_some(tenant_id.as_str()),
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.microsoft_client_id.clear();
                        inbox.settings_pages.microsoft_client_secret.clear();
                        inbox.settings_pages.microsoft_tenant_id.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status =
                            Some("Microsoft connection settings saved.".to_owned());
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

    fn redirect_uri_row(
        &self,
        copy_id: &'static str,
        uri: String,
        copied_notice: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = theme::palette();
        let copy_uri = uri.clone();
        div()
            .w_full()
            .px_3()
            .py_2()
            .rounded(px(theme::CONTROL_RADIUS))
            .border_1()
            .border_color(rgb(palette.rule))
            .bg(rgb(palette.pane))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(theme::META_FONT)
                    .text_size(px(theme::META_SIZE + 1.))
                    .text_color(rgb(palette.ink))
                    .child(uri),
            )
            .child(
                compact_button(copy_id, "Copy", ActionKind::Secondary, true).on_click(cx.listener(
                    move |inbox, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy_uri.clone()));
                        inbox.settings_pages.error = None;
                        inbox.settings_pages.status = Some(copied_notice.to_owned());
                        cx.notify();
                    },
                )),
            )
    }

    pub(crate) fn connections_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let privacy = self.settings.privacy;
        let google_configured = self.snapshot.as_ref().is_some_and(|s| s.google_configured);
        let google_client_id = self
            .snapshot
            .as_ref()
            .and_then(|s| s.google_client_id.as_deref())
            .filter(|v| !v.is_empty());
        let microsoft_configured = self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.microsoft_configured);
        let microsoft_client_id = self
            .snapshot
            .as_ref()
            .and_then(|s| s.microsoft_client_id.as_deref())
            .filter(|v| !v.is_empty());
        let microsoft_tenant_id = self
            .snapshot
            .as_ref()
            .and_then(|s| s.microsoft_tenant_id.as_deref())
            .filter(|v| !v.is_empty());
        let jev_configured = self.snapshot.as_ref().is_some_and(|s| s.jev_configured);
        let saved_jev_provider = self
            .snapshot
            .as_ref()
            .map(|s| s.jev_provider.as_str())
            .filter(|v| !v.is_empty())
            .unwrap_or("typesafe");

        let provider_open = self.settings_pages.jev_provider_menu_open;
        let selected_provider = self
            .settings_pages
            .jev_provider
            .as_deref()
            .unwrap_or(saved_jev_provider);
        let (_, provider_name, provider_console) = JEV_PROVIDERS
            .iter()
            .copied()
            .find(|(id, _, _)| *id == selected_provider)
            .unwrap_or(JEV_PROVIDERS[0]);

        let google_open = self.settings_pages.google_setup_open;
        let mut google_rows: Vec<AnyElement> = vec![
            disclosure_header(
                "google-setup-toggle",
                "Google setup and sorting keys",
                google_open,
                Some(
                    status_pill(
                        if google_configured {
                            "Saved"
                        } else {
                            "Not configured"
                        },
                        google_configured,
                    )
                    .into_any_element(),
                ),
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.settings_pages.google_setup_open = !inbox.settings_pages.google_setup_open;
                cx.notify();
            }))
            .into_any_element(),
        ];

        if google_open {
            let google_redirect = self.api.oauth_redirect_uri("google");
            let mut body = div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(note_text(if google_configured {
                    "Google sign-in setup is saved. Connect an account under Accounts."
                } else {
                    "Google sign-in needs an OAuth client from Google Cloud. Gmail with an app password connects under Accounts without this setup, if Google permits it."
                }))
                .child(note_text(
                    "Sorting keys are optional. Jev uses the selected decision model provider. AI sorting sends sender, subject and preview text to that provider. Without a key, sorting stays local.",
                ));

            if !google_configured {
                body = body.child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded(px(theme::CONTROL_RADIUS))
                        .border_1()
                        .border_color(rgb(palette.rule))
                        .bg(rgb(palette.soft))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(setup_step(
                            "1. In Google Cloud, enable the Gmail API and configure an OAuth consent screen.",
                        ))
                        .child(setup_step(
                            "2. Create a Web application OAuth client. Add your email as a test user.",
                        ))
                        .child(setup_step("3. Register this redirect URI:"))
                        .child(self.redirect_uri_row(
                            "copy-google-redirect-uri",
                            google_redirect,
                            "Google redirect URI copied.",
                            cx,
                        ))
                        .child(setup_step(
                            "4. Save the client ID and secret below, then use Continue with Google.",
                        ))
                        .child(div().pt_1().flex().child(
                            compact_button(
                                "open-google-cloud",
                                "Open Google Cloud →",
                                ActionKind::Secondary,
                                true,
                            )
                            .on_click(|_, _, cx| cx.open_url(GOOGLE_CLOUD_CREDENTIALS_URL)),
                        ))
                        .child(note_text(
                            "Access requested: read mail, update labels and send mail. Credentials stay on this computer.",
                        )),
                );
            }

            let provider_key_status = if jev_configured && selected_provider != saved_jev_provider {
                div()
                    .text_size(px(theme::META_SIZE + 1.))
                    .text_color(rgb(palette.muted))
                    .child("Changing providers clears the saved key.")
            } else {
                stored_value_line(jev_configured, None, privacy)
            };

            body = body
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label("Google OAuth client ID"))
                        .child(self.settings_text_box(
                            "google-client-id-input",
                            SettingsField::GoogleClientId,
                            &self.settings_pages.google_client_id,
                            if google_client_id.is_some() {
                                "Leave blank to keep the saved ID"
                            } else {
                                "Client ID from Google Cloud"
                            },
                            false,
                            false,
                            cx,
                        ))
                        .child(stored_value_line(
                            google_client_id.is_some(),
                            google_client_id,
                            privacy,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label("Google OAuth client secret"))
                        .child(self.settings_text_box(
                            "google-client-secret-input",
                            SettingsField::GoogleClientSecret,
                            &self.settings_pages.google_client_secret,
                            if google_configured {
                                "Leave blank to keep the saved secret"
                            } else {
                                "Client secret from Google Cloud"
                            },
                            true,
                            false,
                            cx,
                        ))
                        .child(stored_value_line(google_configured, None, privacy)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(field_label("Decision model provider"))
                        .child(
                            div().flex().child(
                                crate::ui::dropdown_trigger(
                                    "jev-provider-dropdown",
                                    "jev-provider-chevron",
                                    provider_name,
                                    provider_open,
                                    !busy,
                                )
                                .on_click(cx.listener(
                                    |inbox, _, _, cx| {
                                        if !inbox.settings_pages.busy {
                                            inbox.settings_pages.jev_provider_menu_open =
                                                !inbox.settings_pages.jev_provider_menu_open;
                                            cx.notify();
                                        }
                                    },
                                )),
                            ),
                        )
                        .when(provider_open, |section| {
                            section.child(crate::ui::dropdown_menu(
                                "jev-provider-menu",
                                JEV_PROVIDERS
                                    .into_iter()
                                    .map(|(id, label, detail)| {
                                        let tab_id = match id {
                                            "vercel" => "jev-prov-vercel",
                                            "openrouter" => "jev-prov-openrouter",
                                            _ => "jev-prov-typesafe",
                                        };
                                        crate::ui::dropdown_item(
                                            tab_id,
                                            label,
                                            Some(detail.into()),
                                            selected_provider == id,
                                        )
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            if !inbox.settings_pages.busy {
                                                inbox.settings_pages.jev_provider =
                                                    Some(id.to_owned());
                                                inbox.settings_pages.jev_provider_menu_open = false;
                                                cx.notify();
                                            }
                                        }))
                                        .into_any_element()
                                    })
                                    .collect(),
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label(format!("{provider_name} API key")))
                        .child(self.settings_text_box(
                            "jev-api-key-input",
                            SettingsField::JevApiKey,
                            &self.settings_pages.jev_api_key,
                            if jev_configured && selected_provider == saved_jev_provider {
                                "Leave blank to keep the saved key"
                            } else {
                                provider_console
                            },
                            true,
                            false,
                            cx,
                        ))
                        .child(provider_key_status),
                )
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(note_text("Stored on this computer."))
                        .child(
                            compact_button(
                                "save-google-btn",
                                "Save settings",
                                ActionKind::Primary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                |inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.save_google_and_sorting_config(cx);
                                    }
                                },
                            )),
                        ),
                );
            google_rows.push(body.into_any_element());
        }

        let ms_open = self.settings_pages.microsoft_setup_open;
        let mut ms_rows: Vec<AnyElement> = vec![
            disclosure_header(
                "microsoft-setup-toggle",
                "Microsoft setup (Outlook and Microsoft 365)",
                ms_open,
                Some(
                    status_pill(
                        if microsoft_configured {
                            "Saved"
                        } else {
                            "Not configured"
                        },
                        microsoft_configured,
                    )
                    .into_any_element(),
                ),
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.settings_pages.microsoft_setup_open =
                    !inbox.settings_pages.microsoft_setup_open;
                cx.notify();
            }))
            .into_any_element(),
        ];

        if ms_open {
            let ms_redirect = self.api.oauth_redirect_uri("microsoft");
            let mut body = div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_3()
                .child(note_text(if microsoft_configured {
                    "Microsoft sign-in setup is saved. Connect an account under Accounts."
                } else {
                    "Microsoft sign-in needs an app registration in Microsoft Entra for personal Outlook and Microsoft 365 accounts."
                }));

            if !microsoft_configured {
                body = body.child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded(px(theme::CONTROL_RADIUS))
                        .border_1()
                        .border_color(rgb(palette.rule))
                        .bg(rgb(palette.soft))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(setup_step(
                            "1. In Microsoft Entra, register an app supporting personal Microsoft accounts, Microsoft 365 work or school accounts, or both.",
                        ))
                        .child(setup_step(
                            "2. Add delegated Microsoft Graph permissions: offline_access, openid, User.Read, Mail.ReadWrite, and Mail.Send.",
                        ))
                        .child(setup_step("3. Register this redirect URI:"))
                        .child(self.redirect_uri_row(
                            "copy-microsoft-redirect-uri",
                            ms_redirect,
                            "Microsoft redirect URI copied.",
                            cx,
                        ))
                        .child(setup_step(
                            "4. Save the application (client) ID below (and tenant if restricting to one organization), then open Connect account under Accounts and choose Continue with Microsoft.",
                        ))
                        .child(div().pt_1().flex().child(
                            compact_button(
                                "open-microsoft-entra",
                                "Open Microsoft Entra →",
                                ActionKind::Secondary,
                                true,
                            )
                            .on_click(|_, _, cx| cx.open_url(MICROSOFT_ENTRA_APPS_URL)),
                        ))
                        .child(note_text(
                            "Access requested: read mail, update read state, archive, and send mail. Credentials stay on this computer. Organization tenant or administrator consent policies apply to Microsoft 365 accounts.",
                        )),
                );
            }

            body = body
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label("Microsoft OAuth client ID"))
                        .child(self.settings_text_box(
                            "microsoft-client-id-input",
                            SettingsField::MicrosoftClientId,
                            &self.settings_pages.microsoft_client_id,
                            if microsoft_client_id.is_some() {
                                "Leave blank to keep the saved ID"
                            } else {
                                "Application (client) ID from Microsoft Entra"
                            },
                            false,
                            false,
                            cx,
                        ))
                        .child(stored_value_line(
                            microsoft_client_id.is_some(),
                            microsoft_client_id,
                            privacy,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label("Microsoft OAuth client secret (optional)"))
                        .child(self.settings_text_box(
                            "microsoft-client-secret-input",
                            SettingsField::MicrosoftClientSecret,
                            &self.settings_pages.microsoft_client_secret,
                            if microsoft_configured {
                                "Leave blank to keep current secret or PKCE-only setup"
                            } else {
                                "Optional for public desktop clients using PKCE"
                            },
                            true,
                            false,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(field_label("Microsoft tenant (optional)"))
                        .child(self.settings_text_box(
                            "microsoft-tenant-id-input",
                            SettingsField::MicrosoftTenantId,
                            &self.settings_pages.microsoft_tenant_id,
                            if microsoft_tenant_id.is_some() {
                                "Leave blank to keep the saved tenant"
                            } else {
                                "common (personal and work), organizations, consumers, or tenant ID"
                            },
                            false,
                            false,
                            cx,
                        ))
                        .child(stored_value_line(
                            microsoft_tenant_id.is_some(),
                            microsoft_tenant_id,
                            privacy,
                        )),
                )
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(note_text("Stored on this computer."))
                        .child(
                            compact_button(
                                "save-microsoft-btn",
                                "Save Microsoft settings",
                                ActionKind::Primary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                |inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.save_microsoft_config(cx);
                                    }
                                },
                            )),
                        ),
                );
            ms_rows.push(body.into_any_element());
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(settings_card(google_rows))
            .child(settings_card(ms_rows))
    }
}
