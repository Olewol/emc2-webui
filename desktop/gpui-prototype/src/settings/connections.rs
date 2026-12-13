use gpui::{Context, Div, div, prelude::*};

use crate::Inbox;

use super::{
    ActionKind, JEV_PROVIDERS, SettingsField, compact_button, section_heading, setting_row,
    settings_card, status_pill,
};

impl Inbox {
    fn save_google_config(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let client_id = self.settings_pages.google_client_id.trim().to_owned();
        let client_secret = self.settings_pages.google_client_secret.trim().to_owned();
        if client_id.is_empty() && client_secret.is_empty() {
            self.settings_pages.error =
                Some("Enter a Google Client ID or Client Secret to save.".to_owned());
            cx.notify();
            return;
        }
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
                None,
                None,
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.google_client_secret.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status =
                            Some("Google sign-in settings saved.".to_owned());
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

    fn save_jev_config(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let provider = self.settings_pages.jev_provider.clone();
        let api_key = self.settings_pages.jev_api_key.trim().to_owned();
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.save_config(
                &csrf,
                None,
                None,
                Some(provider.as_str()),
                (!api_key.is_empty()).then_some(api_key.as_str()),
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.jev_api_key.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status =
                            Some("Sorting provider settings saved.".to_owned());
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


    pub(crate) fn connections_section(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.settings_pages.busy;
        let google_configured = self.snapshot.as_ref().is_some_and(|s| s.google_configured);
        let jev_configured = self.snapshot.as_ref().is_some_and(|s| s.jev_configured);

        let google_card = settings_card(vec![
            setting_row(
                "Google OAuth",
                Some("Desktop credentials used when connecting Gmail accounts.".into()),
                status_pill(
                    if google_configured {
                        "Configured"
                    } else {
                        "Not configured"
                    },
                    google_configured,
                ),
            ),
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.settings_text_box(
                    "google-client-id-input",
                    SettingsField::GoogleClientId,
                    &self.settings_pages.google_client_id,
                    "Google Client ID",
                    false,
                    false,
                    cx,
                ))
                .child(self.settings_text_box(
                    "google-client-secret-input",
                    SettingsField::GoogleClientSecret,
                    &self.settings_pages.google_client_secret,
                    if google_configured {
                        "Saved — enter a new Client Secret to replace"
                    } else {
                        "Google Client Secret"
                    },
                    true,
                    false,
                    cx,
                ))
                .child(div().flex().justify_end().child(
                    compact_button("save-google-btn", "Save Google", ActionKind::Primary, !busy).on_click(
                        cx.listener(|inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.save_google_config(cx);
                            }
                        }),
                    ),
                ))
                .into_any_element(),
        ]);

        let current_provider_label = JEV_PROVIDERS
            .iter()
            .find(|(id, _)| *id == self.settings_pages.jev_provider)
            .map_or("Typesafe", |(_, label)| *label);
        let provider_open = self.settings_pages.jev_provider_menu_open;
        let mut jev_rows = vec![
            setting_row(
                "Sorting provider (Jev)",
                Some("Optional AI decision model for classifying incoming mail.".into()),
                status_pill(
                    if jev_configured {
                        "Configured"
                    } else {
                        "Not configured"
                    },
                    jev_configured,
                ),
            ),
            setting_row(
                "Provider",
                Some("Choose which model host runs automatic mail classification.".into()),
                crate::ui::dropdown_trigger(
                    "jev-provider-dropdown",
                    "jev-provider-chevron",
                    current_provider_label,
                    provider_open,
                    !busy,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    if !inbox.settings_pages.busy {
                        inbox.settings_pages.jev_provider_menu_open =
                            !inbox.settings_pages.jev_provider_menu_open;
                        cx.notify();
                    }
                })),
            ),
        ];
        if provider_open {
            jev_rows.push(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .child(crate::ui::dropdown_menu(
                        "jev-provider-menu",
                        JEV_PROVIDERS
                            .into_iter()
                            .map(|(id, label)| {
                                let detail = match id {
                                    "vercel" => "Vercel AI Gateway",
                                    "openrouter" => "OpenRouter model routing",
                                    _ => "Default Emc² sorting endpoint",
                                };
                                crate::ui::dropdown_item(
                                    match id {
                                        "vercel" => "jev-prov-vercel",
                                        "openrouter" => "jev-prov-openrouter",
                                        _ => "jev-prov-typesafe",
                                    },
                                    label,
                                    Some(detail.into()),
                                    self.settings_pages.jev_provider == id,
                                )
                                .on_click(cx.listener(move |inbox, _, _, cx| {
                                    inbox.settings_pages.jev_provider = id.to_owned();
                                    inbox.settings_pages.jev_provider_menu_open = false;
                                    cx.notify();
                                }))
                                .into_any_element()
                            })
                            .collect(),
                    ))
                    .into_any_element(),
            );
        }
        jev_rows.push(
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.settings_text_box(
                    "jev-api-key-input",
                    SettingsField::JevApiKey,
                    &self.settings_pages.jev_api_key,
                    if jev_configured {
                        "Saved — enter a new API key to replace"
                    } else {
                        "Provider API key"
                    },
                    true,
                    false,
                    cx,
                ))
                .child(div().flex().justify_end().child(
                    compact_button("save-jev-btn", "Save provider", ActionKind::Primary, !busy).on_click(
                        cx.listener(|inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.save_jev_config(cx);
                            }
                        }),
                    ),
                ))
                .into_any_element(),
        );
        let jev_card = settings_card(jev_rows);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(google_card)
            .child(section_heading("Sorting model"))
            .child(jev_card)
    }

}
