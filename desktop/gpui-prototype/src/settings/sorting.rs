use emc2_gpui_prototype::mail::{
    AutoLabel, AutoLabelDefinition, AutoLabelMatch, InboxAutopilot,
};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme};

use super::{
    AUTO_LABEL_TABS, ActionKind, AutoLabelEditor, RULE_OTHER_TABS, RuleDraft, SettingsField,
    compact_button, section_heading, segment_tab, segmented_group, setting_row, settings_card,
    switch, toggle_chip,
};

const AUTOPILOT_CATEGORIES: [(&str, &str, &str); 5] = [
    (
        "newsletters",
        "Newsletters",
        "Digests, Substack, mailing lists",
    ),
    (
        "promotions",
        "Promotions",
        "Sales, coupons, marketing offers",
    ),
    ("social", "Social", "Social network alerts and mentions"),
    (
        "updates",
        "Updates",
        "Shipping, account notices, automated updates",
    ),
    (
        "transactions",
        "Transactions",
        "Receipts, invoices, bank alerts",
    ),
];

impl Inbox {
    fn save_autopilot(&mut self, next: InboxAutopilot, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let previous = self
            .snapshot
            .as_ref()
            .map(|s| s.inbox_autopilot.clone())
            .unwrap_or_default();
        if let Some(snapshot) = &mut self.snapshot {
            snapshot.inbox_autopilot = next.clone();
        }
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.save_inbox_autopilot(&csrf, &next) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(saved) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.inbox_autopilot = saved;
                        }
                        inbox.settings_pages.status = Some("Inbox Autopilot updated.".to_owned());
                    }
                    Err(err) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.inbox_autopilot = previous;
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

    fn toggle_autopilot_enabled(&mut self, cx: &mut Context<Self>) {
        let mut next = self
            .snapshot
            .as_ref()
            .map(|s| s.inbox_autopilot.clone())
            .unwrap_or_default();
        next.enabled = !next.enabled;
        if next.enabled && next.tabs.is_empty() {
            self.settings_pages.status = None;
            self.settings_pages.error =
                Some("Pick at least one category before turning Inbox Autopilot on.".into());
            cx.notify();
            return;
        }
        self.save_autopilot(next, cx);
    }

    fn toggle_autopilot_category(&mut self, key: &str, cx: &mut Context<Self>) {
        let mut next = self
            .snapshot
            .as_ref()
            .map(|s| s.inbox_autopilot.clone())
            .unwrap_or_default();
        if let Some(pos) = next.tabs.iter().position(|tab| tab == key) {
            next.tabs.remove(pos);
            if next.tabs.is_empty() {
                next.enabled = false;
            }
        } else {
            next.tabs.push(key.to_owned());
        }
        self.save_autopilot(next, cx);
    }

    fn start_new_auto_label(&mut self, cx: &mut Context<Self>) {
        let accounts = self.rail_accounts();
        let account_id = self
            .account_filter
            .clone()
            .filter(|id| accounts.iter().any(|a| &a.id == id))
            .or_else(|| accounts.first().map(|a| a.id.clone()));
        let Some(account_id) = account_id else {
            self.settings_pages.error =
                Some("Connect an account before creating an Auto Label.".to_owned());
            cx.notify();
            return;
        };
        self.settings_pages.auto_label_editor = Some(AutoLabelEditor::new_for_account(account_id));
        self.settings_pages.active_field = Some(SettingsField::AutoLabelName);
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
    }

    fn edit_auto_label(&mut self, label: AutoLabel, cx: &mut Context<Self>) {
        self.settings_pages.auto_label_editor = Some(AutoLabelEditor::from_existing(&label));
        self.settings_pages.active_field = Some(SettingsField::AutoLabelName);
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
    }

    fn cancel_auto_label_editor(&mut self, cx: &mut Context<Self>) {
        self.settings_pages.auto_label_editor = None;
        if matches!(
            self.settings_pages.active_field,
            Some(
                SettingsField::AutoLabelName
                    | SettingsField::AutoLabelQuery
                    | SettingsField::AutoLabelPrompt
                    | SettingsField::AutoLabelExcept
            )
        ) {
            self.settings_pages.active_field = None;
        }
        cx.notify();
    }

    fn validated_auto_label_editor(
        &self,
    ) -> Result<(AutoLabelDefinition, Option<(String, String)>), String> {
        let editor = self
            .settings_pages
            .auto_label_editor
            .as_ref()
            .ok_or_else(|| "Open an Auto Label first.".to_owned())?;
        let mut def = editor.definition.clone();
        def.name = def.name.trim().to_owned();
        if def.name.is_empty() {
            return Err("Give the Auto Label a name.".to_owned());
        }
        match &mut def.match_rule {
            AutoLabelMatch::Filter { query } => {
                *query = query.trim().to_owned();
                if query.is_empty() {
                    return Err("Enter a filter query for this Auto Label.".to_owned());
                }
            }
            AutoLabelMatch::Ai { prompt } => {
                *prompt = prompt.trim().to_owned();
                if prompt.is_empty() {
                    return Err("Describe what this AI Auto Label should match.".to_owned());
                }
            }
        }
        def.except = def
            .except
            .take()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        Ok((def, editor.previous.clone()))
    }

    fn preview_auto_label_editor(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let (definition, previous) = match self.validated_auto_label_editor() {
            Ok(pair) => pair,
            Err(message) => {
                self.settings_pages.error = Some(message);
                cx.notify();
                return;
            }
        };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let expected_def = definition.clone();
        let expected_prev = previous.clone();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            let edit_ref = previous
                .as_ref()
                .map(|(id, rev)| (id.as_str(), rev.as_str()));
            api.preview_auto_label(&csrf, &definition, edit_ref, false)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(preview) => {
                        if let Ok((current_def, current_prev)) =
                            inbox.validated_auto_label_editor()
                            && current_def == expected_def
                            && current_prev == expected_prev
                            && let Some(editor) = &mut inbox.settings_pages.auto_label_editor
                        {
                            editor.apply_preview = !preview.changes.is_empty();
                            editor.preview = Some(preview);
                        }
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save_auto_label_editor(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let (definition, previous) = match self.validated_auto_label_editor() {
            Ok(pair) => pair,
            Err(message) => {
                self.settings_pages.error = Some(message);
                cx.notify();
                return;
            }
        };
        let existing_token = self
            .settings_pages
            .auto_label_editor
            .as_ref()
            .and_then(|e| e.preview.as_ref().map(|p| p.token.clone()));
        let apply_preview = self
            .settings_pages
            .auto_label_editor
            .as_ref()
            .is_some_and(|e| e.apply_preview && e.preview.is_some());
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            let token = match existing_token {
                Some(tok) => tok,
                None => {
                    let edit_ref = previous
                        .as_ref()
                        .map(|(id, rev)| (id.as_str(), rev.as_str()));
                    api.preview_auto_label(&csrf, &definition, edit_ref, false)?
                        .token
                }
            };
            api.save_auto_label(&csrf, &token, apply_preview)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(_) => {
                        inbox.settings_pages.auto_label_editor = None;
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status = Some("Auto Label saved.".to_owned());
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

    fn control_auto_label(
        &mut self,
        id: String,
        revision: String,
        action: &'static str,
        position: usize,
        success_msg: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.control_auto_label(&csrf, &id, &revision, action, position)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.status = Some(success_msg.to_owned());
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

    fn delete_auto_label(&mut self, id: String, revision: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let delete_id = id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_auto_label(&csrf, &delete_id, &revision) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.auto_labels.retain(|l| l.id != id);
                        }
                        if inbox
                            .settings_pages
                            .auto_label_editor
                            .as_ref()
                            .and_then(|e| e.previous.as_ref().map(|(pid, _)| pid.as_str()))
                            == Some(id.as_str())
                        {
                            inbox.settings_pages.auto_label_editor = None;
                        }
                        inbox.settings_pages.status = Some("Auto Label deleted.".to_owned());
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

    fn undo_auto_label_run(&mut self, run_id: String, account_id: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.undo_auto_label_run(&csrf, &run_id, &account_id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.status = Some("Auto Label run undone.".to_owned());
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

    fn save_new_rule(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let accounts = self.rail_accounts();
        let account_id = self
            .settings_pages
            .rule_draft
            .account_id
            .clone()
            .filter(|id| accounts.iter().any(|a| &a.id == id))
            .or_else(|| self.account_filter.clone())
            .or_else(|| (accounts.len() == 1).then(|| accounts[0].id.clone()));
        let Some(account_id) = account_id else {
            self.settings_pages.error = Some(if accounts.is_empty() {
                "Connect an account before creating a sorting rule.".to_owned()
            } else {
                "Choose which account this sorting rule applies to.".to_owned()
            });
            cx.notify();
            return;
        };
        let draft = self.settings_pages.rule_draft.clone();
        let sender = draft.sender.trim().to_owned();
        let instruction = draft.instruction.trim().to_owned();
        if sender.is_empty() || instruction.is_empty() {
            self.settings_pages.error =
                Some("Enter both a sender email address and an instruction.".to_owned());
            cx.notify();
            return;
        }
        let category = if draft.important {
            "important"
        } else {
            "other"
        };
        let tab = if draft.important {
            Some("primary")
        } else {
            Some(draft.tab)
        };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            api.save_rule(
                &csrf,
                &account_id,
                &sender,
                &instruction,
                category,
                tab,
                draft.relevance,
                draft.apply_existing,
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        inbox.settings_pages.rule_draft = RuleDraft::default();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.status = Some("Sorting rule saved.".to_owned());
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

    fn delete_rule(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let delete_id = id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_rule(&csrf, &delete_id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.rules.retain(|rule| rule.id != id);
                        }
                        inbox.settings_pages.status = Some("Sorting rule deleted.".to_owned());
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

    fn autopilot_card(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let autopilot = self
            .snapshot
            .as_ref()
            .map(|s| s.inbox_autopilot.clone())
            .unwrap_or_default();
        let busy = self.settings_pages.busy;

        let mut rows: Vec<AnyElement> = vec![setting_row(
            "Inbox Autopilot",
            Some(
                "Automatically route newsletters, receipts, and updates out of Primary into Inbox tabs."
                    .into(),
            ),
            switch("autopilot-enabled", autopilot.enabled).on_click(cx.listener(
                |inbox, _, _, cx| {
                    if !inbox.settings_pages.busy {
                        inbox.toggle_autopilot_enabled(cx);
                    }
                },
            )),
        )];

        if autopilot.enabled {
            for (key, label, desc) in AUTOPILOT_CATEGORIES {
                let on = autopilot.tabs.iter().any(|tab| tab == key);
                rows.push(setting_row(
                    label,
                    Some(desc.into()),
                    switch(SharedString::from(format!("autopilot-cat-{key}")), on).on_click(
                        cx.listener(move |inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.toggle_autopilot_category(key, cx);
                            }
                        }),
                    ),
                ));
            }
        }

        let details_open = self.settings_pages.sorting_details_open;
        rows.push(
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
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(theme::LABEL_SIZE))
                                .text_color(rgb(palette.ink))
                                .child("Sorting details"),
                        )
                        .child(
                            compact_button(
                                "sorting-details-toggle",
                                if details_open { "Hide" } else { "Show" },
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                inbox.settings_pages.sorting_details_open ^= true;
                                cx.notify();
                            })),
                        ),
                )
                .when(details_open, |panel| {
                    panel.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("1. Taught sender rules and Auto Labels run first.")
                            .child(
                                "2. Configured AI sorting classifies remaining mail when enabled.",
                            )
                            .child(
                                "3. Built-in sender and header signals catch newsletters, receipts, social alerts, and automated updates.",
                            ),
                    )
                })
                .into_any_element(),
        );

        settings_card(rows)
    }

    fn auto_labels_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let accounts = self.rail_accounts();
        let labels = self
            .snapshot
            .as_ref()
            .map_or(&[][..], |s| s.auto_labels.as_slice());
        let runs: Vec<_> = self
            .snapshot
            .as_ref()
            .map_or(&[][..], |s| s.auto_label_runs.as_slice())
            .iter()
            .filter(|run| run.undone_at.is_none() && run.count > 0)
            .take(5)
            .collect();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(section_heading("Auto Labels"))
            .when(self.settings_pages.auto_label_editor.is_none(), |row| {
                row.child(
                    compact_button(
                        "auto-label-new-btn",
                        "New Auto Label",
                        ActionKind::Secondary,
                        !busy,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.start_new_auto_label(cx);
                    })),
                )
            });

        let editor_card = self.settings_pages.auto_label_editor.as_ref().map(|editor| {
            let ai_mode = matches!(editor.definition.match_rule, AutoLabelMatch::Ai { .. });
            let preview_panel = editor.preview.as_ref().map(|preview| {
                let sample_rows: Vec<AnyElement> = preview
                    .matches
                    .iter()
                    .take(5)
                    .enumerate()
                    .map(|(idx, item)| {
                        let line = if self.settings.privacy {
                            format!("Matched message {}", idx + 1)
                        } else if item.subject.trim().is_empty() {
                            "(no subject)".to_owned()
                        } else {
                            item.subject.clone()
                        };
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(line)
                            .into_any_element()
                    })
                    .collect();
                let summary = format!(
                    "Matched {} of {} examined message{} ({} will change)",
                    preview.matches.len(),
                    preview.examined,
                    if preview.examined == 1 { "" } else { "s" },
                    preview.changes.len()
                );
                div()
                    .p_3()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .border_1()
                    .border_color(rgb(palette.rule))
                    .bg(rgb(palette.soft))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.ink))
                            .child(summary),
                    )
                    .children(sample_rows)
                    .when(!preview.changes.is_empty(), |box_div| {
                        box_div.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    switch("auto-label-apply-existing", editor.apply_preview)
                                        .on_click(cx.listener(|inbox, _, _, cx| {
                                            if let Some(ed) =
                                                &mut inbox.settings_pages.auto_label_editor
                                            {
                                                ed.apply_preview ^= true;
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::PREVIEW_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child(format!(
                                            "Apply to {} previewed email{} when saving",
                                            preview.changes.len(),
                                            if preview.changes.len() == 1 { "" } else { "s" }
                                        )),
                                ),
                        )
                    })
            });

            let match_input = match &editor.definition.match_rule {
                AutoLabelMatch::Ai { prompt } => self.settings_text_box(
                    "auto-label-prompt-input",
                    SettingsField::AutoLabelPrompt,
                    prompt,
                    "Describe which emails should receive this label",
                    false,
                    true,
                    cx,
                ),
                AutoLabelMatch::Filter { query } => self.settings_text_box(
                    "auto-label-query-input",
                    SettingsField::AutoLabelQuery,
                    query,
                    "Filter query (e.g. from:stripe.com subject:invoice)",
                    false,
                    false,
                    cx,
                ),
            };
            let except_value = editor.definition.except.as_deref().unwrap_or("");

            settings_card(vec![
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.ink))
                            .child(if editor.previous.is_some() {
                                "Edit Auto Label"
                            } else {
                                "New Auto Label"
                            }),
                    )
                    .when(accounts.len() > 1 && editor.previous.is_none(), |form| {
                        form.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_size(px(theme::PREVIEW_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child("Account"),
                                )
                                .child(div().flex().flex_wrap().gap_1p5().children(
                                    accounts.iter().enumerate().map(|(index, account)| {
                                        let account_id = account.id.clone();
                                        let active =
                                            editor.definition.account_id == account.id;
                                        let label = self.account_label(index, account);
                                        toggle_chip(
                                            SharedString::from(format!(
                                                "auto-label-account-{index}"
                                            )),
                                            label,
                                            active,
                                        )
                                        .on_click(cx.listener(
                                            move |inbox, _, _, cx| {
                                                if let Some(ed) =
                                                    &mut inbox.settings_pages.auto_label_editor
                                                {
                                                    ed.definition.account_id = account_id.clone();
                                                    ed.clear_preview();
                                                    cx.notify();
                                                }
                                            },
                                        ))
                                    }),
                                )),
                        )
                    })
                    .child(self.settings_text_box(
                        "auto-label-name-input",
                        SettingsField::AutoLabelName,
                        &editor.definition.name,
                        "Label name (e.g. Receipts, VIP, Shipping)",
                        false,
                        false,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("Match mode"),
                            )
                            .child(segmented_group([
                                segment_tab("auto-label-mode-filter", "Filter", None, !ai_mode)
                                    .on_click(cx.listener(|inbox, _, _, cx| {
                                        if let Some(ed) =
                                            &mut inbox.settings_pages.auto_label_editor
                                            && matches!(
                                                ed.definition.match_rule,
                                                AutoLabelMatch::Ai { .. }
                                            )
                                        {
                                            ed.definition.match_rule = AutoLabelMatch::Filter {
                                                query: String::new(),
                                            };
                                            ed.clear_preview();
                                            cx.notify();
                                        }
                                    })),
                                segment_tab("auto-label-mode-ai", "AI", None, ai_mode).on_click(
                                    cx.listener(|inbox, _, _, cx| {
                                        if let Some(ed) =
                                            &mut inbox.settings_pages.auto_label_editor
                                            && matches!(
                                                ed.definition.match_rule,
                                                AutoLabelMatch::Filter { .. }
                                            )
                                        {
                                            ed.definition.match_rule = AutoLabelMatch::Ai {
                                                prompt: String::new(),
                                            };
                                            ed.clear_preview();
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ])),
                    )
                    .child(match_input)
                    .child(self.settings_text_box(
                        "auto-label-except-input",
                        SettingsField::AutoLabelExcept,
                        except_value,
                        "Optional exception filter (e.g. from:noreply@example.com)",
                        false,
                        false,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("Optional Inbox tab destination"),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(
                                std::iter::once((None, "Label only"))
                                    .chain(
                                        AUTO_LABEL_TABS
                                            .into_iter()
                                            .map(|(id, label)| (Some(id), label)),
                                    )
                                    .map(|(tab_opt, label)| {
                                        let id_str = tab_opt.unwrap_or("none");
                                        let active = editor.definition.tab.as_deref() == tab_opt;
                                        toggle_chip(
                                            SharedString::from(format!("auto-label-tab-{id_str}")),
                                            label,
                                            active,
                                        )
                                        .on_click(cx.listener(
                                            move |inbox, _, _, cx| {
                                                if let Some(ed) =
                                                    &mut inbox.settings_pages.auto_label_editor
                                                {
                                                    ed.definition.tab =
                                                        tab_opt.map(str::to_owned);
                                                    ed.clear_preview();
                                                    cx.notify();
                                                }
                                            },
                                        ))
                                    }),
                            )),
                    )
                    .children(preview_panel)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                compact_button(
                                    "auto-label-preview-btn",
                                    "Preview matches",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.preview_auto_label_editor(cx);
                                    }
                                })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        compact_button(
                                            "auto-label-cancel-btn",
                                            "Cancel",
                                            ActionKind::Secondary,
                                            !busy,
                                        )
                                        .on_click(cx.listener(|inbox, _, _, cx| {
                                            inbox.cancel_auto_label_editor(cx);
                                        })),
                                    )
                                    .child(
                                        compact_button(
                                            "auto-label-save-btn",
                                            "Save Auto Label",
                                            ActionKind::Primary,
                                            !busy,
                                        )
                                        .on_click(cx.listener(|inbox, _, _, cx| {
                                            if !inbox.settings_pages.busy {
                                                inbox.save_auto_label_editor(cx);
                                            }
                                        })),
                                    ),
                            ),
                    )
                    .into_any_element(),
            ])
        });

        let label_rows: Vec<AnyElement> = if labels.is_empty() {
            vec![setting_row(
                "No Auto Labels yet",
                Some(
                    "Create an Auto Label to automatically tag or route matching incoming mail."
                        .into(),
                ),
                div(),
            )]
        } else {
            let mut per_account_counts: std::collections::HashMap<&str, usize> =
                std::collections::HashMap::new();
            for label in labels {
                *per_account_counts
                    .entry(label.account_id.as_str())
                    .or_insert(0) += 1;
            }
            let mut per_account_seen: std::collections::HashMap<&str, usize> =
                std::collections::HashMap::new();
            labels
                .iter()
                .enumerate()
                .map(|(index, label)| {
                    let acct_pos = {
                        let entry = per_account_seen
                            .entry(label.account_id.as_str())
                            .or_insert(0);
                        let pos = *entry;
                        *entry += 1;
                        pos
                    };
                    let acct_count = per_account_counts
                        .get(label.account_id.as_str())
                        .copied()
                        .unwrap_or(1);
                    let edit_label = label.clone();
                    let pause_id = label.id.clone();
                    let pause_rev = label.revision.clone();
                    let pause_action = if label.paused { "resume" } else { "pause" };
                    let pause_msg = if label.paused {
                        "Auto Label resumed."
                    } else {
                        "Auto Label paused."
                    };
                    let up_id = label.id.clone();
                    let up_rev = label.revision.clone();
                    let down_id = label.id.clone();
                    let down_rev = label.revision.clone();
                    let del_id = label.id.clone();
                    let del_rev = label.revision.clone();
                    let mut parts = Vec::new();
                    parts.push(if label.paused { "Paused" } else { "Active" }.to_owned());
                    if !self.settings.privacy {
                        match &label.match_rule {
                            AutoLabelMatch::Filter { query } => {
                                parts.push(format!("Filter: {query}"));
                            }
                            AutoLabelMatch::Ai { prompt } => {
                                parts.push(format!("AI: {prompt}"));
                            }
                        }
                    } else {
                        parts.push(match &label.match_rule {
                            AutoLabelMatch::Filter { .. } => "Filter".to_owned(),
                            AutoLabelMatch::Ai { .. } => "AI".to_owned(),
                        });
                    }
                    if let Some(tab) = &label.tab {
                        parts.push(format!("Tab: {tab}"));
                    }
                    let title = if self.settings.privacy {
                        format!("Auto Label {}", index + 1)
                    } else {
                        label.name.clone()
                    };
                    let controls = div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .when(acct_pos > 0, |row| {
                            row.child(
                                compact_button(
                                    SharedString::from(format!("auto-label-up-{index}")),
                                    "Up",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(
                                    move |inbox, _, _, cx| {
                                        if !inbox.settings_pages.busy {
                                            inbox.control_auto_label(
                                                up_id.clone(),
                                                up_rev.clone(),
                                                "up",
                                                acct_pos,
                                                "Auto Label order updated.",
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                        })
                        .when(acct_pos + 1 < acct_count, |row| {
                            row.child(
                                compact_button(
                                    SharedString::from(format!("auto-label-down-{index}")),
                                    "Down",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(
                                    move |inbox, _, _, cx| {
                                        if !inbox.settings_pages.busy {
                                            inbox.control_auto_label(
                                                down_id.clone(),
                                                down_rev.clone(),
                                                "down",
                                                acct_pos,
                                                "Auto Label order updated.",
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                        })
                        .child(
                            compact_button(
                                SharedString::from(format!("auto-label-pause-{index}")),
                                if label.paused { "Resume" } else { "Pause" },
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                if !inbox.settings_pages.busy {
                                    inbox.control_auto_label(
                                        pause_id.clone(),
                                        pause_rev.clone(),
                                        pause_action,
                                        acct_pos,
                                        pause_msg,
                                        cx,
                                    );
                                }
                            })),
                        )
                        .child(
                            compact_button(
                                SharedString::from(format!("auto-label-edit-{index}")),
                                "Edit",
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                inbox.edit_auto_label(edit_label.clone(), cx);
                            })),
                        )
                        .child(
                            compact_button(
                                SharedString::from(format!("auto-label-del-{index}")),
                                "Delete",
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                if !inbox.settings_pages.busy {
                                    inbox.delete_auto_label(
                                        del_id.clone(),
                                        del_rev.clone(),
                                        cx,
                                    );
                                }
                            })),
                        );

                    setting_row(title, Some(SharedString::from(parts.join(" · "))), controls)
                })
                .collect()
        };

        let runs_card = (!runs.is_empty()).then(|| {
            let run_rows: Vec<AnyElement> = runs
                .into_iter()
                .enumerate()
                .map(|(index, run)| {
                    let run_id = run.id.clone();
                    let account_id = run.account_id.clone();
                    let label_name = if self.settings.privacy {
                        format!("Auto Label run {}", index + 1)
                    } else {
                        labels
                            .iter()
                            .find(|l| l.id == run.label_id)
                            .map(|l| l.name.clone())
                            .unwrap_or_else(|| "Auto Label".to_owned())
                    };
                    let detail = format!(
                        "Updated {} message{}",
                        run.count,
                        if run.count == 1 { "" } else { "s" }
                    );
                    setting_row(
                        label_name,
                        Some(SharedString::from(detail)),
                        compact_button(
                            SharedString::from(format!("auto-label-undo-{index}")),
                            "Undo",
                            ActionKind::Secondary,
                            !busy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.undo_auto_label_run(
                                    run_id.clone(),
                                    account_id.clone(),
                                    cx,
                                );
                            }
                        })),
                    )
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_heading("Recent Auto Label runs"))
                .child(settings_card(run_rows))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(header)
            .children(editor_card)
            .child(settings_card(label_rows))
            .children(runs_card)
    }

    pub(crate) fn sorting_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let rules = self
            .snapshot
            .as_ref()
            .map_or(&[][..], |s| s.rules.as_slice());
        let busy = self.settings_pages.busy;
        let draft = &self.settings_pages.rule_draft;

        let rule_rows: Vec<AnyElement> = if rules.is_empty() {
            vec![setting_row(
                "No sorting rules yet",
                Some("Add a sender rule below to teach Emc² how to classify future mail.".into()),
                div(),
            )]
        } else {
            rules
                .iter()
                .enumerate()
                .map(|(index, rule)| {
                    let del_id = rule.id.clone();
                    let target = rule
                        .tab
                        .as_deref()
                        .unwrap_or(if rule.category == "important" {
                            "primary"
                        } else {
                            "other"
                        });
                    let (title, detail) = if self.settings.privacy {
                        (
                            format!("Sender rule {}", index + 1),
                            format!("{target} · P{}", rule.relevance),
                        )
                    } else {
                        (
                            rule.sender.clone(),
                            format!("{} · {} · P{}", rule.instruction, target, rule.relevance),
                        )
                    };
                    setting_row(
                        title,
                        Some(SharedString::from(detail)),
                        compact_button(
                            SharedString::from(format!("delete-rule-{index}")),
                            "Delete",
                            ActionKind::Secondary,
                            !busy,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                inbox.delete_rule(del_id.clone(), cx);
                            }
                        })),
                    )
                })
                .collect()
        };

        let accounts = self.rail_accounts();
        let selected_rule_account = self
            .settings_pages
            .rule_draft
            .account_id
            .clone()
            .or_else(|| self.account_filter.clone())
            .or_else(|| (accounts.len() == 1).then(|| accounts[0].id.clone()));
        let add_card = settings_card(vec![
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_3()
                .when(accounts.len() > 1, |form| {
                    form.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child("Account"),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(
                                accounts.iter().enumerate().map(|(index, account)| {
                                    let account_id = account.id.clone();
                                    let active = selected_rule_account.as_deref()
                                        == Some(account.id.as_str());
                                    let label = self.account_label(index, account);
                                    toggle_chip(
                                        SharedString::from(format!("rule-account-{index}")),
                                        label,
                                        active,
                                    )
                                    .on_click(cx.listener(
                                        move |inbox, _, _, cx| {
                                            inbox.settings_pages.rule_draft.account_id =
                                                Some(account_id.clone());
                                            cx.notify();
                                        },
                                    ))
                                }),
                            )),
                    )
                })
                .child(self.settings_text_box(
                    "rule-sender-input",
                    SettingsField::RuleSender,
                    &draft.sender,
                    "Sender email (e.g. billing@example.com)",
                    false,
                    false,
                    cx,
                ))
                .child(self.settings_text_box(
                    "rule-instruction-input",
                    SettingsField::RuleInstruction,
                    &draft.instruction,
                    "Reason or sorting instruction",
                    false,
                    false,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(segmented_group([
                            segment_tab("rule-cat-important", "Important", None, draft.important)
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_pages.rule_draft.important = true;
                                    cx.notify();
                                })),
                            segment_tab("rule-cat-other", "Other", None, !draft.important)
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_pages.rule_draft.important = false;
                                    cx.notify();
                                })),
                        ]))
                        .child(segmented_group(
                            [(1u8, "Low"), (2, "Medium"), (3, "High")].into_iter().map(
                                |(level, label)| {
                                    let id = match level {
                                        1 => "rule-rel-1",
                                        2 => "rule-rel-2",
                                        _ => "rule-rel-3",
                                    };
                                    segment_tab(id, label, None, draft.relevance == level)
                                        .on_click(cx.listener(move |inbox, _, _, cx| {
                                            inbox.settings_pages.rule_draft.relevance = level;
                                            cx.notify();
                                        }))
                                },
                            ),
                        )),
                )
                .when(!draft.important, |form| {
                    form.child(div().flex().flex_wrap().gap_2().children(
                        RULE_OTHER_TABS.into_iter().map(|(id, label)| {
                            toggle_chip(
                                SharedString::from(format!("rule-tab-{id}")),
                                label,
                                draft.tab == id,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    inbox.settings_pages.rule_draft.tab = id;
                                    cx.notify();
                                },
                            ))
                        }),
                    ))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    switch("rule-apply-existing", draft.apply_existing).on_click(
                                        cx.listener(|inbox, _, _, cx| {
                                            inbox.settings_pages.rule_draft.apply_existing ^= true;
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::PREVIEW_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child("Apply to matching existing mail"),
                                ),
                        )
                        .child(
                            compact_button("rule-save-btn", "Save rule", ActionKind::Primary, !busy)
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    if !inbox.settings_pages.busy {
                                        inbox.save_new_rule(cx);
                                    }
                                })),
                        ),
                )
                .into_any_element(),
        ]);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.autopilot_card(cx))
            .child(self.auto_labels_section(cx))
            .child(section_heading("Taught senders"))
            .child(settings_card(rule_rows))
            .child(section_heading("Add sender rule"))
            .child(add_card)
    }
}
