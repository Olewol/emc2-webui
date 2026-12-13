//! Message reader pane, mail action bar, attachments and download persistence.

use std::path::Path;

use emc2_gpui_prototype::{
    mail::{Attachment, MailAction, MailView, Summary},
    mail_date,
};
use gpui::{
    Context, Div, FocusHandle, FontWeight, Pixels, ScrollStrategy, Window, div, prelude::*, px,
    relative, rgb,
};

use crate::{
    AttachmentState, ControlTooltip, Inbox, PRIVATE_SAVE_TYPES, download_dir, now_millis, reader,
    shell::{icon_control, toolbar_icon, toolbar_toggle},
    theme, write_download,
};

pub(crate) fn reader_icon(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    focus: &FocusHandle,
) -> gpui::Stateful<Div> {
    toolbar_icon(id, icon, label, focus, true)
}

impl Inbox {
    pub(crate) fn mail_controls(&self, reader: bool, cx: &mut Context<Self>) -> Div {
        let action_icon = if reader { reader_icon } else { icon_control };
        // Reader icons sit edge to edge so the toolbar fits READER_MIN.
        let mut bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .when(!reader, |bar| bar.gap_1());
        if reader {
            bar = bar.child(
                reader_icon(
                    "reader-back",
                    "back",
                    "Back to list",
                    &self.mail_control_focus[7],
                )
                .on_click(cx.listener(|inbox, _, window, cx| {
                    inbox.close_reader();
                    inbox.reveal_mail_row(inbox.selected, ScrollStrategy::Center);
                    inbox.focus.focus(window);
                    cx.notify();
                })),
            );
        }
        if let Some(snapshot) = &self.snapshot {
            if self.action_pending || snapshot.syncing || self.sync_pending {
                return bar
                    .text_color(rgb(theme::palette().muted))
                    .child(if self.action_pending {
                        "Saving mail action…"
                    } else {
                        "Syncing…"
                    });
            }
            if let Some(mail) = self.selected_mail() {
                let actions = [
                    (
                        "read",
                        if mail.unread {
                            "Mark read"
                        } else {
                            "Mark unread"
                        },
                        if mail.unread {
                            MailAction::Read
                        } else {
                            MailAction::Unread
                        },
                    ),
                    (
                        "done",
                        if mail.archived {
                            "Move to Inbox"
                        } else {
                            "Done"
                        },
                        if mail.archived {
                            MailAction::Inbox
                        } else {
                            MailAction::Archive
                        },
                    ),
                    (
                        "snooze",
                        if self.view == MailView::Snoozed {
                            "Unsnooze"
                        } else {
                            "Snooze 1 hour"
                        },
                        if self.view == MailView::Snoozed {
                            MailAction::Unsnooze
                        } else {
                            MailAction::Snooze { until: 0 }
                        },
                    ),
                ];
                for (index, (id, label, action)) in actions.into_iter().enumerate() {
                    if !self.view.allows(mail, action, now_millis()) {
                        continue;
                    }
                    let icon = match id {
                        "done" if mail.archived => "inbox",
                        "done" => "done",
                        "snooze" => "snooze",
                        _ => "read",
                    };
                    bar = bar.child(
                        action_icon(id, icon, label, &self.mail_control_focus[index]).on_click(
                            cx.listener(move |inbox, _, window, cx| {
                                inbox.focus.focus(window);
                                let action = if id == "snooze"
                                    && matches!(action, MailAction::Snooze { .. })
                                {
                                    MailAction::Snooze {
                                        until: now_millis() + 3_600_000,
                                    }
                                } else {
                                    action
                                };
                                inbox.act(action, cx);
                            }),
                        ),
                    );
                }
                bar = bar.child(
                    action_icon(
                        "trash",
                        "trash",
                        "Move to Trash",
                        &self.mail_control_focus[3],
                    )
                    .on_click(cx.listener(|inbox, _, window, cx| {
                        inbox.confirm_trash = inbox
                            .selected_mail()
                            .map(|mail| (mail.id.clone(), mail.account_id.clone()));
                        inbox.mail_control_focus[5].focus(window);
                        cx.notify();
                    })),
                );
            }
        }
        bar.when(self.undo.is_some(), |bar| {
            bar.child(self.undo_control(reader, cx))
        })
    }

    pub(crate) fn undo_control(&self, reader: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let action_icon = if reader { reader_icon } else { icon_control };
        action_icon("undo", "undo", "Undo", &self.mail_control_focus[6]).on_click(cx.listener(
            |inbox, _, window, cx| {
                inbox.focus.focus(window);
                inbox.undo_action(cx);
            },
        ))
    }


    fn attachment_list(&self, mail: &Summary, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(rgb(palette.rule))
            .child(
                div()
                    .text_size(px(theme::META_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "{} ATTACHMENT{}",
                        mail.attachments.len(),
                        if mail.attachments.len() == 1 { "" } else { "S" }
                    )),
            )
            .child(div().flex().flex_wrap().gap_2().children(
                mail.attachments.iter().enumerate().map(|(index, file)| {
                    let key = format!("{}:{}", mail.id, file.id);
                    let state = self.attachments.get(&key);
                    let name = if self.settings.privacy || file.filename.trim().is_empty() {
                        format!("Attachment {}", index + 1)
                    } else {
                        file.filename.clone()
                    };
                    let size = if file.size_is_estimate {
                        format!("About {}", theme::file_size(file.size))
                    } else {
                        theme::file_size(file.size)
                    };
                    let (detail, icon, label) = match state {
                        Some(AttachmentState::Saving) => ("Saving…".to_owned(), "sync", "Saving"),
                        Some(AttachmentState::Saved(_)) => {
                            ("Saved · Open".to_owned(), "forward", "Open file")
                        }
                        Some(AttachmentState::Failed) => (
                            "Download failed · Retry".to_owned(),
                            "download",
                            "Retry download",
                        ),
                        None => (size, "download", "Download"),
                    };
                    let id = mail.id.clone();
                    let file = file.clone();
                    div()
                        .id(("attachment", index))
                        .h(px(theme::FIELD_HEIGHT + 8.))
                        .pl_2()
                        .pr_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(theme::CONTROL_RADIUS))
                        .border_1()
                        .border_color(rgb(palette.quiet_border))
                        .bg(rgb(palette.raised))
                        .cursor_pointer()
                        .hover(|chip| chip.bg(rgb(palette.control_hover)))
                        .tab_index(0)
                        .focus(theme::focus_ring)
                        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
                        .child(
                            div()
                                .size(px(28.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(8.))
                                .bg(rgb(palette.soft))
                                .child(theme::icon("paperclip").text_color(rgb(palette.muted))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .max_w(px(theme::ATTACHMENT_NAME_WIDTH))
                                .child(
                                    div()
                                        .text_size(px(theme::LABEL_SIZE))
                                        .text_color(rgb(palette.ink))
                                        .text_ellipsis()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::META_SIZE))
                                        .font_family(theme::META_FONT)
                                        .text_color(rgb(palette.muted))
                                        .child(detail),
                                ),
                        )
                        .child(theme::icon(icon).text_color(rgb(palette.muted)))
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.save_attachment(id.clone(), file.clone(), cx)
                        }))
                }),
            ))
    }

    /// Asks where to save an attachment, then downloads it; a saved file opens.
    fn save_attachment(&mut self, id: String, file: Attachment, cx: &mut Context<Self>) {
        let key = format!("{id}:{}", file.id);
        match self.attachments.get(&key) {
            Some(AttachmentState::Saving) => return,
            Some(AttachmentState::Saved(path)) => return cx.open_with_system(path),
            _ => {}
        }
        let Some(csrf) = self.snapshot.as_ref().map(|state| state.csrf.clone()) else {
            return;
        };
        let filename = Path::new(&file.filename)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.trim().is_empty());
        // Privacy hides the name but keeps a common file type so the file opens with
        // its app; any other suffix could itself be private text.
        let name = match filename {
            Some(name) if !self.settings.privacy => name.to_owned(),
            _ => match filename
                .and_then(|name| Path::new(name).extension())
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .filter(|extension| PRIVATE_SAVE_TYPES.contains(&extension.as_str()))
            {
                Some(extension) => format!("attachment.{extension}"),
                None => "attachment".to_owned(),
            },
        };
        let prompt = cx.prompt_for_new_path(&download_dir(), Some(&name));
        let api = self.api.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    eprintln!("ATTACHMENT_ERROR {error}");
                    this.update(cx, |inbox, cx| {
                        inbox.attachments.insert(key, AttachmentState::Failed);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let saving = key.clone();
            this.update(cx, |inbox, cx| {
                inbox.attachments.insert(saving, AttachmentState::Saving);
                cx.notify();
            })
            .ok();
            let target = path.clone();
            let saved = executor
                .spawn(async move {
                    let bytes = api.attachment(&csrf, &id, &file)?;
                    write_download(&target, &bytes)?;
                    Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
                })
                .await;
            this.update(cx, |inbox, cx| {
                match &saved {
                    // The file now holds this attachment, so other chips no longer open it.
                    Ok(()) => inbox.attachments.retain(|_, state| {
                        !matches!(state, AttachmentState::Saved(saved) if saved == &path)
                    }),
                    Err(error) => eprintln!("ATTACHMENT_ERROR {error}"),
                }
                inbox.attachments.insert(
                    key,
                    match saved {
                        Ok(()) => AttachmentState::Saved(path),
                        Err(_) => AttachmentState::Failed,
                    },
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Fetches the selected message without changing its read state.

    pub(crate) fn reader(
        &mut self,
        list_width: Option<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let reader_width = match list_width {
            Some(list_width) => self.working_width(window) - list_width - px(theme::SPLITTER_WIDTH),
            None => self.working_width(window),
        };
        let text_indent = if reader_width >= px(600.) {
            theme::READER_TEXT_INDENT
        } else {
            0.
        };
        let content = match (self.open, &self.snapshot) {
            (Some(row), Some(snapshot)) => {
                let message = &snapshot.messages[self.rows[row]];
                let body = self.body.as_ref();
                let paper = self.paper && theme::is_dark();
                let content = body.map(|body| {
                    reader::content(
                        body,
                        &self.images,
                        if paper {
                            &theme::LIGHT
                        } else {
                            theme::palette()
                        },
                    )
                });
                div()
                    .w_full()
                    .max_w(px(theme::READER_MEASURE))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div().flex().items_start().gap_2().child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(theme::SUBJECT_SIZE))
                                .line_height(relative(1.25))
                                .font_weight(FontWeight::MEDIUM)
                                .child(body.map(|body| body.subject.clone()).unwrap_or_default()),
                        ),
                    )
                    .child(div().flex().flex_wrap().items_start().gap_3().when_some(
                        body,
                        |line, body| {
                            let index = snapshot
                                .accounts
                                .iter()
                                .position(|account| account.id == message.account_id)
                                .unwrap_or(0);
                            line.child(theme::avatar(
                                body.sender.chars().next().unwrap_or(' ').to_string(),
                                index,
                                theme::READER_AVATAR_SIZE,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .text_size(px(theme::LABEL_SIZE))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(body.sender.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_color(rgb(theme::palette().muted))
                                                    .text_size(px(theme::PREVIEW_SIZE))
                                                    .child(body.address.clone()),
                                            ),
                                    )
                                    .when_some(
                                        message.to.as_deref().filter(|to| !to.trim().is_empty()),
                                        |column, to| {
                                            column.child(
                                                div()
                                                    .text_color(rgb(theme::palette().muted))
                                                    .font_family(theme::META_FONT)
                                                    .text_size(px(theme::META_SIZE))
                                                    .child(if self.settings.privacy {
                                                        "To ••••••••".to_owned()
                                                    } else {
                                                        format!("To {to}")
                                                    }),
                                            )
                                        },
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1()
                                    .when(reader_width < px(600.), |actions| {
                                        actions.w_full().justify_end()
                                    })
                                    .when(!self.settings.privacy, |actions| {
                                        actions.child(
                                            div()
                                                .flex_none()
                                                .mr_2()
                                                .text_size(px(theme::PREVIEW_SIZE))
                                                .text_color(rgb(theme::palette().muted))
                                                .child(mail_date::full_date(message.date)),
                                        )
                                    })
                                    .when(self.preview, |actions| {
                                        actions.children(self.reader_heading(row, message, cx))
                                    })
                                    .when(theme::is_dark() && !body.nodes.is_empty(), |actions| {
                                        actions.child(
                                            toolbar_toggle(
                                                "reader-paper",
                                                "paper",
                                                if paper {
                                                    "Use dark background"
                                                } else {
                                                    "Use light background"
                                                },
                                                &self.paper_focus,
                                                paper,
                                            )
                                            .on_click(
                                                cx.listener(|inbox, _, _, cx| {
                                                    inbox.paper = !inbox.paper;
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                    }),
                            )
                        },
                    ))
                    .when_some(content, |this, (element, _)| {
                        this.child(div().min_w_0().pl(px(text_indent)).child(if paper {
                            div()
                                .p(px(theme::PAPER_INSET))
                                .rounded(px(theme::PRIMARY_RADIUS))
                                .bg(rgb(theme::LIGHT.raised))
                                .border_1()
                                .border_color(rgb(theme::DARK.quiet_border))
                                .child(element)
                        } else {
                            div().child(element)
                        }))
                    })
                    .when(body.is_some() && !message.attachments.is_empty(), |this| {
                        this.child(
                            div()
                                .pl(px(text_indent))
                                .child(self.attachment_list(message, cx)),
                        )
                    })
                    .when(body.is_some() && self.preview, |this| {
                        this.child(
                            div()
                                .pl(px(text_indent))
                                .child(self.reader_reply_actions(cx)),
                        )
                    })
                    .when(self.body.is_none(), |this| {
                        this.child(
                            self.body_error
                                .clone()
                                .unwrap_or_else(|| "Loading message…".into()),
                        )
                    })
            }
            _ => div()
                .text_color(rgb(theme::palette().muted))
                .child("Open a message to read it here."),
        };
        div().flex_1().min_w_0().min_h_0().child(
            div()
                .id("reader")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.reader_scroll)
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .p(px(theme::READER_INSET))
                .child(content.flex_none()),
        )
    }
}
