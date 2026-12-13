//! Inbox category tabs, message list rows, hover actions and sender logo loading.

use emc2_gpui_prototype::{
    mail::{MailAction, MailView, Summary},
    preview::preview_text,
};
use gpui::{
    ClickEvent, Context, Div, FontWeight, HighlightStyle, Pixels, Rgba, StyledText, Window, div,
    prelude::*, px, rgb,
};

use crate::{ControlTooltip, Inbox, controls, now_millis, sender_visual, theme};

fn subject_line(
    subject: &str,
    preview: &str,
    ink: Rgba,
    unread: bool,
    width: Option<Pixels>,
) -> Div {
    let subject = subject.trim();
    let text = if preview.is_empty() {
        subject.to_owned()
    } else {
        format!("{subject}  {preview}")
    };
    let preview_style = HighlightStyle {
        color: Some(rgb(theme::palette().muted).into()),
        font_weight: Some(FontWeight::NORMAL),
        ..Default::default()
    };
    let preview_run = (!preview.is_empty()).then(|| (subject.len()..text.len(), preview_style));
    div()
        .w_full()
        .min_w_0()
        .line_clamp(1)
        .when_some(width, |line, width| line.w(width).whitespace_nowrap())
        .text_ellipsis()
        .text_size(px(theme::LABEL_SIZE))
        .text_color(ink)
        .font_weight(if unread {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .child(StyledText::new(text).with_highlights(preview_run))
}


impl Inbox {
    pub(crate) fn inbox_tabs(&self, cx: &mut Context<Self>) -> Div {
        let counts = self.view_counts.tab_unread;
        div()
            .px(px(theme::VIEWPORT_PADDING))
            .py(px(theme::VIEWPORT_PADDING))
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .border_b_1()
            .border_color(rgb(theme::palette().rule))
            .children(
                MailView::INBOX
                    .into_iter()
                    .enumerate()
                    .filter(|(_, view)| self.preview || *view == MailView::Primary)
                    .map(|(index, view)| {
                        div()
                            .id(view.label())
                            .relative()
                            .h(px(theme::TAB_HEIGHT))
                            .px(px(9.))
                            .rounded(px(theme::VIEWPORT_TAB_RADIUS))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px(theme::LABEL_SIZE))
                            .text_color(rgb(theme::palette().muted))
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .when(self.view == view, |tab| {
                                tab.text_color(rgb(theme::palette().ink))
                                    .font_weight(FontWeight::MEDIUM)
                                    .bg(rgb(theme::palette().selected))
                            })
                            .child(
                                theme::icon(
                                    [
                                        "inbox",
                                        "social",
                                        "promotions",
                                        "newsletters",
                                        "transactions",
                                        "updates",
                                    ][index],
                                )
                                .size(px(14.))
                                .text_color(rgb(
                                    if self.view == view {
                                        theme::palette().accent
                                    } else {
                                        theme::palette().muted
                                    },
                                )),
                            )
                            .child(view.label())
                            .when(counts[index] > 0, |tab| {
                                tab.child(
                                    div()
                                        .px(px(5.))
                                        .rounded_full()
                                        .bg(rgb(theme::palette().raised))
                                        .font_family(theme::META_FONT)
                                        .text_size(px(theme::META_SIZE))
                                        .text_color(rgb(theme::palette().muted))
                                        .child(counts[index].to_string()),
                                )
                            })
                            .when(self.preview, |tab| {
                                tab.tab_index(0)
                                    .cursor_pointer()
                                    .hover(|tab| {
                                        tab.bg(theme::hover())
                                            .text_color(rgb(theme::palette().ink))
                                    })
                                    .border_1()
                                    .focus(theme::focus_ring)
                                    .on_click(cx.listener(move |inbox, event, window, cx| {
                                        inbox.activate_mail_view(view, event, window, cx);
                                    }))
                            })
                    }),
            )
    }

    /// Fetch at most four visible-domain logos at once. Failed lookups are
    /// remembered for this window; scrolling cannot repeatedly hit a sender.
    fn request_logo(&mut self, row: usize, cx: &mut Context<Self>) {
        if self.settings.privacy
            || !self.settings.images()
            || self.logo_requested.len() >= 128
            || self.logo_inflight >= 4
        {
            return;
        }
        let Some(domain) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.messages.get(*self.rows.get(row)?))
            .and_then(|mail| mail.address.as_deref())
            .and_then(emc2_gpui_prototype::sender::logo_domain)
        else {
            return;
        };
        if self.logo_requested.contains(&domain) {
            return;
        }
        // Remember misses too; four in-flight requests and 128 domains bound
        // both work and the cache independently of mailbox size.
        self.logo_requested.insert(domain.clone());
        self.logo_inflight += 1;
        let api = self.api.clone();
        let load = cx.background_executor().spawn(async move {
            api.logo(&domain)
                .ok()
                .and_then(|(mime, bytes)| sender_visual::decode(&mime, &bytes))
                .map(|image| (domain, image))
        });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |inbox, cx| {
                inbox.logo_inflight -= 1;
                if let Some((domain, image)) = result {
                    inbox.logos.insert(domain, image);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn row_actions(&self, row: usize, mail: &Summary, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let enabled = !self.action_pending
            && !self.sync_pending
            && !self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.syncing);
        let actions = [
            ("archive", "Archive", MailAction::Archive),
            (
                "snooze",
                "Snooze for one hour",
                MailAction::Snooze {
                    until: now_millis() + 3_600_000,
                },
            ),
            (
                "read",
                if mail.unread {
                    "Mark as read"
                } else {
                    "Mark as unread"
                },
                if mail.unread {
                    MailAction::Read
                } else {
                    MailAction::Unread
                },
            ),
            (
                "star",
                if mail.pinned {
                    "Unpin email"
                } else {
                    "Pin email"
                },
                if mail.pinned {
                    MailAction::Unpin
                } else {
                    MailAction::Pin
                },
            ),
            ("trash", "Move to Trash", MailAction::Trash),
        ];
        div()
            .id(("row-actions", row))
            .absolute()
            .right(px(6.))
            .top(px(3.))
            .h(px(32.))
            .flex()
            .items_center()
            .gap_0p5()
            .px_1()
            .rounded(px(6.))
            .bg(rgb(theme::palette().control_hover))
            .children(
                actions
                    .into_iter()
                    .filter(|(_, _, action)| self.view.allows(mail, *action, now_millis()))
                    .map(|(icon, label, action)| {
                        let identity = (mail.id.clone(), mail.account_id.clone());
                        div()
                            .id((icon, row))
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .hover(|button| button.bg(rgb(theme::palette().raised)))
                            .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
                            .child(theme::icon(icon).size(px(14.)))
                            .on_click(cx.listener(move |inbox, _, window, cx| {
                                cx.stop_propagation();
                                if !enabled {
                                    return;
                                }
                                let Some(mail) = inbox.snapshot.as_ref().and_then(|snapshot| {
                                    emc2_gpui_prototype::mail::row_target(
                                        &snapshot.messages,
                                        &inbox.rows,
                                        row,
                                        (&identity.0, &identity.1),
                                    )
                                }) else {
                                    return;
                                };
                                inbox.focus.focus(window);
                                if matches!(action, MailAction::Trash) {
                                    inbox.selected = row;
                                    inbox.confirm_trash =
                                        Some((mail.id.clone(), mail.account_id.clone()));
                                    inbox.mail_control_focus[5].focus(window);
                                    cx.notify();
                                } else {
                                    let action = if matches!(action, MailAction::Snooze { .. }) {
                                        MailAction::Snooze {
                                            until: now_millis() + 3_600_000,
                                        }
                                    } else {
                                        action
                                    };
                                    inbox.act_on(row, action, cx);
                                }
                            }))
                    }),
            )
    }

    /// Renders the visible rows for GPUI's virtual scrolling list.
    pub(crate) fn row(
        &mut self,
        row: usize,
        split: bool,
        list_focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.request_logo(row, cx);
        let message = &self
            .snapshot
            .as_ref()
            .expect("rows require a snapshot")
            .messages[self.rows[row]];
        let hidden = self.settings.privacy;
        let sender = if hidden {
            "••••••••".into()
        } else {
            message.sender.clone()
        };
        let date = (!hidden).then(|| theme::relative_date(message.date, now_millis()));
        let subject = if hidden {
            "••••••••".into()
        } else {
            message.subject.clone()
        };
        let preview = if hidden {
            String::new()
        } else {
            preview_text(&message.preview)
        };
        let selected = self.selected == row;
        let open = self.open == Some(row);
        let weight = if message.unread {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        let ink = rgb(if message.unread {
            theme::palette().ink
        } else {
            theme::palette().read_ink
        });
        let row_element = div()
            .id(("message", row))
            .relative()
            .rounded(px(theme::CONTROL_RADIUS))
            .w_full()
            .h(px(theme::row_height(split)))
            .px(px(theme::row_inset()))
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(!selected && !open, |this| {
                this.hover(|this| this.bg(theme::hover()))
            })
            .when(selected, |this| this.bg(rgb(theme::palette().selected)))
            .when(open, |this| this.bg(rgb(theme::palette().selected)))
            .when(open || (selected && list_focused), |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(4.))
                        .top(px(10.))
                        .bottom(px(10.))
                        .rounded_full()
                        .w(px(theme::ROW_MARK_WIDTH))
                        .bg(rgb(theme::palette().accent)),
                )
            })
            // Build controls only for the hovered row, not hidden toolbars
            // for every message in the viewport.
            .on_hover(cx.listener(move |inbox, hovered, _, cx| {
                let next = if *hovered {
                    Some(row)
                } else if inbox.hovered_row == Some(row) {
                    None
                } else {
                    inbox.hovered_row
                };
                if inbox.hovered_row != next {
                    inbox.hovered_row = next;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |inbox, event: &ClickEvent, window, cx| {
                inbox.focus.focus(window);
                inbox.confirm_trash = None;
                inbox.selected = row;
                let should_open = match inbox.interaction.opening {
                    emc2_gpui_prototype::interaction::OpeningMode::Single => {
                        event.click_count() >= 1
                    }
                    emc2_gpui_prototype::interaction::OpeningMode::Double => {
                        event.click_count() == 2
                    }
                };
                if should_open {
                    inbox.open_row(row, cx);
                } else {
                    cx.notify();
                }
            }))
            .child(
                if controls::show_row_checkbox(
                    self.preview,
                    self.hovered_row == Some(row),
                    self.controls.is_checked(message),
                ) {
                    self.checkbox(row, message, cx).into_any_element()
                } else {
                    sender_visual::avatar(
                        &sender,
                        message.address.as_deref().unwrap_or(&sender),
                        hidden,
                        message.unread,
                        if hidden || !self.settings.images() {
                            None
                        } else {
                            message
                                .address
                                .as_deref()
                                .and_then(emc2_gpui_prototype::sender::logo_domain)
                                .and_then(|domain| self.logos.get(&domain).cloned())
                        },
                    )
                    .into_any_element()
                },
            );
        if split {
            row_element.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .line_clamp(1)
                                    .text_ellipsis()
                                    .text_size(px(theme::LABEL_SIZE))
                                    .font_weight(weight)
                                    .text_color(ink)
                                    .child(sender),
                            )
                            .when_some(date, |line, date| {
                                line.child(
                                    div()
                                        .flex_none()
                                        .font_family(theme::META_FONT)
                                        .text_size(px(theme::META_SIZE))
                                        .text_color(rgb(theme::palette().muted))
                                        .child(date),
                                )
                            }),
                    )
                    .child(subject_line(
                        &subject,
                        &preview,
                        ink,
                        message.unread,
                        Some(
                            (self.split_list_width(window)
                                - px(16. + 2. * theme::row_inset() + 24. + 8.))
                            .max(px(1.)),
                        ),
                    )),
            )
        } else {
            row_element
                .text_size(px(theme::LABEL_SIZE))
                .child(
                    div()
                        .w(px(theme::COMPACT_SENDER_WIDTH))
                        .flex_none()
                        .text_ellipsis()
                        .font_weight(weight)
                        .text_color(ink)
                        .child(sender),
                )
                .child(div().flex_1().min_w_0().child(subject_line(
                    &subject,
                    &preview,
                    ink,
                    message.unread,
                    None,
                )))
                .when_some(date, |row, date| {
                    row.child(
                        div()
                            .flex_none()
                            .text_color(rgb(theme::palette().muted))
                            .font_family(theme::META_FONT)
                            .text_size(px(theme::META_SIZE))
                            .child(date),
                    )
                })
                .when(self.preview && self.hovered_row == Some(row), |element| {
                    element.child(self.row_actions(row, message, cx))
                })
        }
    }
}
