use super::*;
use emc2_gpui_prototype::compose::{
    Attachment, Content, Delivery, Draft, DraftSummary, Outbox, draft_outbox_status,
};
use emc2_gpui_prototype::compose_format::{Format, Styles};

#[derive(Default)]
pub struct Composer {
    account: String,
    draft: Option<Draft>,
    drafts: Vec<DraftSummary>,
    outbox: Vec<Outbox>,
    busy: bool,
    blocked: bool,
    status: String,
    validation_failed: bool,
    last_field: usize,
    from_open: bool,
    drafts_open: bool,
    minimized: bool,
    show_cc: bool,
    show_bcc: bool,
    attachments: Vec<Attachment>,
    metadata: Content,
    saved_body: (String, Styles),
    undo_delay: Option<u64>,
    undo_menu: bool,
    about_undo: bool,
    file_limits: bool,
    schedule: bool,
    discard: bool,
    reply_to: Option<(String, String)>,
    expanded: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutboxResolution {
    Send,
    Discard,
}

pub(super) fn compose_button(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    compose_button_base(id, label).hover(|button| button.bg(rgb(theme::palette().control_hover)))
}

fn compose_button_base(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    control_base(id, label)
        .text_color(rgb(theme::palette().nav_ink))
        .tab_index(0)
        .border_1()
        .focus(theme::focus_ring)
}

impl Composer {
    fn set_draft(&mut self, draft: Option<Draft>) {
        if self.draft.as_ref().map(|draft| &draft.id) != draft.as_ref().map(|draft| &draft.id) {
            self.discard = false;
        }
        self.draft = draft;
    }

    fn load_extras(&mut self, content: &Content) {
        self.attachments = content.attachments.clone();
        self.saved_body = content
            .html
            .as_ref()
            .and_then(|html| Styles::reopen(html))
            .unwrap_or_else(|| (content.body.clone(), Styles::default()));
        self.metadata = Content {
            in_reply_to: content.in_reply_to.clone(),
            thread_id: content.thread_id.clone(),
            references: content.references.clone(),
            ..Default::default()
        };
        self.show_cc = !content.cc.is_empty();
        self.show_bcc = !content.bcc.is_empty();
    }

    fn content(
        &self,
        fields: &[gpui::Entity<compose_input::ComposeInput>; 5],
        cx: &App,
    ) -> Content {
        let recipients = |index: usize| {
            fields[index]
                .read(cx)
                .field
                .committed()
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect()
        };
        Content {
            to: recipients(0),
            cc: recipients(3),
            bcc: recipients(4),
            subject: fields[1].read(cx).field.committed().to_owned(),
            attachments: self.attachments.clone(),
            in_reply_to: self.metadata.in_reply_to.clone(),
            thread_id: self.metadata.thread_id.clone(),
            references: self.metadata.references.clone(),
            ..Default::default()
        }
    }

    fn body_matches(&self, body: &emc2_gpui_prototype::compose_text::ComposeText) -> bool {
        self.saved_body.0 == body.committed() && &self.saved_body.1 == body.committed_styles()
    }

    fn dirty(&self, fields: &[gpui::Entity<compose_input::ComposeInput>; 5], cx: &App) -> bool {
        if !self.body_matches(&fields[2].read(cx).field) {
            return true;
        }
        let content = self.content(fields, cx);
        self.draft.as_ref().map_or_else(
            || content != Content::default(),
            |draft| {
                let mut saved = draft.content.clone();
                saved.body.clear();
                saved.html = None;
                saved != content
            },
        )
    }
}

impl Inbox {
    pub(super) fn compose_validation_failed(&self) -> bool {
        self.composer
            .as_ref()
            .is_some_and(|form| form.validation_failed)
    }

    fn format_body(&mut self, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        if !self.compose_editable() || self.compose_is_composing(window, cx) {
            return;
        }
        let applied = self.compose_inputs[2].update(cx, |input, cx| {
            let selection = input.field.selection();
            let applied = input
                .field
                .styles
                .apply(&input.field.text, selection, format);
            if applied {
                input.focus.focus(window);
                cx.notify();
            }
            applied
        });
        let form = self.composer.as_mut().unwrap();
        form.status = if applied {
            "Formatting applied to the selected text."
        } else if matches!(format, Format::Link) {
            "Select an HTTP, HTTPS or mailto URL in the message."
        } else {
            "Select some message text to format."
        }
        .into();
        cx.notify();
    }

    fn attach_files(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.compose_editable() || self.compose_is_composing(window, cx) {
            return;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        if snapshot.syncing || self.sync_pending {
            self.composer.as_mut().unwrap().status = "Wait for sync before attaching files.".into();
            cx.notify();
            return;
        }
        let csrf = snapshot.csrf.clone();
        let form = self.composer.as_mut().unwrap();
        let account = form.account.clone();
        let count = form.attachments.len();
        let used: u64 = form
            .attachments
            .iter()
            .map(|item| {
                item.size.unwrap_or_else(|| {
                    item.content.as_ref().map_or(0, |content| {
                        (content.len() / 4 * 3
                            - content.bytes().rev().take_while(|&ch| ch == b'=').count())
                            as u64
                    })
                })
            })
            .sum();
        form.busy = true;
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach files".into()),
        });
        let api = self.api.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => executor.spawn(async move {
                    if count + paths.len() > 20 { return Err("Choose at most 20 attachments.".to_owned()); }
                    let mut remaining = (25_u64 * 1024 * 1024).saturating_sub(used);
                    let mut uploads = Vec::new();
                    for path in paths {
                        let file = api.upload(&csrf, &account, &path, remaining).map_err(|_| "Attachment upload failed. Check the file and the 25 MiB total limit.".to_owned())?;
                        remaining = remaining.saturating_sub(file.size.ok_or("Attachment size was missing.")?);
                        uploads.push(file);
                    }
                    Ok(uploads)
                }).await,
                Ok(Ok(None)) => Ok(Vec::new()),
                _ => Err("The file picker could not open.".into()),
            };
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                match result {
                    Ok(files) => form.attachments.extend(files),
                    Err(error) => form.status = error,
                }
                cx.notify();
            }).ok();
        }).detach();
        cx.notify();
    }

    fn change_undo_delay(&mut self, seconds: u64, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let form = self.composer.as_mut().unwrap();
        if form.busy {
            return;
        }
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        form.undo_menu = false;
        form.busy = true;
        let work = cx.background_executor().spawn(async move {
            let mut preferences = api.preferences()?;
            preferences["undoSendSeconds"] = seconds.into();
            api.write::<serde_json::Value>("PUT", "compose-preferences", &csrf, &preferences)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                if result.is_ok() {
                    form.undo_delay = Some(seconds);
                } else {
                    form.status = "Undo delay could not be saved.".into();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn discard_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.composer.as_mut().unwrap();
        if form.busy || form.blocked {
            return;
        }
        if !form.discard {
            form.discard = true;
            cx.notify();
            return;
        }
        let Some(draft) = form.draft.clone() else {
            self.composer = None;
            self.focus.focus(window);
            cx.notify();
            return;
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let handle = window.window_handle();
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        form.busy = true;
        let work = cx
            .background_executor()
            .spawn(async move { api.delete_draft(&csrf, &draft) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                if result.is_ok() {
                    inbox.composer = None;
                    let focus = inbox.focus.clone();
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, _| focus.focus(window));
                    });
                    inbox.refresh(cx);
                } else {
                    let form = inbox.composer.as_mut().unwrap();
                    form.busy = false;
                    form.discard = false;
                    form.status =
                        "Draft discard not confirmed. Refresh before trying again.".into();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn reschedule_outbox(&mut self, id: String, delay: u64, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let form = self.composer.as_mut().unwrap();
        if form.busy {
            return;
        }
        let api = self.api.clone();
        let csrf = snapshot.csrf.clone();
        form.busy = true;
        let work = cx
            .background_executor()
            .spawn(async move { api.reschedule(&csrf, &id, now_millis() + delay) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                form.status = if result.is_ok() {
                    "Send rescheduled."
                } else {
                    "Reschedule not confirmed. Check Outbox."
                }
                .into();
                inbox.refresh_composer(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn edit_outbox(&mut self, id: String, review: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let form = self.composer.as_mut().unwrap();
        if form.busy {
            return;
        }
        let Some(entry) = form.outbox.iter().find(|entry| {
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
        let reopen = !form.dirty(&self.compose_inputs, cx);
        form.busy = true;
        let api = self.api.clone();
        let csrf = snapshot.csrf.clone();
        let window = window.window_handle();
        let work = cx
            .background_executor()
            .spawn(async move { api.edit_outbox(&csrf, &id, &account_id, &draft_id) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                match result {
                    Ok(Some(draft)) if reopen && draft.is_supported() => {
                        form.account = draft.account_id.clone();
                        form.blocked = draft.send_unknown;
                        form.status = if form.blocked {
                            "Delivery unknown — draft is read-only. Do not resend."
                        } else if review {
                            "Saved message opened for editing."
                        } else {
                            "Send cancelled before submission."
                        }
                        .into();
                        form.load_extras(&draft.content);
                        let body = form.saved_body.clone();
                        let content = draft.content.clone();
                        form.set_draft(Some(draft));
                        form.drafts_open = false;
                        form.reply_to = None;
                        form.schedule = false;
                        inbox.load_compose_text(&content, body, cx);
                        let focus = inbox.compose_inputs[0].read(cx).focus.clone();
                        cx.defer(move |cx| {
                            let _ = window.update(cx, |_, window, _| focus.focus(window));
                        });
                    }
                    Ok(Some(draft)) => {
                        form.status = if draft.send_unknown {
                            "Delivery unknown. Review the restored draft in Drafts."
                        } else if review {
                            "The saved message is now in Drafts."
                        } else {
                            "Send cancelled before submission. The draft is in Drafts."
                        }
                        .into();
                    }
                    Ok(None) => {
                        form.status =
                            "This draft uses fields unsupported in the preview. It was not changed."
                                .into();
                    }
                    Err(_) => {
                        form.status = if review {
                            "Edit not confirmed. Check Outbox and Drafts before trying again."
                        } else {
                            "Undo not confirmed. Check Outbox before trying again."
                        }
                        .into();
                    }
                }
                inbox.refresh_composer(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn resolve_outbox(
        &mut self,
        id: String,
        action: OutboxResolution,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(snapshot), Some(form)) = (&self.snapshot, &mut self.composer) else {
            return;
        };
        if form.busy
            || !form.outbox.iter().any(|entry| {
                entry.id == id
                    && match action {
                        OutboxResolution::Send => entry.needs_review(),
                        OutboxResolution::Discard => entry.can_edit_or_discard(),
                    }
            })
        {
            return;
        }
        let csrf = snapshot.csrf.clone();
        let api = self.api.clone();
        form.busy = true;
        let confirmation = (action == OutboxResolution::Discard).then(|| {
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
                            match action {
                                OutboxResolution::Send => api.send_outbox(&csrf, &id),
                                OutboxResolution::Discard => api.discard_outbox(&csrf, &id),
                            }
                        })
                        .await,
                )
            } else {
                None
            };
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                if let Some(result) = result {
                    form.status = match (action, result.is_ok()) {
                        (OutboxResolution::Send, true) => "Send processed. Check Outbox for delivery.",
                        (OutboxResolution::Discard, true) => "Saved message discarded.",
                        (_, false) => "Outbox action not confirmed. Refresh and review its status before trying again.",
                    }
                    .into();
                    inbox.refresh_composer(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn undo_send_control(
        &self,
        form: &Composer,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<Div>> {
        if form.busy {
            return None;
        }
        let entry = form
            .outbox
            .iter()
            .rev()
            .find(|entry| entry.can_undo_send(now_millis()))?;
        let id = entry.id.clone();
        Some(
            compose_button("undo-send", "Undo send").on_click(cx.listener(
                move |inbox, _, window, cx| inbox.edit_outbox(id.clone(), false, window, cx),
            )),
        )
    }

    pub fn compose_minimized(&self) -> bool {
        self.composer.as_ref().is_some_and(|form| form.minimized)
    }

    pub fn compose_expanded(&self) -> bool {
        self.composer.as_ref().is_some_and(|form| form.expanded)
    }

    pub fn reply_available(&self, forward: bool) -> bool {
        self.composer.is_none()
            && self.body.is_some()
            && self
                .open
                .and_then(|row| self.snapshot.as_ref()?.messages.get(*self.rows.get(row)?))
                .is_some_and(|mail| {
                    forward
                        || mail
                            .reply_to
                            .as_ref()
                            .or(mail.address.as_ref())
                            .is_some_and(|addr| addr.contains('@'))
                })
    }

    pub fn compose_from_reader(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.reply_available(forward) {
            return;
        }
        let snapshot = self.snapshot.as_ref().unwrap();
        let mail = &snapshot.messages[self.rows[self.open.unwrap()]];
        let account = mail.account_id.clone();
        if forward {
            let id = mail.id.clone();
            let csrf = snapshot.csrf.clone();
            let api = self.api.clone();
            let handle = window.window_handle();
            self.composer = Some(Composer {
                account,
                busy: true,
                ..Default::default()
            });
            self.set_compose_text(Default::default(), cx);
            let work = cx
                .background_executor()
                .spawn(async move { api.forward(&csrf, &id) });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                this.update(cx, |inbox, cx| {
                    let form = inbox.composer.as_mut().unwrap();
                    form.busy = false;
                    match result {
                        Ok(draft) if draft.account_id == form.account && draft.is_supported() => {
                            form.load_extras(&draft.content);
                            let body = form.saved_body.clone();
                            let content = draft.content.clone();
                            form.set_draft(Some(draft));
                            inbox.load_compose_text(&content, body, cx);
                            let focus = inbox.compose_inputs[0].read(cx).focus.clone();
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, _| focus.focus(window));
                            });
                        }
                        _ => {
                            form.status = "Forward could not be prepared. No mail was sent.".into()
                        }
                    }
                    inbox.refresh_composer(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        } else {
            let body = self.body.as_ref().unwrap();
            let subject = if mail.subject.to_lowercase().starts_with("re:") {
                mail.subject.clone()
            } else {
                format!("Re: {}", mail.subject)
            };
            let quoted = body
                .quote_text()
                .lines()
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            let mut references = mail.references.clone().unwrap_or_default();
            if let Some(id) = &mail.message_id {
                references.retain(|entry| entry != id);
                references.drain(..references.len().saturating_sub(99));
                references.push(id.clone());
            }
            let address = mail
                .reply_to
                .clone()
                .or_else(|| mail.address.clone())
                .unwrap();
            self.composer = Some(Composer {
                account,
                last_field: 2,
                reply_to: Some((mail.account_id.clone(), mail.id.clone())),
                metadata: Content {
                    in_reply_to: mail.message_id.clone(),
                    thread_id: mail.thread_id.clone(),
                    references: (!references.is_empty()).then_some(references),
                    ..Default::default()
                },
                ..Default::default()
            });
            self.set_compose_text(
                [
                    address,
                    subject,
                    format!("\n\n{quoted}"),
                    String::new(),
                    String::new(),
                ],
                cx,
            );
            self.compose_inputs[2].update(cx, |input, cx| {
                input.field.place(0, false);
                cx.notify();
            });
            self.compose_inputs[2].read(cx).focus.focus(window);
            self.refresh_composer(cx);
        }
        cx.notify();
    }

    fn compose_is_composing(&self, window: &Window, cx: &App) -> bool {
        self.compose_inputs
            .iter()
            .chain(
                self.composer
                    .as_ref()
                    .filter(|form| form.schedule)
                    .map(|_| &self.schedule_input),
            )
            .map(|input| input.read(cx))
            .find(|input| input.focus.is_focused(window))
            .is_some_and(|input| input.field.is_composing())
    }

    fn set_compose_text(&self, values: [String; 5], cx: &mut Context<Self>) {
        for (field, value) in self.compose_inputs.iter().zip(values) {
            field.update(cx, |field, cx| field.set_text(value, cx));
        }
    }

    fn load_compose_text(
        &self,
        content: &Content,
        (body, styles): (String, Styles),
        cx: &mut Context<Self>,
    ) {
        self.set_compose_text(
            [
                content.to.join(", "),
                content.subject.clone(),
                body,
                content.cc.join(", "),
                content.bcc.join(", "),
            ],
            cx,
        );
        self.compose_inputs[2].update(cx, |input, cx| {
            input.field.styles = styles;
            cx.notify();
        });
    }

    pub(super) fn compose_editable(&self) -> bool {
        self.composer
            .as_ref()
            .is_some_and(|form| !form.busy && !form.blocked)
    }

    pub fn show_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preview || self.setup.is_some() {
            return;
        }
        if let Some(form) = &mut self.composer {
            form.drafts_open = false;
            form.minimized = false;
            form.reply_to = None;
            self.compose_inputs[form.last_field]
                .read(cx)
                .focus
                .focus(window);
            cx.notify();
            return;
        }
        let Some(account) = self
            .snapshot
            .as_ref()
            .and_then(|state| state.accounts.first())
        else {
            self.status = Some("Connect an account first.".into());
            cx.notify();
            return;
        };
        self.composer = Some(Composer {
            account: account.id.clone(),
            ..Default::default()
        });
        self.set_compose_text(Default::default(), cx);
        self.compose_inputs[0].read(cx).focus.focus(window);
        self.refresh_composer(cx);
    }

    pub fn show_drafts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.composer.is_none() {
            self.show_composer(window, cx);
        }
        if let Some(form) = &mut self.composer {
            form.drafts_open = true;
            form.minimized = false;
            form.from_open = false;
            self.compose_close_focus.focus(window);
            self.refresh_composer(cx);
            cx.notify();
        }
    }

    pub fn drafts_visible(&self) -> bool {
        self.composer.as_ref().is_some_and(|form| form.drafts_open)
    }

    fn refresh_composer(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.composer else {
            return;
        };
        if form.busy {
            return;
        }
        let accounts = self
            .snapshot
            .iter()
            .flat_map(|state| &state.accounts)
            .map(|account| account.id.clone())
            .collect::<Vec<_>>();
        let api = self.api.clone();
        form.busy = true;
        let work = cx
            .background_executor()
            .spawn(async move { (api.drafts(&accounts), api.outbox(), api.preferences()) });
        cx.spawn(async move |this, cx| {
            let (drafts, outbox, preferences) = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                form.undo_delay = preferences
                    .ok()
                    .map(|value| value["undoSendSeconds"].as_u64().unwrap_or(10));
                match drafts {
                    Ok(drafts) => form.drafts = drafts,
                    Err(error) => form.status = format!("Draft list unavailable: {error}"),
                }
                match outbox {
                    Ok(outbox) => form.outbox = outbox,
                    Err(error) => form.status = format!("Outbox unavailable: {error}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn recover_draft(
        &mut self,
        account: String,
        id: String,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let form = self.composer.as_mut().unwrap();
        if form.busy || form.dirty(&self.compose_inputs, cx) {
            return;
        }
        let api = self.api.clone();
        let window = window.window_handle();
        form.busy = true;
        let work = cx.background_executor().spawn(async move {
            let draft = api.open_draft(&account, &id)?;
            let outbox = api.outbox()?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((account, draft, outbox))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                match result {
                    Ok((account, draft, outbox))
                        if draft.is_supported() && draft.account_id == account =>
                    {
                        let status = draft_outbox_status(&draft, &outbox);
                        form.blocked = status.is_some();
                        form.status = status.unwrap_or("Saved draft opened").into();
                        form.account = account;
                        form.outbox = outbox;
                        form.load_extras(&draft.content);
                        let body = form.saved_body.clone();
                        let content = draft.content.clone();
                        form.set_draft(Some(draft));
                        form.drafts_open = false;
                        form.reply_to = None;
                        form.schedule = false;
                        inbox.load_compose_text(&content, body, cx);
                        let focus = inbox.compose_inputs[0].read(cx).focus.clone();
                        cx.defer(move |cx| {
                            let _ = window.update(cx, |_, window, _| focus.focus(window));
                        });
                    }
                    Ok(_) => {
                        form.status =
                            "This draft uses fields unsupported in the preview. It was not changed."
                                .into()
                    }
                    Err(error) => form.status = format!("Could not open draft: {error}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn save_composer(
        &mut self,
        queue: bool,
        schedule_at: Option<u64>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.compose_is_composing(window, cx) {
            cx.notify();
            return;
        }
        let form = self.composer.as_mut().unwrap();
        if form.busy || form.blocked {
            return;
        }
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let csrf = snapshot.csrf.clone();
        let mut content = form.content(&self.compose_inputs, cx);
        let body = &self.compose_inputs[2].read(cx).field;
        if form.body_matches(body)
            && let Some(draft) = &form.draft
        {
            content.body = draft.content.body.clone();
            content.html = draft.content.html.clone();
        } else if let Some((plain, html)) = body.committed_styles().serialize(body.committed()) {
            content.body = plain;
            content.html = Some(html);
        } else {
            content.body = body.committed().to_owned();
        }
        if content
            .html
            .as_ref()
            .is_some_and(|html| html.encode_utf16().count() > 256_000)
        {
            form.status = "Formatted message is too large.".into();
            cx.notify();
            return;
        }
        let saved_body = (body.committed().to_owned(), body.committed_styles().clone());
        if queue && (content.to.is_empty() || content.body.is_empty()) {
            form.validation_failed = true;
            form.status = "Add a recipient and message before sending.".into();
            cx.notify();
            return;
        }
        form.validation_failed = false;
        let account = form.account.clone();
        let draft = form.draft.clone();
        let api = self.api.clone();
        form.busy = true;
        let work = cx.background_executor().spawn(async move {
            let draft = match draft {
                Some(draft) if draft.content == content => Ok(draft),
                prior => api.save_draft(&csrf, &account, prior.as_ref(), &content),
            }?;
            if draft.account_id != account
                || draft.send_unknown
                || !draft.is_supported()
                || draft.content != content
            {
                return Err(
                    "The saved draft does not match this editor. Review Drafts and Outbox.".into(),
                );
            }
            let delivery = queue.then(|| api.queue_draft(&csrf, &draft, schedule_at));
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>((draft, delivery))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                let form = inbox.composer.as_mut().unwrap();
                form.busy = false;
                match result {
                    Ok((draft, delivery)) => {
                        form.saved_body = saved_body;
                        form.set_draft(Some(draft));
                        form.status = match delivery {
                            None => "Draft saved".into(),
                            Some(Ok(entry)) => {
                                let remaining = entry.due_at.saturating_sub(now_millis());
                                if entry.can_undo_send(now_millis()) {
                                    let executor = cx.background_executor().clone();
                                    cx.spawn(async move |this, cx| {
                                        executor.timer(Duration::from_millis(remaining)).await;
                                        this.update(cx, |_, cx| cx.notify()).ok();
                                    }).detach();
                                }
                                form.outbox.retain(|item| item.id != entry.id);
                                form.outbox.push(entry);
                                form.set_draft(None);
                                "Queued. Check Outbox for delivery.".into()
                            }
                            Some(Err(error)) => {
                                form.blocked = true;
                                format!("Queue not confirmed: {error}. Review Outbox before another send.")
                            }
                        };
                        if form.draft.is_none() {
                            form.schedule = false;
                            form.load_extras(&Content::default());
                            inbox.set_compose_text(Default::default(), cx);
                        }
                    }
                    Err(error) => {
                        form.blocked = true;
                        form.status = format!("Save not confirmed: {error}. Copy your text before closing and review Drafts.");
                    }
                }
                inbox.refresh_composer(cx);
            }).ok();
        }).detach();
        cx.notify();
    }

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    pub fn needs_window_close_confirmation(&self, window: &Window, cx: &App) -> bool {
        self.composer.as_ref().is_some_and(|form| {
            form.busy
                || form.blocked
                || form.dirty(&self.compose_inputs, cx)
                || self.compose_is_composing(window, cx)
        })
    }

    fn close_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.composer.as_mut().unwrap();
        if form.busy {
            return;
        }
        if form.dirty(&self.compose_inputs, cx) && !form.blocked {
            form.status = "Save your draft before closing.".into();
        } else {
            self.composer = None;
            self.focus.focus(window);
        }
        cx.notify();
    }

    pub fn compose_shortcut(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.compose_inputs[2].read(cx).focus.is_focused(window)
            && event.keystroke.modifiers.secondary()
            && !event.keystroke.modifiers.alt
            && let Some(format) = match event.keystroke.key.as_str() {
                "b" => Some(Format::Bold),
                "i" => Some(Format::Italic),
                "u" => Some(Format::Underline),
                _ => None,
            }
        {
            self.format_body(format, window, cx);
            cx.stop_propagation();
        } else if event.keystroke.key == "escape" {
            let form = self.composer.as_mut().unwrap();
            if form.from_open {
                form.from_open = false;
                self.compose_from_focus.focus(window);
                cx.notify();
            } else {
                self.close_composer(window, cx);
            }
            cx.stop_propagation();
        } else if !self.drafts_visible()
            && event.keystroke.modifiers.secondary()
            && event.keystroke.key == "s"
        {
            self.save_composer(false, None, window, cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn compose_field_focused(&mut self, index: usize) {
        if let Some(form) = &mut self.composer {
            form.last_field = index;
        }
    }

    fn compose_tools(&self, form: &Composer, composing: bool, cx: &mut Context<Self>) -> Div {
        let mut formatting = div().flex().items_center().gap_1().flex_wrap();
        for (index, (id, icon, label, format)) in [
            ("format-bold", "bold", "Bold", Format::Bold),
            ("format-italic", "italic", "Italic", Format::Italic),
            (
                "format-underline",
                "underline",
                "Underline",
                Format::Underline,
            ),
            ("format-link", "link", "Link", Format::Link),
            (
                "format-bullets",
                "bullets",
                "Bulleted list",
                Format::Bullets,
            ),
            (
                "format-numbers",
                "numbers",
                "Numbered list",
                Format::Numbers,
            ),
            ("format-quote", "quote", "Quote", Format::Quote),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 3 || index == 4 {
                formatting =
                    formatting.child(div().w(px(1.)).h(px(16.)).bg(rgb(theme::palette().rule)));
            }
            formatting = formatting.child(compose_icon(id, icon, label).on_click(
                cx.listener(move |inbox, _, window, cx| inbox.format_body(format, window, cx)),
            ));
        }
        if !self.compose_inputs[2].read(cx).field.styles.is_empty()
            && !form.busy
            && !form.blocked
            && !composing
        {
            formatting = formatting.child(
                compose_button("clear-compose-format", "Clear formatting").on_click(cx.listener(
                    |inbox, _, _, cx| {
                        inbox.compose_inputs[2].update(cx, |input, cx| {
                            input.field.styles = Styles::default();
                            cx.notify();
                        })
                    },
                )),
            );
        }
        let bytes: u64 = form.attachments.iter().filter_map(|file| file.size).sum();
        let delay = match form.undo_delay.unwrap_or(10) {
            0 => "Off",
            5 => "5 seconds",
            30 => "30 seconds",
            _ => "10 seconds",
        };
        div().flex().flex_col().gap_2()
            .child(div().flex().flex_wrap().items_center().gap_2()
                .child(compose_button("attach-files", "").gap_2().child(theme::icon("paperclip")).child("Attach files")
                    .on_click(cx.listener(|inbox, _, window, cx| inbox.attach_files(window, cx))))
                .child(compose_button("file-limits", "File limits").on_click(cx.listener(|inbox, _, _, cx| {
                    let form = inbox.composer.as_mut().unwrap();
                    form.file_limits = !form.file_limits;
                    cx.notify();
                })))
                .when(!form.attachments.is_empty(), |row| row.child(format!("{} {} · {bytes} bytes selected", form.attachments.len(), if form.attachments.len() == 1 {"file"} else {"files"}))))
            .when(form.file_limits, |column| column.child("Up to 20 files · 25 MiB each · 25 MiB total; provider message limits include encoding"))
            .child(formatting)
            .child(div().flex().flex_wrap().items_center().gap_2()
                .child("Undo delay")
                .child(crate::ui::dropdown_trigger("undo-delay", "undo-delay-chevron", delay, form.undo_menu, !form.busy).on_click(cx.listener(|inbox, _, _, cx| {
                    let form = inbox.composer.as_mut().unwrap();
                    if !form.busy {
                        form.undo_menu = !form.undo_menu;
                        cx.notify();
                    }
                })))
                .child(compose_button("about-undo", "About undo").on_click(cx.listener(|inbox, _, _, cx| {
                    let form = inbox.composer.as_mut().unwrap();
                    form.about_undo = !form.about_undo;
                    cx.notify();
                }))))
            .when(form.undo_menu && !form.busy, |column| column.child(
                crate::ui::dropdown_menu(
                    "undo-delay-menu",
                    [
                        ("undo-off", "Off", 0u64),
                        ("undo-five", "5 seconds", 5),
                        ("undo-ten", "10 seconds", 10),
                        ("undo-thirty", "30 seconds", 30),
                    ]
                    .into_iter()
                    .map(|(id, label, seconds)| {
                        crate::ui::dropdown_item(id, label, None, form.undo_delay.unwrap_or(10) == seconds)
                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                inbox.change_undo_delay(seconds, cx)
                            }))
                            .into_any_element()
                    })
                    .collect(),
                ),
            ))
            .when(form.about_undo, |column| column.child("Cancel before submission. No recall after acceptance."))
    }

    fn schedule_controls(&self, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap_2()
            .child("Emc² must be running and online to send. Review a missed schedule. There is no recall after acceptance.")
            .child(div().flex().flex_wrap().gap_1().children([
                ("schedule-tomorrow", "Tomorrow morning", false),
                ("schedule-monday", "Monday morning", true),
            ].map(|(id, label, monday)| compose_button(id, label).on_click(cx.listener(
                move |inbox, _, _, cx| inbox.schedule_input.update(cx, |input, cx| {
                    input.set_text(mail_date::schedule_preset(now_millis(), monday), cx);
                }),
            )))))
            .child("Local date and time (YYYY-MM-DDTHH:MM)")
            .child(self.schedule_input.clone())
    }

    fn submit_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.composer.as_mut().unwrap();
        let scheduled = if form.schedule {
            let input = self.schedule_input.read(cx);
            let Some(at) = mail_date::schedule_timestamp(input.field.committed(), now_millis())
            else {
                form.status =
                    "Choose a valid local date and time between one minute and 366 days from now."
                        .into();
                input.focus.focus(window);
                cx.notify();
                return;
            };
            Some(at)
        } else {
            None
        };
        self.compose_inputs[form.last_field]
            .read(cx)
            .focus
            .focus(window);
        self.save_composer(true, scheduled, window, cx);
    }

    pub fn compose_pane(&self, window: &Window, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let form = self.composer.as_ref().unwrap();
        let privacy = self.settings.privacy;
        let composing = self.compose_is_composing(window, cx);
        let sender = self
            .snapshot
            .iter()
            .flat_map(|state| &state.accounts)
            .find(|account| account.id == form.account)
            .map(|account| {
                if privacy {
                    "••••••••"
                } else {
                    &account.email
                }
            })
            .unwrap_or("No sender");
        let mut panel = div()
            .id("compose-pane")
            .w_full()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .when(!form.expanded, |panel| {
                panel
                    .max_w(px(theme::COMPOSE_WIDTH))
                    .max_h(px(theme::COMPOSE_HEIGHT))
            })
            .rounded(px(theme::DIALOG_RADIUS))
            .bg(rgb(theme::palette().raised))
            .border_1()
            .border_color(rgb(theme::palette().rule))
            .map(theme::menu_shadow)
            .p_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_weight(FontWeight::SEMIBOLD)
                    .pb_2()
                    .mb_2()
                    .border_b_1()
                    .border_color(rgb(theme::palette().rule))
                    .child(if form.drafts_open {
                        "Drafts"
                    } else if form.reply_to.is_some() {
                        "Reply"
                    } else {
                        "New message"
                    })
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                compose_icon(
                                    "minimize-composer",
                                    if form.minimized { "expand" } else { "minimize" },
                                    if form.minimized { "Expand" } else { "Minimize" },
                                )
                                .on_click(cx.listener(
                                    |inbox, _, window, cx| {
                                        let form = inbox.composer.as_mut().unwrap();
                                        form.minimized = !form.minimized;
                                        if form.minimized || form.drafts_open {
                                            inbox.compose_close_focus.focus(window);
                                        } else {
                                            inbox.compose_inputs[form.last_field]
                                                .read(cx)
                                                .focus
                                                .focus(window);
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                compose_icon("expand-composer", "expand", "Expand to window")
                                    .on_click(cx.listener(|inbox, _, window, cx| {
                                        let form = inbox.composer.as_mut().unwrap();
                                        form.expanded = !form.expanded;
                                        form.minimized = false;
                                        if !form.drafts_open {
                                            inbox.compose_inputs[form.last_field]
                                                .read(cx)
                                                .focus
                                                .focus(window);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_control(
                                    "close-composer",
                                    "close",
                                    "Close",
                                    &self.compose_close_focus,
                                )
                                .on_click(cx.listener(
                                    |inbox, _, window, cx| inbox.close_composer(window, cx),
                                )),
                            ),
                    ),
            )
            .when(!form.drafts_open && !form.minimized, |panel| {
                panel
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(theme::COMPOSE_FIELD_GAP))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(theme::COMPOSE_FIELD_GAP))
                                    .child(compose_label("From"))
                                    .child(
                                        focused_control(
                                            "compose-from",
                                            "",
                                            &self.compose_from_focus,
                                        )
                                        .flex_1()
                                        .min_w_0()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_align(gpui::TextAlign::Left)
                                                .text_ellipsis()
                                                .child(sender.to_owned()),
                                        )
                                        .child(theme::icon("chevron"))
                                        .on_click(
                                            cx.listener(|inbox, _, window, cx| {
                                                inbox.compose_from_focus.focus(window);
                                                let form = inbox.composer.as_mut().unwrap();
                                                form.from_open = !form.from_open;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .when(form.from_open, |selector| {
                                selector.children(
                                    self.snapshot
                                        .iter()
                                        .flat_map(|state| state.accounts.iter())
                                        .map(|account| {
                                            let id = account.id.clone();
                                            let label = if privacy {
                                                "••••••••".into()
                                            } else {
                                                account.email.clone()
                                            };
                                            div()
                                                .id(gpui::SharedString::from(format!(
                                                    "sender-account-{id}"
                                                )))
                                                .ml(px(theme::COMPOSE_LABEL_WIDTH
                                                    + theme::COMPOSE_FIELD_GAP))
                                                .px_2()
                                                .py_1()
                                                .border_1()
                                                .border_color(rgb(if id == form.account {
                                                    theme::palette().accent
                                                } else {
                                                    theme::palette().rule
                                                }))
                                                .tab_index(0)
                                                .border_1()
                                                .focus(theme::focus_ring)
                                                .child(label)
                                                .on_click(cx.listener(
                                                    move |inbox, _, window, cx| {
                                                        inbox.compose_from_focus.focus(window);
                                                        let form = inbox.composer.as_mut().unwrap();
                                                        form.from_open = false;
                                                        if !form.busy
                                                            && !form
                                                                .dirty(&inbox.compose_inputs, cx)
                                                            && form.account != id
                                                        {
                                                            let drafts_open = form.drafts_open;
                                                            *form = Composer {
                                                                account: id.clone(),
                                                                drafts_open,
                                                                ..Default::default()
                                                            };
                                                            inbox.set_compose_text(
                                                                Default::default(),
                                                                cx,
                                                            );
                                                            inbox.refresh_composer(cx);
                                                        }
                                                        cx.notify();
                                                    },
                                                ))
                                        }),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(compose_button("show-cc", "Cc").on_click(cx.listener(
                                |inbox, _, window, cx| {
                                    inbox.composer.as_mut().unwrap().show_cc = true;
                                    inbox.compose_inputs[3].read(cx).focus.focus(window);
                                    cx.notify();
                                },
                            )))
                            .child(compose_button("show-bcc", "Bcc").on_click(cx.listener(
                                |inbox, _, window, cx| {
                                    inbox.composer.as_mut().unwrap().show_bcc = true;
                                    inbox.compose_inputs[4].read(cx).focus.focus(window);
                                    cx.notify();
                                },
                            ))),
                    )
                    .children(
                        [
                            (0, "To"),
                            (3, "Cc"),
                            (4, "Bcc"),
                            (1, "Subject"),
                            (2, "Message"),
                        ]
                        .into_iter()
                        .filter(|(index, _)| {
                            (*index != 3 || form.show_cc) && (*index != 4 || form.show_bcc)
                        })
                        .map(|(index, label)| {
                            div()
                                .mt_2()
                                .flex()
                                .gap(px(theme::COMPOSE_FIELD_GAP))
                                .items_start()
                                .child(compose_label(label).pt_2())
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(self.compose_inputs[index].clone()),
                                )
                        }),
                    )
                    .child(self.compose_tools(form, composing, cx))
                    .when(form.schedule, |panel| {
                        panel.child(self.schedule_controls(cx))
                    })
                    .when(form.discard, |panel| {
                        panel.child(
                            div()
                                .flex()
                                .gap_2()
                                .child("Discard this draft?")
                                .child(compose_button("cancel-discard-draft", "Cancel").on_click(
                                    cx.listener(|inbox, _, _, cx| {
                                        inbox.composer.as_mut().unwrap().discard = false;
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    compose_button("confirm-discard-draft", "Discard draft")
                                        .on_click(cx.listener(
                                            |inbox, event: &ClickEvent, window, cx| {
                                                if event.click_count() == 1 {
                                                    inbox.discard_compose(window, cx);
                                                }
                                            },
                                        )),
                                ),
                        )
                    })
                    .children(
                        form.attachments
                            .iter()
                            .enumerate()
                            .map(|(index, attachment)| {
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .child(if privacy {
                                        "Attachment".into()
                                    } else {
                                        attachment.filename.clone()
                                    })
                                    .child(
                                        div()
                                            .id(("remove-compose-attachment", index))
                                            .tab_index(0)
                                            .border_1()
                                            .focus(theme::focus_ring)
                                            .child("Remove")
                                            .on_click(cx.listener(move |inbox, _, _, cx| {
                                                if inbox.compose_editable()
                                                    && let Some(form) = inbox.composer.as_mut()
                                                    && index < form.attachments.len()
                                                {
                                                    form.attachments.remove(index);
                                                    cx.notify();
                                                }
                                            })),
                                    )
                            }),
                    )
                    .child(
                        div()
                            .mt_3()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .when(composing, |row| {
                                row.children(["Save draft", "Send"].map(|label| {
                                    div()
                                        .px_3()
                                        .h(px(theme::CONTROL_HEIGHT))
                                        .flex()
                                        .items_center()
                                        .rounded(px(theme::CONTROL_RADIUS))
                                        .bg(rgb(theme::palette().soft))
                                        .text_size(px(theme::LABEL_SIZE))
                                        .text_color(rgb(theme::palette().control_disabled))
                                        .child(label)
                                }))
                            })
                            .when(!composing && !form.busy && !form.blocked, |row| {
                                row.child(compose_button("save-draft", "Save draft").on_click(
                                    cx.listener(|inbox, _, window, cx| {
                                        let index = inbox.composer.as_ref().unwrap().last_field;
                                        inbox.compose_inputs[index].read(cx).focus.focus(window);
                                        inbox.save_composer(false, None, window, cx);
                                    }),
                                ))
                                .child(
                                    theme::mark(compose_button_base(
                                        "queue-draft",
                                        if form.schedule {
                                            "Schedule send"
                                        } else {
                                            "Send"
                                        },
                                    ))
                                    .h(px(36.))
                                    .bg(rgb(theme::palette().primary))
                                    .text_color(rgb(theme::palette().primary_ink))
                                    .hover(|button| button.bg(rgb(theme::palette().primary_hover)))
                                    .border_1()
                                    .focus(theme::focus_ring)
                                    .on_click(cx.listener(
                                        |inbox, _, window, cx| {
                                            inbox.submit_compose(window, cx);
                                        },
                                    )),
                                )
                                .child(
                                    compose_button(
                                        "send-later",
                                        if form.schedule {
                                            "Cancel scheduling"
                                        } else {
                                            "Send later"
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |inbox, _, _, cx| {
                                            let form = inbox.composer.as_mut().unwrap();
                                            form.schedule = !form.schedule;
                                            if form.schedule {
                                                inbox.schedule_input.update(cx, |input, cx| {
                                                    input.set_text(
                                                        mail_date::schedule_preset(
                                                            now_millis(),
                                                            false,
                                                        ),
                                                        cx,
                                                    )
                                                });
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(div().flex_1())
                                .child(
                                    compose_icon("discard-message", "trash", "Discard draft")
                                        .on_click(cx.listener(|inbox, _, window, cx| {
                                            inbox.composer.as_mut().unwrap().discard = false;
                                            inbox.discard_compose(window, cx);
                                        })),
                                )
                            })
                            .when(
                                !form.busy
                                    && !form.dirty(&self.compose_inputs, cx)
                                    && form.draft.is_some(),
                                |row| {
                                    row.child(compose_button("new-draft", "New draft").on_click(
                                        cx.listener(|inbox, _, window, cx| {
                                            let form = inbox.composer.as_mut().unwrap();
                                            if form.busy || form.dirty(&inbox.compose_inputs, cx) {
                                                return;
                                            }
                                            form.last_field = 0;
                                            form.set_draft(None);
                                            form.reply_to = None;
                                            form.schedule = false;
                                            form.load_extras(&Content::default());
                                            form.blocked = false;
                                            form.status.clear();
                                            inbox.set_compose_text(Default::default(), cx);
                                            inbox.compose_inputs[0].read(cx).focus.focus(window);
                                            cx.notify();
                                        }),
                                    ))
                                },
                            ),
                    )
                    .child(div().mt_2().child(if composing {
                        "Finish typing first".into()
                    } else if form.busy {
                        "Working…".into()
                    } else {
                        form.status.clone()
                    }))
                    .children(self.undo_send_control(form, cx))
            });
        if !form.drafts_open || form.minimized {
            return panel;
        }
        panel = panel
            .child(
                compose_button("return-to-composer", "Back to message")
                    .on_click(cx.listener(|inbox, _, window, cx| inbox.show_composer(window, cx))),
            )
            .child(
                div()
                    .mt_2()
                    .text_color(rgb(theme::palette().muted))
                    .child(if form.busy {
                        "Working…".into()
                    } else {
                        form.status.clone()
                    }),
            );
        panel = panel.child(
            div()
                .mt_4()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Saved drafts"),
        );
        for draft in &form.drafts {
            let id = draft.id.clone();
            let account = draft.account_id.clone();
            let account_label = self.compose_account_label(&account);
            let label = if privacy {
                "Private draft"
            } else if draft.subject.is_empty() {
                "(No subject)"
            } else {
                draft.subject.as_str()
            };
            panel = panel.child(
                div()
                    .id(gpui::SharedString::from(format!("saved-draft-{id}")))
                    .py_1()
                    .tab_index(0)
                    .border_1()
                    .focus(theme::focus_ring)
                    .cursor_pointer()
                    .child(format!("{label} · {account_label}"))
                    .on_click(cx.listener(move |inbox, _, window, cx| {
                        inbox.recover_draft(account.clone(), id.clone(), window, cx)
                    })),
            );
        }
        panel = panel
            .child(
                div().mt_4().flex().gap_2().child("Outbox").child(
                    compose_button("refresh-outbox", "Refresh")
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.refresh_composer(cx))),
                ),
            )
            .children(form.outbox.iter().rev().map(|entry| {
                let id = entry.id.clone();
                let undo = id.clone();
                div()
                    .py_1()
                    .child(format!(
                        "{} · {} · {}",
                        entry.label(),
                        entry.id.chars().take(8).collect::<String>(),
                        self.compose_account_label(&entry.account_id)
                    ))
                    .when_some(
                        entry.draft_identity(&form.drafts, privacy),
                        |row, identity| row.child(div().child(identity)),
                    )
                    .when_some(entry.warning.as_ref(), |row, warning| {
                        row.child(
                            div()
                                .text_color(rgb(theme::palette().warning))
                                .child(warning.clone()),
                        )
                    })
                    .when(entry.can_undo_send(now_millis()) && !form.busy, |row| {
                        row.child(
                            div()
                                .id(gpui::SharedString::from(format!("undo-outbox-{undo}")))
                                .child(compose_button("undo-outbox-send", "Undo send").on_click(
                                    cx.listener(move |inbox, _, window, cx| {
                                        inbox.edit_outbox(undo.clone(), false, window, cx)
                                    }),
                                )),
                        )
                    })
                    .when(entry.can_edit_or_discard() && !form.busy, |row| {
                        let send = id.clone();
                        let edit = id.clone();
                        let discard = id.clone();
                        row.child(
                            div()
                                .id(gpui::SharedString::from(format!("review-outbox-{id}")))
                                .flex()
                                .gap_2()
                                .when(entry.needs_review(), |actions| {
                                    actions.child(
                                        compose_button("send-held-outbox", "Send now").on_click(
                                            cx.listener(move |inbox, _, window, cx| {
                                                inbox.resolve_outbox(
                                                    send.clone(),
                                                    OutboxResolution::Send,
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                })
                                .child(compose_button("edit-held-outbox", "Edit").on_click(
                                    cx.listener(move |inbox, _, window, cx| {
                                        inbox.edit_outbox(edit.clone(), true, window, cx)
                                    }),
                                ))
                                .child(compose_button("discard-held-outbox", "Discard").on_click(
                                    cx.listener(move |inbox, _, window, cx| {
                                        inbox.resolve_outbox(
                                            discard.clone(),
                                            OutboxResolution::Discard,
                                            window,
                                            cx,
                                        )
                                    }),
                                )),
                        )
                    })
                    .when(
                        entry.state == Delivery::Pending
                            && entry.scheduled_for.is_some()
                            && !form.busy,
                        |row| {
                            row.child(
                                div()
                                    .id(gpui::SharedString::from(format!("reschedule-outbox-{id}")))
                                    .tab_index(0)
                                    .border_1()
                                    .focus(theme::focus_ring)
                                    .child("Reschedule in 1 hour")
                                    .on_click(cx.listener(move |inbox, _, _, cx| {
                                        inbox.reschedule_outbox(id.clone(), 3_600_000, cx)
                                    })),
                            )
                        },
                    )
            }));
        panel
    }

    fn compose_account_label(&self, account_id: &str) -> String {
        self.snapshot
            .iter()
            .flat_map(|state| &state.accounts)
            .enumerate()
            .find(|(_, account)| account.id == account_id)
            .map_or_else(
                || "Unknown account".into(),
                |(index, account)| {
                    if self.settings.privacy {
                        format!("Account {}", index + 1)
                    } else {
                        account.email.clone()
                    }
                },
            )
    }
}

fn compose_icon(id: &'static str, icon: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    compose_button(id, "")
        .p_0()
        .size(px(theme::ICON_CELL))
        .justify_center()
        .child(theme::icon(icon))
        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
}

fn compose_label(label: &'static str) -> Div {
    div()
        .w(px(theme::COMPOSE_LABEL_WIDTH))
        .flex_none()
        .text_size(px(theme::LABEL_SIZE))
        .text_color(rgb(theme::palette().muted))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_buttons_register_hover_once() {
        let _ = compose_button("save-draft", "Save draft");
        let _ = compose_button_base("queue-draft", "Send")
            .hover(|button| button.bg(rgb(theme::palette().primary_hover)));
    }
}
