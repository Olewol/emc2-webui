//! Window chrome, workspace toolbar, split layout math, account setup and modals.

use emc2_gpui_prototype::mail::MailAction;
#[cfg(windows)]
use gpui::WindowControlArea;
use gpui::{
    ClickEvent, Context, CursorStyle, Div, FocusHandle, FontWeight, Pixels, Window, div,
    prelude::*, px, relative, rgb,
};

use crate::{
    Inbox, theme,
    ui::{
        ActionKind, ControlTooltip, action_button as account_action, control_base,
        focused_control, keep_pointer_focus,
    },
};

// Both sides grow together, so search stays centred on the window. Only the
// title side shrinks, after search reaches its minimum, so the trailing
// controls are never clipped.
pub(crate) fn header_side(basis: f32, shrink: f32) -> Div {
    let mut side = div()
        .flex_grow()
        .flex_basis(px(basis))
        .h_full()
        .flex()
        .items_center();
    side.style().flex_shrink = Some(shrink);
    side
}


pub(crate) fn icon_control(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    focus: &FocusHandle,
) -> gpui::Stateful<Div> {
    keep_pointer_focus(focused_control(id, "", focus))
        .p_0()
        .size(px(theme::ICON_CELL))
        .flex_none()
        .justify_center()
        .text_color(rgb(theme::palette().muted))
        .child(theme::icon(icon))
        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
}

pub(crate) fn toolbar_button(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    enabled: bool,
) -> gpui::Stateful<Div> {
    keep_pointer_focus(control_base(id, label))
        .focus(theme::focus_ring)
        .when(enabled, |button| {
            button.hover(|style| {
                style
                    .bg(rgb(theme::palette().control_hover))
                    .text_color(rgb(theme::palette().ink))
            })
        })
        .when(!enabled, |button| button.cursor_default())
        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(tooltip)).into())
}

/// Renders subject and preview as one ellipsized text. GPUI 0.2.2 truncates
/// using the base font, so the heavier subject weight is the base and the
/// preview is the lighter highlight; the cut then always fits on one line.
/// Normal white-space keeps the flexible full-width layout cache keyed on its
/// final width; split rows supply a definite width before using no-wrap.

pub(crate) fn toolbar_icon(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    enabled: bool,
) -> gpui::Stateful<Div> {
    toolbar_icon_with_color(
        id,
        icon,
        label,
        focus,
        enabled,
        if enabled {
            theme::palette().nav_ink
        } else {
            theme::palette().control_disabled
        },
    )
}

pub(crate) fn toolbar_toggle(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    active: bool,
) -> gpui::Stateful<Div> {
    toolbar_icon_with_color(
        id,
        icon,
        label,
        focus,
        true,
        if active {
            theme::palette().accent
        } else {
            theme::palette().nav_ink
        },
    )
    .when(active, |button| {
        button.bg(rgb(theme::palette().accent_wash))
    })
}

pub(crate) fn toolbar_icon_with_color(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    enabled: bool,
    color: u32,
) -> gpui::Stateful<Div> {
    toolbar_button(id, "", label, enabled)
        .track_focus(focus)
        .p_0()
        .size(px(theme::ICON_CELL))
        .flex_none()
        .justify_center()
        .text_color(rgb(color))
        .child(theme::icon(icon).text_color(rgb(color)))
}


#[cfg(windows)]
pub(crate) fn caption_button(
    id: &'static str,
    icon: &'static str,
    area: WindowControlArea,
) -> gpui::Stateful<Div> {
    let close = matches!(area, WindowControlArea::Close);
    div()
        .id(id)
        .group(id)
        .occlude()
        .window_control_area(area)
        .w(px(theme::CAPTION_WIDTH))
        .h_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |button| {
            button.bg(rgb(if close {
                theme::CAPTION_CLOSE_HOVER
            } else {
                theme::palette().control_hover
            }))
        })
        .child(
            theme::icon(icon)
                .size(px(16.))
                .text_color(rgb(theme::palette().ink))
                .group_hover(id, move |icon| {
                    icon.text_color(rgb(if close {
                        0xffffff
                    } else {
                        theme::palette().ink
                    }))
                }),
        )
}


impl Inbox {
    pub(crate) fn trash_modal(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        div().id("trash-overlay").absolute().inset_0().occlude()
            .bg(gpui::rgba(theme::BACKDROP)).flex().items_center().justify_center()
            .child(div().w(px(theme::TRASH_DIALOG_WIDTH)).max_w(relative(0.9))
                .rounded(px(theme::DIALOG_RADIUS)).border_1().border_color(rgb(theme::palette().rule))
                .bg(rgb(theme::palette().pane)).p_4().flex().flex_col().gap_3().map(theme::menu_shadow)
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Move to Trash"))
                .child(div().text_color(rgb(theme::palette().muted)).child(
                    if self.batch_trash() {
                        "Move the selected emails to their provider’s Trash? This does not permanently delete them."
                    } else {
                        "Move this email to your provider’s Trash? It will be removed from this view. This does not permanently delete it."
                    }
                ))
                .child(div().flex().justify_between().gap_2()
                    .child(focused_control("cancel-trash", "Cancel", &self.mail_control_focus[5])
                        .on_click(cx.listener(|inbox, _, window, cx| inbox.dismiss_trash(window, cx))))
                    .child(focused_control("confirm-trash", "Move to Trash", &self.mail_control_focus[4])
                        .text_color(rgb(theme::palette().danger))
                        .on_click(cx.listener(|inbox, event: &ClickEvent, window, cx| {
                            if event.click_count() == 1 {
                                if inbox.batch_trash() {
                                    inbox.clear_batch_trash();
                                    inbox.act_checked(MailAction::Trash, cx);
                                    inbox.focus.focus(window);
                                    cx.notify();
                                    return;
                                }
                                inbox.act(MailAction::Trash, cx);
                                if inbox.confirm_trash.is_none() {
                                    inbox.focus.focus(window);
                                } else {
                                    inbox.dismiss_trash(window, cx);
                                }
                            }
                        }))))
            )
    }


    fn account_field(&self, i: usize, label: &'static str, cx: &mut Context<Self>) -> Div {
        let form = self.setup.as_ref().unwrap();
        let value = if i == 1 {
            "•".repeat(form.fields[i].chars().count())
        } else {
            form.fields[i].clone()
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::palette().muted))
                    .child(label),
            )
            .child(
                div()
                    .id(("account-field", i))
                    .h(px(theme::FIELD_HEIGHT))
                    .px_3()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .bg(rgb(theme::palette().raised))
                    .border_1()
                    .border_color(rgb(theme::palette().control_border))
                    .cursor(CursorStyle::IBeam)
                    .track_focus(&self.account_fields[i])
                    .focus(theme::focus_ring)
                    .child(value)
                    .on_click(cx.listener(move |inbox, _, window, cx| {
                        if let Some(form) = &mut inbox.setup {
                            form.last_field = i;
                        }
                        inbox.account_fields[i].focus(window);
                        cx.notify();
                    })),
            )
    }

    pub(crate) fn account_form(&self, cx: &mut Context<Self>) -> Div {
        let google = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.google_configured);
        let pending = self.setup_pending;
        let server_row =
            |inbox: &Self, server: usize, port: usize, label, cx: &mut Context<Self>| {
                div()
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
        div().flex_1().min_w_0().child(
            div()
                .id("account-setup")
                .size_full()
                .overflow_y_scroll()
                .flex()
                .justify_center()
                .px_6()
                .py_8()
                .child(
                    div()
                        .w_full()
                        .max_w(px(theme::ACCOUNT_FORM_WIDTH))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(theme::FORM_TITLE_SIZE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Add account"),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::LABEL_SIZE))
                                        .text_color(rgb(theme::palette().muted))
                                        .child(
                                            "Sign in with Google, or connect any IMAP mailbox \
                                             with an app password.",
                                        ),
                                ),
                        )
                        .child(
                            account_action(
                                "google-connect",
                                "Continue with Google",
                                &self.account_buttons[3],
                                ActionKind::Secondary,
                                google && !pending,
                            )
                            .w_full()
                            .justify_center()
                            .on_click(cx.listener(
                                |inbox, _, window, cx| inbox.submit_setup(true, window, cx),
                            )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(theme::palette().muted))
                                .child(div().flex_1().h(px(1.)).bg(rgb(theme::palette().rule)))
                                .child("or connect with IMAP")
                                .child(div().flex_1().h(px(1.)).bg(rgb(theme::palette().rule))),
                        )
                        .child(self.account_field(0, "Email", cx))
                        .child(self.account_field(1, "App password", cx))
                        .child(self.account_field(2, "Username (optional)", cx))
                        .child(server_row(self, 3, 4, "IMAP server", cx))
                        .child(server_row(self, 5, 6, "SMTP server", cx))
                        .when_some(self.status.as_ref(), |form, status| {
                            form.child(
                                div()
                                    .text_size(px(theme::LABEL_SIZE))
                                    .text_color(rgb(theme::palette().muted))
                                    .child(status.clone()),
                            )
                        })
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    account_action(
                                        "account-close",
                                        "Cancel",
                                        &self.account_buttons[4],
                                        ActionKind::Ghost,
                                        true,
                                    )
                                    .on_click(cx.listener(
                                        |inbox, _, window, cx| {
                                            inbox.setup = None;
                                            inbox.focus.focus(window);
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    account_action(
                                        "imap-connect",
                                        if pending {
                                            "Connecting…"
                                        } else {
                                            "Connect IMAP"
                                        },
                                        &self.account_buttons[2],
                                        ActionKind::Primary,
                                        !pending,
                                    )
                                    .on_click(cx.listener(
                                        |inbox, _, window, cx| {
                                            inbox.submit_setup(false, window, cx)
                                        },
                                    )),
                                ),
                        ),
                ),
        )
    }


    pub(crate) fn has_detail_pane(&self) -> bool {
        self.open.is_some() || self.setup.is_some()
    }

    pub(crate) fn working_width(&self, window: &Window) -> Pixels {
        let sidebar = if self.sidebar.open {
            theme::SIDEBAR_WIDTH
        } else {
            0.
        };
        window.viewport_size().width
            - px(sidebar + 2. * (theme::FRAME_GAP + theme::VIEWPORT_EDGE_INSET))
    }

    pub(crate) fn max_list_width(&self, window: &Window) -> Pixels {
        (self.working_width(window) - px(theme::READER_MIN + theme::SPLITTER_WIDTH))
            .max(px(theme::LIST_MIN))
    }

    pub(crate) fn split_list_width(&self, window: &Window) -> Pixels {
        self.list_width
            .unwrap_or_else(|| {
                (window.viewport_size().width * 0.31)
                    .clamp(px(theme::LIST_MIN), px(theme::LIST_MAX))
            })
            .min(self.max_list_width(window))
    }

    /// A sidebar group heading that folds its rows; the fold is saved with the layout.

    pub(crate) fn workspace_toolbar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .h(px(theme::HEADER_HEIGHT))
            .flex_none()
            .pt(px(theme::HEADER_TOP_INSET))
            .when(self.sidebar.open, |bar| bar.pl_2p5())
            .when(!self.sidebar.open, |bar| bar.pl_4())
            .when(!cfg!(windows) || self.preview, |bar| bar.pr_4())
            .when(cfg!(windows) && !self.preview, |bar| {
                bar.pr(px(theme::CAPTION_WIDTH * 3. + 8.))
            })
            .flex()
            .items_center()
            .gap_2()
            .when(self.preview, |bar| {
                bar.child(
                    icon_control(
                        "sidebar-toggle",
                        "sidebar",
                        if self.sidebar.open {
                            "Hide sidebar ([)"
                        } else {
                            "Show sidebar ([)"
                        },
                        &self.rail_focus[1],
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_sidebar(cx))),
                )
            })
            .when(self.preview, |bar| {
                let (title, search, trailing) = self.header_controls(cx);
                bar.child(
                    header_side(theme::HEADER_TITLE_SIDE_WIDTH, 1.)
                        .min_w(px(theme::HEADER_TITLE_WIDTH))
                        .h_full()
                        .flex()
                        .items_center()
                        .when(cfg!(windows), |side| {
                            side.occlude()
                                .window_control_area(gpui::WindowControlArea::Drag)
                        })
                        .child(title),
                )
                .child(search)
                .child(
                    header_side(theme::HEADER_SIDE_WIDTH, 0.)
                        .gap_2()
                        .children(trailing)
                        .children(self.toolbar_settings(cx))
                        .when(cfg!(windows), |side| {
                            side.child(div().flex_none().w(px(theme::CAPTION_SPACER)))
                        }),
                )
            })
            .when(!self.preview, |bar| {
                bar.child(
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .when(cfg!(windows), |space| {
                            space
                                .occlude()
                                .window_control_area(gpui::WindowControlArea::Drag)
                        })
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.page_title()),
                )
            })
            .when(!self.preview, |bar| bar.children(self.toolbar_settings(cx)))
    }

    pub(crate) fn toolbar_settings(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut items = Vec::new();
        if self.preference_error {
            items.push(
                div()
                    .font_family(theme::META_FONT)
                    .text_size(px(theme::META_SIZE))
                    .text_color(rgb(theme::palette().muted))
                    .child("Image preference could not be saved.")
                    .into_any_element(),
            );
        }
        items.push(
            theme::toolbar_group()
                .child(
                    icon_control(
                        "appearance-toggle",
                        if theme::is_dark() { "sun" } else { "moon" },
                        if theme::is_dark() {
                            "Switch to light mode"
                        } else {
                            "Switch to dark mode"
                        },
                        &self.appearance_focus,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.toggle_appearance_mode(cx);
                    })),
                )
                .children(
                    [
                        ("privacy-toggle", "eye", self.settings.privacy),
                        ("image-toggle", "image", self.settings.images()),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (id, icon, enabled))| {
                        let label = match (index, enabled) {
                            (0, true) => "Privacy: on",
                            (0, false) => "Privacy: off",
                            (_, true) => "Images: on",
                            (_, false) => "Images: off",
                        };
                        toolbar_toggle(
                            id,
                            icon,
                            label,
                            &self.reader_toggles[index],
                            if index == 0 { enabled } else { !enabled },
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.update_reader_settings(index == 0, cx);
                        }))
                    }),
                )
                .into_any_element(),
        );
        items
    }

    #[cfg(windows)]
    pub(crate) fn window_caption(window: &Window) -> Div {
        div()
            .absolute()
            .top_0()
            .right_0()
            .h(px(theme::HEADER_HEIGHT + theme::HEADER_TOP_INSET))
            .flex()
            .child(caption_button(
                "caption-min",
                "caption-minimize",
                WindowControlArea::Min,
            ))
            .child(caption_button(
                "caption-max",
                if window.is_maximized() {
                    "caption-restore"
                } else {
                    "caption-maximize"
                },
                WindowControlArea::Max,
            ))
            .child(caption_button(
                "caption-close",
                "close",
                WindowControlArea::Close,
            ))
    }

}
