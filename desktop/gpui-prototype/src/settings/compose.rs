use emc2_gpui_prototype::mail::{ComposePreferences, MessageTemplate};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, now_millis, theme};

use super::{
    ActionKind, ComposeSaveKind, SettingsField, TemplateDraft, compact_button, section_heading,
    segment_tab, segmented_group, setting_row, settings_card,
};

impl Inbox {
    fn save_compose_preferences(
        &mut self,
        next: ComposePreferences,
        kind: ComposeSaveKind,
        success_note: &'static str,
        cx: &mut Context<Self>,
    ) {
        if self.settings_pages.busy {
            return;
        }
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.save_compose_preferences(&csrf, &next) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(saved) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.compose_preferences = saved.clone();
                        }
                        match kind {
                            ComposeSaveKind::Signature(account_id) => {
                                let sig = saved
                                    .signatures
                                    .get(&account_id)
                                    .cloned()
                                    .unwrap_or_default();
                                inbox
                                    .settings_pages
                                    .signature_drafts
                                    .insert(account_id, sig);
                            }
                            ComposeSaveKind::Template => {
                                inbox.settings_pages.editing_template = None;
                            }
                            ComposeSaveKind::DeleteTemplate(deleted_id) => {
                                if inbox
                                    .settings_pages
                                    .editing_template
                                    .as_ref()
                                    .and_then(|t| t.id.as_deref())
                                    == Some(deleted_id.as_str())
                                {
                                    inbox.settings_pages.editing_template = None;
                                }
                            }
                            ComposeSaveKind::UndoDelay => {}
                        }
                        inbox.settings_pages.status = Some(success_note.to_owned());
                    }
                    Err(err) => {
                        inbox.settings_pages.error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }


    pub(crate) fn templates_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let prefs = self
            .snapshot
            .as_ref()
            .map(|s| s.compose_preferences.clone())
            .unwrap_or_default();
        let undo_secs = prefs.undo_send_seconds.unwrap_or(0);
        let accounts = self.rail_accounts();
        let busy = self.settings_pages.busy;

        let undo_card = settings_card(vec![setting_row(
            "Undo send delay",
            Some("Wait briefly before delivering outgoing email so you can cancel.".into()),
            segmented_group(
                [(0u64, "Off"), (5, "5s"), (10, "10s"), (30, "30s")]
                    .into_iter()
                    .map(|(secs, label)| {
                        let id = match secs {
                            0 => "undo-send-0",
                            5 => "undo-send-5",
                            10 => "undo-send-10",
                            _ => "undo-send-30",
                        };
                        segment_tab(id, label, None, undo_secs == secs).on_click(cx.listener(
                            move |inbox, _, _, cx| {
                                if inbox.settings_pages.busy {
                                    return;
                                }
                                let mut next = inbox
                                    .snapshot
                                    .as_ref()
                                    .map(|s| s.compose_preferences.clone())
                                    .unwrap_or_default();
                                next.undo_send_seconds = Some(secs);
                                inbox.save_compose_preferences(
                                    next,
                                    ComposeSaveKind::UndoDelay,
                                    "Undo send delay saved.",
                                    cx,
                                );
                            },
                        ))
                    }),
            ),
        )]);

        let signature_rows: Vec<AnyElement> = if accounts.is_empty() {
            vec![setting_row(
                "No connected accounts",
                Some("Add an email account first to configure a signature.".into()),
                div(),
            )]
        } else {
            accounts
                .iter()
                .enumerate()
                .map(|(index, account)| {
                    let account_id = account.id.clone();
                    let draft_value = self
                        .settings_pages
                        .signature_drafts
                        .get(&account_id)
                        .cloned()
                        .or_else(|| prefs.signatures.get(&account_id).cloned())
                        .unwrap_or_default();
                    let save_id = account_id.clone();
                    let label = self.account_label(index, account);
                    div()
                        .w_full()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(theme::LABEL_SIZE))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(palette.ink))
                                        .child(label),
                                )
                                .child(
                                    compact_button(
                                        SharedString::from(format!("save-sig-{index}")),
                                        "Save signature", ActionKind::Secondary,
                                        !busy,
                                    )
                                    .on_click(cx.listener(
                                        move |inbox, _, _, cx| {
                                            if inbox.settings_pages.busy {
                                                return;
                                            }
                                            let mut next = inbox
                                                .snapshot
                                                .as_ref()
                                                .map(|s| s.compose_preferences.clone())
                                                .unwrap_or_default();
                                            let text = inbox
                                                .settings_pages
                                                .signature_drafts
                                                .get(&save_id)
                                                .cloned()
                                                .unwrap_or_default();
                                            if text.trim().is_empty() {
                                                next.signatures.remove(&save_id);
                                            } else {
                                                next.signatures.insert(save_id.clone(), text);
                                            }
                                            inbox.save_compose_preferences(
                                                next,
                                                ComposeSaveKind::Signature(save_id.clone()),
                                                "Signature saved.",
                                                cx,
                                            );
                                        },
                                    )),
                                ),
                        )
                        .child(self.settings_text_box(
                            SharedString::from(format!("sig-input-{index}")),
                            SettingsField::Signature(account_id),
                            &draft_value,
                            "Add a sign-off appended to new messages…",
                            false,
                            true,
                            cx,
                        ))
                        .into_any_element()
                })
                .collect()
        };

        let mut template_rows: Vec<AnyElement> = vec![setting_row(
            "Message templates",
            Some("Insert reusable replies and follow-ups when composing.".into()),
            compact_button("settings-new-template", "New template", ActionKind::Secondary, !busy).on_click(
                cx.listener(|inbox, _, _, cx| {
                    inbox.settings_pages.editing_template = Some(TemplateDraft {
                        id: None,
                        name: String::new(),
                        subject: String::new(),
                        body: String::new(),
                    });
                    inbox.settings_pages.active_field = Some(SettingsField::TemplateName);
                    cx.notify();
                }),
            ),
        )];

        if let Some(draft) = &self.settings_pages.editing_template {
            template_rows.push(crate::ui::disclosure_body(
                "template-editor-reveal",
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.settings_text_box(
                        "template-name-input",
                        SettingsField::TemplateName,
                        &draft.name,
                        "Template name (required)",
                        false,
                        false,
                        cx,
                    ))
                    .child(self.settings_text_box(
                        "template-subject-input",
                        SettingsField::TemplateSubject,
                        &draft.subject,
                        "Default subject (optional)",
                        false,
                        false,
                        cx,
                    ))
                    .child(self.settings_text_box(
                        "template-body-input",
                        SettingsField::TemplateBody,
                        &draft.body,
                        "Template body…",
                        false,
                        true,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                compact_button("template-save", "Save template", ActionKind::Primary, !busy)
                                    .on_click(cx.listener(|inbox, _, _, cx| {
                                        if inbox.settings_pages.busy {
                                            return;
                                        }
                                        let Some(draft) =
                                            inbox.settings_pages.editing_template.clone()
                                        else {
                                            return;
                                        };
                                        let name = draft.name.trim().to_owned();
                                        if name.is_empty() {
                                            inbox.settings_pages.error =
                                                Some("Enter a name for the template.".to_owned());
                                            cx.notify();
                                            return;
                                        }
                                        let mut next = inbox
                                            .snapshot
                                            .as_ref()
                                            .map(|s| s.compose_preferences.clone())
                                            .unwrap_or_default();
                                        let id = draft
                                            .id
                                            .unwrap_or_else(|| format!("tpl-{}", now_millis()));
                                        let item = MessageTemplate {
                                            id: id.clone(),
                                            name,
                                            subject: draft.subject.replace(['\r', '\n'], " "),
                                            body: draft.body,
                                        };
                                        if let Some(existing) =
                                            next.templates.iter_mut().find(|t| t.id == id)
                                        {
                                            *existing = item;
                                        } else {
                                            next.templates.push(item);
                                        }
                                        inbox.save_compose_preferences(
                                            next,
                                            ComposeSaveKind::Template,
                                            "Template saved.",
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                compact_button("template-cancel", "Cancel", ActionKind::Secondary, !busy).on_click(
                                    cx.listener(|inbox, _, _, cx| {
                                        inbox.settings_pages.editing_template = None;
                                        inbox.settings_pages.active_field = None;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    ),
            ));
        }

        if prefs.templates.is_empty() && self.settings_pages.editing_template.is_none() {
            template_rows.push(setting_row(
                "No templates yet",
                Some("Create a template to reuse text across messages.".into()),
                div(),
            ));
        } else {
            for (index, tpl) in prefs.templates.iter().enumerate() {
                let edit_tpl = tpl.clone();
                let del_id = tpl.id.clone();
                let (title, detail) = if self.settings.privacy {
                    (format!("Template {}", index + 1), None)
                } else {
                    let preview = if !tpl.subject.is_empty() {
                        tpl.subject.clone()
                    } else {
                        tpl.body.lines().next().unwrap_or_default().to_owned()
                    };
                    (
                        tpl.name.clone(),
                        (!preview.is_empty()).then(|| SharedString::from(preview)),
                    )
                };
                template_rows.push(setting_row(
                    title,
                    detail,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            compact_button(
                                SharedString::from(format!("edit-tpl-{index}")),
                                "Edit", ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    inbox.settings_pages.editing_template = Some(TemplateDraft {
                                        id: Some(edit_tpl.id.clone()),
                                        name: edit_tpl.name.clone(),
                                        subject: edit_tpl.subject.clone(),
                                        body: edit_tpl.body.clone(),
                                    });
                                    inbox.settings_pages.active_field =
                                        Some(SettingsField::TemplateName);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            compact_button(
                                SharedString::from(format!("del-tpl-{index}")),
                                "Delete", ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    if inbox.settings_pages.busy {
                                        return;
                                    }
                                    let mut next = inbox
                                        .snapshot
                                        .as_ref()
                                        .map(|s| s.compose_preferences.clone())
                                        .unwrap_or_default();
                                    next.templates.retain(|t| t.id != del_id);
                                    inbox.save_compose_preferences(
                                        next,
                                        ComposeSaveKind::DeleteTemplate(del_id.clone()),
                                        "Template deleted.",
                                        cx,
                                    );
                                },
                            )),
                        ),
                ));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(undo_card)
            .child(section_heading("Signatures"))
            .child(settings_card(signature_rows))
            .child(section_heading("Templates"))
            .child(settings_card(template_rows))
    }

}
