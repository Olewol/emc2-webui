//! Dedicated full-page Drafts and Outbox section inside the working viewport.

use std::time::Duration;

use emc2_gpui_prototype::{
    compose::{Delivery, DraftSummary, Outbox, summary_outbox_status},
    mail_date,
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, prelude::*, px,
    rgb,
};

use crate::{
    Inbox, now_millis, theme,
    ui::{
        ActionKind, card, compact_button, count_badge, feedback_banner, icon_button,
        keep_pointer_focus, section_heading, status_pill, text_line,
    },
};

#[derive(Default)]
pub(crate) struct DraftsState {
    pub(crate) drafts: Vec<DraftSummary>,
    pub(crate) outbox: Vec<Outbox>,
    pub(crate) loading: bool,
    pub(crate) loaded: bool,
    pub(crate) failed: bool,
    pub(crate) busy: bool,
    pub(crate) status: Option<(String, bool)>,
    pub(crate) confirm_discard: Option<(String, String, u64)>,
}

impl DraftsState {
    pub(crate) fn has_active_outbox(&self) -> bool {
        self.outbox
            .iter()
            .any(|entry| matches!(entry.state, Delivery::Pending | Delivery::Submitting))
    }
}

fn format_draft_time(updated_at: u64, now: u64) -> String {
    if updated_at == 0 {
        return String::new();
    }
    let date = mail_date::day(updated_at);
    let today = mail_date::day(now);
    if date == today {
        mail_date::clock(updated_at)
    } else if today.previous_day() == Some(date) {
        format!("Yesterday, {}", mail_date::clock(updated_at))
    } else {
        mail_date::full_date(updated_at)
    }
}

fn drafts_subtitle(draft_count: usize, outbox_count: usize) -> String {
    match (draft_count, outbox_count) {
        (0, 0) => "Saved drafts and queued messages on this device.".into(),
        (d, 0) => format!(
            "{d} saved {}",
            if d == 1 { "draft" } else { "drafts" }
        ),
        (0, o) => format!("{o} in outbox"),
        (d, o) => format!(
            "{d} saved {} · {o} in outbox",
            if d == 1 { "draft" } else { "drafts" }
        ),
    }
}

impl Inbox {
    pub fn show_drafts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview || self.setup.is_some() {
            return;
        }
        self.close_theme_dialog(cx);
        self.settings_page = None;
        self.work_page = None;
        self.confirm_trash = None;
        self.drafts_page = true;
        self.drafts_state.confirm_discard = None;
        if self.composer.is_none() {
            self.focus.focus(window);
        }
        self.refresh_drafts_page(cx);
        cx.notify();
    }

    pub(crate) fn close_drafts_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drafts_page = false;
        self.drafts_state.confirm_discard = None;
        self.focus.focus(window);
        cx.notify();
    }

    pub fn drafts_visible(&self) -> bool {
        self.drafts_page
    }

    pub(crate) fn refresh_drafts_page(&mut self, cx: &mut Context<Self>) {
        if self.drafts_state.loading {
            return;
        }
        let accounts = self
            .snapshot
            .iter()
            .flat_map(|state| &state.accounts)
            .map(|account| account.id.clone())
            .collect::<Vec<_>>();
        if accounts.is_empty() {
            self.drafts_state.loaded = true;
            self.drafts_state.failed = false;
            self.drafts_state.drafts.clear();
            self.drafts_state.outbox.clear();
            cx.notify();
            return;
        }
        let api = self.api.clone();
        self.drafts_state.loading = true;
        let work = cx
            .background_executor()
            .spawn(async move { (api.drafts(&accounts), api.outbox()) });
        cx.spawn(async move |this, cx| {
            let (drafts, outbox) = work.await;
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.loading = false;
                inbox.drafts_state.loaded = true;
                let mut had_error = false;
                match drafts {
                    Ok(mut drafts) => {
                        drafts.sort_by(|a, b| {
                            b.updated_at.cmp(&a.updated_at).then_with(|| a.id.cmp(&b.id))
                        });
                        inbox.drafts_state.drafts = drafts;
                    }
                    Err(error) => {
                        had_error = true;
                        inbox.drafts_state.status =
                            Some((format!("Draft list unavailable: {error}"), true));
                    }
                }
                match outbox {
                    Ok(outbox) => {
                        let now = now_millis();
                        if let Some(remaining) = outbox
                            .iter()
                            .filter(|entry| entry.can_undo_send(now))
                            .map(|entry| entry.due_at.saturating_sub(now))
                            .min()
                        {
                            let executor = cx.background_executor().clone();
                            cx.spawn(async move |this, cx| {
                                executor.timer(Duration::from_millis(remaining)).await;
                                this.update(cx, |_, cx| cx.notify()).ok();
                            })
                            .detach();
                        }
                        inbox.drafts_state.outbox = outbox;
                    }
                    Err(error) => {
                        had_error = true;
                        inbox.drafts_state.status =
                            Some((format!("Outbox unavailable: {error}"), true));
                    }
                }
                inbox.drafts_state.failed = had_error
                    && inbox.drafts_state.drafts.is_empty()
                    && inbox.drafts_state.outbox.is_empty();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn open_draft_from_page(
        &mut self,
        account: String,
        id: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.drafts_state.busy {
            return;
        }
        if self.composer_has_unsaved_or_busy(cx) {
            self.drafts_state.status = Some((
                "Save or close your current message before opening another draft.".into(),
                true,
            ));
            cx.notify();
            return;
        }
        self.drafts_state.busy = true;
        self.drafts_state.status = None;
        self.drafts_state.confirm_discard = None;
        let api = self.api.clone();
        let handle = window.window_handle();
        let work = cx.background_executor().spawn(async move {
            let draft = api.open_draft(&account, &id)?;
            let outbox = api.outbox()?;
            let preferences = api.preferences().ok();
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((account, draft, outbox, preferences))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.busy = false;
                match result {
                    Ok((account, draft, outbox, preferences))
                        if draft.is_supported() && draft.account_id == account =>
                    {
                        if inbox.composer_has_unsaved_or_busy(cx) {
                            inbox.drafts_state.status = Some((
                                "Save or close your current message before opening another draft."
                                    .into(),
                                true,
                            ));
                        } else {
                            let undo_delay = preferences
                                .map(|value| value["undoSendSeconds"].as_u64().unwrap_or(10));
                            inbox.open_loaded_draft_in_composer(
                                account,
                                draft,
                                outbox,
                                undo_delay,
                                None,
                                handle,
                                cx,
                            );
                        }
                    }
                    Ok(_) => {
                        inbox.drafts_state.status = Some((
                            "This draft uses fields unsupported in the preview. It was not changed."
                                .into(),
                            true,
                        ));
                    }
                    Err(error) => {
                        inbox.drafts_state.status =
                            Some((format!("Could not open draft: {error}"), true));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn discard_draft_from_page(
        &mut self,
        account_id: String,
        draft_id: String,
        revision: u64,
        cx: &mut Context<Self>,
    ) {
        if self.drafts_state.busy {
            return;
        }
        if self.composer_has_unsaved_draft(&account_id, &draft_id, cx) {
            self.drafts_state.confirm_discard = None;
            self.drafts_state.status = Some((
                "Save or close your unsaved edits to this draft before discarding it.".into(),
                true,
            ));
            cx.notify();
            return;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        self.drafts_state.busy = true;
        self.drafts_state.status = None;
        let deleted_account = account_id.clone();
        let deleted_id = draft_id.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_draft_by_id(&csrf, &account_id, &draft_id, revision) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.busy = false;
                inbox.drafts_state.confirm_discard = None;
                match result {
                    Ok(_) => {
                        inbox.close_composer_if_showing_draft(&deleted_account, &deleted_id, cx);
                        inbox.drafts_state.status = Some(("Draft discarded.".into(), false));
                        inbox.refresh_drafts_page(cx);
                        inbox.refresh(cx);
                    }
                    Err(_) => {
                        inbox.drafts_state.status = Some((
                            "Draft discard not confirmed. Refresh before trying again.".into(),
                            true,
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn edit_outbox_from_page(
        &mut self,
        id: String,
        review: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.drafts_state.busy {
            return;
        }
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let Some(entry) = self.drafts_state.outbox.iter().find(|entry| {
            entry.id == id
                && if review {
                    entry.can_edit_or_discard()
                } else {
                    entry.can_undo_send(now_millis())
                }
        }) else {
            return;
        };
        let account_id = entry.account_id.clone();
        let draft_id = entry.source_draft_id.clone();
        let reopen = !self.composer_has_unsaved_or_busy(cx);
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        let handle = window.window_handle();
        self.drafts_state.busy = true;
        self.drafts_state.status = None;
        let work = cx.background_executor().spawn(async move {
            let draft = api.edit_outbox(&csrf, &id, &account_id, &draft_id)?;
            let outbox = api.outbox().unwrap_or_default();
            let preferences = api.preferences().ok();
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((draft, outbox, preferences))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.busy = false;
                let can_reopen = reopen && !inbox.composer_has_unsaved_or_busy(cx);
                match result {
                    Ok((Some(draft), outbox, preferences))
                        if can_reopen && draft.is_supported() =>
                    {
                        let undo_delay = preferences
                            .map(|value| value["undoSendSeconds"].as_u64().unwrap_or(10));
                        let msg = if draft.send_unknown {
                            "Delivery unknown — draft is read-only. Do not resend."
                        } else if review {
                            "Saved message opened for editing."
                        } else {
                            "Send cancelled before submission."
                        };
                        let account = draft.account_id.clone();
                        inbox.open_loaded_draft_in_composer(
                            account,
                            draft,
                            outbox,
                            undo_delay,
                            Some(msg),
                            handle,
                            cx,
                        );
                    }
                    Ok((Some(_), _, _)) => {
                        inbox.drafts_state.status = Some((
                            "Send cancelled. Open the saved draft below after finishing your current message."
                                .into(),
                            false,
                        ));
                    }
                    Ok((None, _, _)) => {
                        inbox.drafts_state.status = Some((
                            "This saved send uses fields unsupported in the preview. It was not changed."
                                .into(),
                            true,
                        ));
                    }
                    Err(_) => {
                        inbox.drafts_state.status = Some((
                            if review {
                                "Could not reopen this saved message. Refresh and review its status before trying again."
                            } else {
                                "Could not cancel send before submission. Check Outbox."
                            }
                            .into(),
                            true,
                        ));
                    }
                }
                inbox.refresh_drafts_page(cx);
                inbox.refresh(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn resolve_outbox_from_page(
        &mut self,
        id: String,
        send_now: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drafts_state.busy {
            return;
        }
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let valid = self.drafts_state.outbox.iter().any(|entry| {
            entry.id == id
                && if send_now {
                    entry.needs_review()
                } else {
                    entry.can_edit_or_discard()
                }
        });
        if !valid {
            return;
        }
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        self.drafts_state.busy = true;
        self.drafts_state.status = None;
        let confirmation = (!send_now).then(|| {
            window.prompt(
                gpui::PromptLevel::Warning,
                "Discard this unsent message from this device?",
                None,
                &[
                    gpui::PromptButton::cancel("Keep message"),
                    gpui::PromptButton::new("Discard"),
                ],
                cx,
            )
        });
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let confirmed = if let Some(answer) = confirmation {
                matches!(answer.await, Ok(1))
            } else {
                true
            };
            let result = if confirmed {
                Some(
                    executor
                        .spawn(async move {
                            if send_now {
                                api.send_outbox(&csrf, &id)
                            } else {
                                api.discard_outbox(&csrf, &id)
                            }
                        })
                        .await,
                )
            } else {
                None
            };
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.busy = false;
                if let Some(result) = result {
                    inbox.drafts_state.status = Some(match (send_now, result.is_ok()) {
                        (true, true) => {
                            ("Send processed. Check Outbox for delivery.".into(), false)
                        }
                        (false, true) => ("Saved message discarded.".into(), false),
                        (_, false) => (
                            "Outbox action not confirmed. Refresh and review its status before trying again."
                                .into(),
                            true,
                        ),
                    });
                    inbox.refresh_drafts_page(cx);
                    inbox.refresh(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn reschedule_outbox_from_page(&mut self, id: String, delay: u64, cx: &mut Context<Self>) {
        if self.drafts_state.busy {
            return;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        self.drafts_state.busy = true;
        self.drafts_state.status = None;
        let work = cx
            .background_executor()
            .spawn(async move { api.reschedule(&csrf, &id, now_millis() + delay) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.drafts_state.busy = false;
                inbox.drafts_state.status = Some(if result.is_ok() {
                    ("Send rescheduled.".into(), false)
                } else {
                    ("Reschedule not confirmed. Check Outbox.".into(), true)
                });
                inbox.refresh_drafts_page(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn in_drafts_scope(&self, account_id: &str) -> bool {
        self.account_filter
            .as_deref()
            .is_none_or(|filter| filter == account_id)
    }

    pub(crate) fn drafts_view(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let palette = theme::palette();
        let privacy = self.settings.privacy;
        let now = now_millis();
        let multiple_accounts = self
            .snapshot
            .as_ref()
            .is_some_and(|state| state.accounts.len() > 1);
        let has_accounts = self
            .snapshot
            .as_ref()
            .is_some_and(|state| !state.accounts.is_empty());

        let visible_drafts: Vec<&DraftSummary> = self
            .drafts_state
            .drafts
            .iter()
            .filter(|draft| self.in_drafts_scope(&draft.account_id))
            .collect();
        let visible_outbox: Vec<&Outbox> = self
            .drafts_state
            .outbox
            .iter()
            .rev()
            .filter(|entry| self.in_drafts_scope(&entry.account_id))
            .collect();

        let header = div()
            .flex_none()
            .px_6()
            .pt_5()
            .pb_4()
            .flex()
            .items_center()
            .gap_4()
            .border_b_1()
            .border_color(rgb(palette.rule))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child("Drafts"),
                    )
                    .child(text_line(
                        drafts_subtitle(visible_drafts.len(), visible_outbox.len()),
                        theme::LABEL_SIZE,
                        palette.muted,
                    )),
            )
            .child(
                compact_button(
                    "drafts-new-message",
                    "New message",
                    ActionKind::Primary,
                    has_accounts,
                )
                .when(has_accounts, |button| {
                    button.on_click(cx.listener(|inbox, _, window, cx| {
                        inbox.show_composer(window, cx);
                    }))
                }),
            )
            .child(
                icon_button(
                    "drafts-refresh",
                    "sync",
                    if self.drafts_state.loading {
                        "Refreshing…"
                    } else {
                        "Refresh"
                    },
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.refresh_drafts_page(cx);
                })),
            );

        let mut content = div()
            .max_w(px(theme::SETTINGS_MEASURE + 180.))
            .w_full()
            .flex()
            .flex_col()
            .gap_5();

        if let Some((message, is_error)) = &self.drafts_state.status {
            content = content.child(feedback_banner(message.clone(), *is_error));
        }

        if !visible_outbox.is_empty() {
            let outbox_rows: Vec<AnyElement> = visible_outbox
                .iter()
                .map(|entry| self.outbox_row(entry, privacy, now, cx))
                .collect();
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(section_heading("Outbox"))
                            .child(count_badge(visible_outbox.len())),
                    )
                    .child(card(outbox_rows)),
            );
        }

        let drafts_section = if !self.drafts_state.loaded && self.drafts_state.loading {
            div()
                .py_16()
                .flex()
                .justify_center()
                .text_size(px(theme::LABEL_SIZE))
                .text_color(rgb(palette.muted))
                .child("Loading…")
        } else if self.drafts_state.failed && visible_drafts.is_empty() {
            drafts_empty(
                "drafts",
                "Could not load drafts",
                "The mail service did not answer. Refresh to try again.",
            )
        } else if visible_drafts.is_empty() {
            drafts_empty(
                "drafts",
                "No saved drafts",
                "Start a new message or save a draft from the composer.",
            )
        } else {
            let rows: Vec<AnyElement> = visible_drafts
                .iter()
                .map(|draft| self.draft_row(draft, privacy, multiple_accounts, now, cx))
                .collect();
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(section_heading("Saved drafts"))
                        .child(count_badge(visible_drafts.len())),
                )
                .child(card(rows))
        };

        content = content.child(drafts_section);

        div()
            .id("drafts-page")
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("drafts-page-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_6()
                    .py_5()
                    .child(content),
            )
    }

    fn draft_row(
        &self,
        draft: &DraftSummary,
        privacy: bool,
        multiple_accounts: bool,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = theme::palette();
        let id = draft.id.clone();
        let account = draft.account_id.clone();
        let revision = draft.revision;
        let locked = summary_outbox_status(draft, &self.drafts_state.outbox);
        let confirming = self
            .drafts_state
            .confirm_discard
            .as_ref()
            .is_some_and(|(a, d, r)| a == &draft.account_id && d == &draft.id && *r == revision);
        let busy = self.drafts_state.busy;

        let subject = if privacy {
            "Private draft"
        } else if draft.subject.trim().is_empty() {
            "(No subject)"
        } else {
            draft.subject.as_str()
        };
        let recipients = draft.recipients_label(privacy);
        let preview = if privacy {
            ""
        } else {
            draft.preview.trim()
        };
        let timestamp = format_draft_time(draft.updated_at, now);
        let account_label = self.compose_account_label(&draft.account_id);

        let open_account = account.clone();
        let open_id = id.clone();
        let discard_account = account.clone();
        let discard_id = id.clone();

        let main_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .child(
                keep_pointer_focus(
                    div()
                        .id(SharedString::from(format!("saved-draft-{id}")))
                        .flex_1()
                        .min_w_0()
                        .py_3()
                        .px_4()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .cursor_pointer()
                        .hover(|row| row.bg(rgb(palette.control_hover)))
                        .tab_index(0)
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .focus(theme::focus_ring)
                        .on_click(cx.listener(move |inbox, _, window, cx| {
                            inbox.open_draft_from_page(
                                open_account.clone(),
                                open_id.clone(),
                                window,
                                cx,
                            );
                        })),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(1)
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(format!("To: {recipients}")),
                        )
                        .when(multiple_accounts, |row| {
                            row.child(status_pill(account_label, false))
                        })
                        .when(draft.attachment_count > 0, |row| {
                            row.child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .font_family(theme::META_FONT)
                                    .text_size(px(theme::META_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(theme::icon("paperclip").size(px(12.)))
                                    .child(draft.attachment_count.to_string()),
                            )
                        })
                        .when(locked.is_some(), |row| {
                            row.child(status_pill("Read-only", true))
                        })
                        .when(!timestamp.is_empty(), |row| {
                            row.child(
                                div()
                                    .flex_none()
                                    .font_family(theme::META_FONT)
                                    .text_size(px(theme::META_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(timestamp),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_baseline()
                        .gap_2()
                        .child(
                            div()
                                .flex_none()
                                .max_w(px(360.))
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(1)
                                .text_size(px(theme::LABEL_SIZE))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(palette.ink))
                                .child(subject.to_owned()),
                        )
                        .when(!preview.is_empty(), |row| {
                            row.child(text_line(
                                preview.to_owned(),
                                theme::PREVIEW_SIZE,
                                palette.muted,
                            ))
                        }),
                )
                .when_some(locked, |row, note| {
                    row.child(text_line(note, theme::META_SIZE, palette.warning))
                }),
            )
            .when(locked.is_none(), |row| {
                row.child(
                    div()
                        .pr_3()
                        .flex_none()
                        .child(
                            keep_pointer_focus(
                                div()
                                    .id(SharedString::from(format!("discard-draft-{id}")))
                                    .size(px(theme::CONTROL_HEIGHT))
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgb(palette.muted))
                                    .cursor_pointer()
                                    .hover(|btn| {
                                        btn.bg(rgb(palette.control_hover))
                                            .text_color(rgb(palette.danger))
                                    })
                                    .tab_index(0)
                                    .border_1()
                                    .border_color(gpui::transparent_black())
                                    .focus(theme::focus_ring)
                                    .child(theme::icon("trash"))
                                    .on_click(cx.listener(move |inbox, _, _, cx| {
                                        if !inbox.drafts_state.busy {
                                            inbox.drafts_state.confirm_discard = Some((
                                                discard_account.clone(),
                                                discard_id.clone(),
                                                revision,
                                            ));
                                            cx.notify();
                                        }
                                    })),
                            ),
                        ),
                )
            });

        if !confirming {
            return main_row.into_any_element();
        }

        let confirm_account = account;
        let confirm_id = id.clone();
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(main_row)
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .bg(rgb(palette.soft))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.ink))
                            .child("Discard this draft?"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                compact_button(
                                    SharedString::from(format!("cancel-discard-{id}")),
                                    "Cancel",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.drafts_state.confirm_discard = None;
                                    cx.notify();
                                })),
                            )
                            .child(
                                compact_button(
                                    SharedString::from(format!("confirm-discard-{id}")),
                                    "Discard draft",
                                    ActionKind::Primary,
                                    !busy,
                                )
                                .on_click(cx.listener(
                                    move |inbox, event: &ClickEvent, _, cx| {
                                        if event.click_count() == 1 {
                                            inbox.discard_draft_from_page(
                                                confirm_account.clone(),
                                                confirm_id.clone(),
                                                revision,
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn outbox_row(
        &self,
        entry: &Outbox,
        privacy: bool,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = theme::palette();
        let id = entry.id.clone();
        let busy = self.drafts_state.busy;
        let account_label = self.compose_account_label(&entry.account_id);
        let identity = entry.draft_identity(&self.drafts_state.drafts, privacy);
        let scheduled_label = entry
            .scheduled_for
            .map(|at| format!("Scheduled for {}", mail_date::full_date(at)));
        let short_id: String = entry.id.chars().take(8).collect();

        let undo_id = id.clone();
        let send_id = id.clone();
        let edit_id = id.clone();
        let discard_id = id.clone();
        let reschedule_id = id.clone();

        let mut actions = div().flex().flex_wrap().items_center().gap_2();
        let mut has_actions = false;

        if entry.can_undo_send(now) {
            has_actions = true;
            actions = actions.child(
                compact_button(
                    SharedString::from(format!("undo-outbox-{id}")),
                    "Undo send",
                    ActionKind::Secondary,
                    !busy,
                )
                .when(!busy, |btn| {
                    btn.on_click(cx.listener(move |inbox, _, window, cx| {
                        inbox.edit_outbox_from_page(undo_id.clone(), false, window, cx);
                    }))
                }),
            );
        }

        if entry.can_edit_or_discard() {
            has_actions = true;
            if entry.needs_review() {
                actions = actions.child(
                    compact_button(
                        SharedString::from(format!("send-outbox-{id}")),
                        "Send now",
                        ActionKind::Primary,
                        !busy,
                    )
                    .when(!busy, |btn| {
                        btn.on_click(cx.listener(move |inbox, _, window, cx| {
                            inbox.resolve_outbox_from_page(send_id.clone(), true, window, cx);
                        }))
                    }),
                );
            }
            actions = actions
                .child(
                    compact_button(
                        SharedString::from(format!("edit-outbox-{id}")),
                        "Edit",
                        ActionKind::Secondary,
                        !busy,
                    )
                    .when(!busy, |btn| {
                        btn.on_click(cx.listener(move |inbox, _, window, cx| {
                            inbox.edit_outbox_from_page(edit_id.clone(), true, window, cx);
                        }))
                    }),
                )
                .child(
                    compact_button(
                        SharedString::from(format!("discard-outbox-{id}")),
                        "Discard",
                        ActionKind::Ghost,
                        !busy,
                    )
                    .when(!busy, |btn| {
                        btn.on_click(cx.listener(move |inbox, _, window, cx| {
                            inbox.resolve_outbox_from_page(discard_id.clone(), false, window, cx);
                        }))
                    }),
                );
        }

        if entry.state == Delivery::Pending && entry.scheduled_for.is_some() {
            has_actions = true;
            actions = actions.child(
                compact_button(
                    SharedString::from(format!("reschedule-outbox-{id}")),
                    "Reschedule in 1 hour",
                    ActionKind::Secondary,
                    !busy,
                )
                .when(!busy, |btn| {
                    btn.on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.reschedule_outbox_from_page(reschedule_id.clone(), 3_600_000, cx);
                    }))
                }),
            );
        }

        div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(status_pill(entry.label(), entry.needs_review()))
                    .child(
                        div()
                            .font_family(theme::META_FONT)
                            .text_size(px(theme::META_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(format!("{short_id} · {account_label}")),
                    )
                    .when_some(scheduled_label, |row, label| {
                        row.child(div().flex_1()).child(
                            div()
                                .font_family(theme::META_FONT)
                                .text_size(px(theme::META_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(label),
                        )
                    }),
            )
            .when_some(identity, |row, identity| {
                row.child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(identity),
                )
            })
            .when_some(entry.warning.as_ref(), |row, warning| {
                row.child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.warning))
                        .child(warning.clone()),
                )
            })
            .when(has_actions, |row| row.child(actions.pt_1()))
            .into_any_element()
    }
}

fn drafts_empty(icon: &'static str, title: &'static str, body: &'static str) -> Div {
    let palette = theme::palette();
    div()
        .py_16()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .child(theme::icon(icon).size(px(28.)).text_color(rgb(palette.muted)))
        .child(
            div()
                .text_size(px(theme::LABEL_SIZE + 1.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette.ink))
                .child(title),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_align(gpui::TextAlign::Center)
                .text_size(px(theme::PREVIEW_SIZE))
                .text_color(rgb(palette.muted))
                .child(body),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_subtitle_formats_counts_clearly() {
        assert_eq!(
            drafts_subtitle(0, 0),
            "Saved drafts and queued messages on this device."
        );
        assert_eq!(drafts_subtitle(1, 0), "1 saved draft");
        assert_eq!(drafts_subtitle(3, 0), "3 saved drafts");
        assert_eq!(drafts_subtitle(0, 2), "2 in outbox");
        assert_eq!(drafts_subtitle(2, 1), "2 saved drafts · 1 in outbox");
    }
}
