//! Navigation sidebar (Workspace, Mail, and Accounts sections).

use emc2_gpui_prototype::{
    mail::MailView,
    settings_sections::Section,
    sidebar_layout::Heading,
    workspace::WorkPage,
};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    Inbox, now_millis, sender_visual,
    shell::icon_control,
    theme,
    ui::{control_base, count_badge, keep_pointer_focus},
};

pub(crate) fn rail_control(id: &'static str, icon: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    rail_row(id, icon, label).hover(|row| row.bg(rgba(theme::palette().nav_selected)))
}

fn rail_row(id: &'static str, icon: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    control_base(id, "")
        .w_full()
        .h(px(theme::nav_height()))
        .text_color(rgb(theme::palette().nav_ink))
        .gap_2()
        .child(theme::icon(icon).text_color(rgb(theme::palette().muted)))
        .child(div().flex_1().child(label))
}


impl Inbox {
    fn rail_section(
        &self,
        heading: Heading,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let folded = self.sidebar.folded(heading);
        let palette = theme::palette();
        keep_pointer_focus(div().id(label))
            .w_full()
            .h(px(theme::NAV_HEADING_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_1()
            .rounded(px(theme::CONTROL_RADIUS))
            .text_size(px(theme::PREVIEW_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(palette.muted))
            .cursor_pointer()
            .hover(move |row| {
                row.bg(rgba(palette.nav_selected))
                    .text_color(rgb(palette.ink))
            })
            .tab_index(0)
            .border_1()
            .border_color(gpui::transparent_black())
            .focus(theme::focus_ring)
            .child(label)
            .child(crate::ui::disclosure_chevron(
                ("rail-section-chevron", heading as usize),
                !folded,
                palette.muted,
            ))
            .on_click(cx.listener(move |inbox, _, _, cx| inbox.toggle_fold(heading, cx)))
    }

    /// A mail view row; its count shows only when non-zero or while the view is open.
    fn mail_view_row(
        &self,
        view: MailView,
        icon: &'static str,
        count: usize,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let active = self.mail_page() && self.view == view;
        rail_control(view.label(), icon, view.label())
            .tab_index(0)
            .border_1()
            .focus(theme::focus_ring)
            .when(active, |row| {
                row.bg(rgba(theme::palette().nav_selected))
                    .text_color(rgb(theme::palette().ink))
            })
            .when(count > 0 || active && view.counted(), |row| {
                row.child(count_badge(count))
            })
            .on_click(cx.listener(move |inbox, event, window, cx| {
                inbox.activate_mail_view(view, event, window, cx);
            }))
    }


    pub(crate) fn source_rail(&self, cx: &mut Context<Self>) -> Div {
        let ready = self.preview && self.snapshot.is_some();
        let running =
            self.sync_pending || self.snapshot.as_ref().is_some_and(|state| state.syncing);
        let accounts = self.rail_accounts();
        let counts = self.view_counts;
        let inbox_count = (counts.inbox > 0).then_some(counts.inbox);
        let draft_count = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.draft_count)
            .filter(|&count| count > 0);
        let count = |view: MailView| match view {
            MailView::Attention => counts.attention,
            MailView::Snoozed => counts.snoozed,
            MailView::Handled => counts.handled,
            _ => 0,
        };
        let waiting_due = counts.waiting_due;
        // Settings and workspace pages replace the mail views, so none of them reads as current.
        let current = self.mail_page();
        let mut nav = div()
            .id("source-rail-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_3()
            .pt_2()
            .pb_4();
        if ready {
            let palette = theme::palette();
            let has_account = self
                .snapshot
                .as_ref()
                .is_some_and(|state| !state.accounts.is_empty());
            let compose_enabled = self.setup.is_none();
            let compose_shortcut = current && compose_enabled && has_account;
            let keycap_bg = (palette.primary_ink << 8) | 0x1f;
            let keycap_border = (palette.primary_ink << 8) | 0x36;
            let button_border = (palette.primary_ink << 8) | 0x24;
            let compose_ink = if compose_enabled {
                palette.primary_ink
            } else {
                palette.control_disabled
            };
            nav = nav.child(
                theme::mark_corners(
                    control_base("compose", "")
                        .w_full()
                        .gap_2()
                        .child(theme::icon("compose").text_color(rgb(compose_ink)))
                        .child(div().flex_1().child("New message")),
                    3.,
                    12.,
                )
                .h(px(36.))
                .px_2p5()
                .font_weight(FontWeight::SEMIBOLD)
                .border_1()
                .when(compose_enabled, |button| {
                    button
                        .tab_index(0)
                        .bg(rgb(palette.primary))
                        .text_color(rgb(palette.primary_ink))
                        .border_color(rgba(button_border))
                        .shadow_sm()
                        .hover(|button| button.bg(rgb(palette.primary_hover)))
                        .focus(theme::focus_ring)
                        .on_click(
                            cx.listener(|inbox, _, window, cx| inbox.show_composer(window, cx)),
                        )
                })
                .when(!compose_enabled, |button| {
                    button
                        .cursor_default()
                        .bg(rgb(palette.soft))
                        .text_color(rgb(palette.control_disabled))
                        .border_color(rgb(palette.rule))
                })
                .when(compose_shortcut, |button| {
                    button.child(
                        theme::mark_corners(div(), 2., 6.)
                            .flex_none()
                            .h(px(19.))
                            .min_w(px(19.))
                            .px_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(rgba(keycap_border))
                            .bg(rgba(keycap_bg))
                            .font_family(theme::META_FONT)
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.primary_ink))
                            .child("C"),
                    )
                }),
            );
        }
        nav = nav.child(
            div()
                .mt_4()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(self.rail_section(Heading::Workspace, "Workspace", cx))
                .when(!self.sidebar.folded(Heading::Workspace), |group| {
                    group.children(WorkPage::ALL.into_iter().map(|page| {
                        rail_control(page.icon(), page.icon(), page.label())
                            .when(self.work_page == Some(page), |row| {
                                row.bg(rgba(theme::palette().nav_selected))
                                    .text_color(rgb(theme::palette().ink))
                            })
                            .when(ready, |row| {
                                row.tab_index(0)
                                    .border_1()
                                    .border_color(gpui::transparent_black())
                                    .focus(theme::focus_ring)
                                    .on_click(cx.listener(move |inbox, _, window, cx| {
                                        inbox.open_work_page(page, window, cx)
                                    }))
                            })
                            .when(!ready, |row| row.cursor_default())
                    }))
                }),
        );
        nav = nav.child(
            div()
                .mt_4()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(self.rail_section(Heading::Mail, "Mail", cx))
                .when(!self.sidebar.folded(Heading::Mail), |mail| {
                    mail.when(ready, |mail| {
                        mail.child(self.mail_view_row(
                            MailView::Attention,
                            "star",
                            count(MailView::Attention),
                            cx,
                        ))
                    })
                    .child(
                        rail_control("inbox-view", "inbox", "Inbox")
                            .when_some(inbox_count, |row, count| row.child(count_badge(count)))
                            .when(current && self.view.inbox_tab().is_some(), |row| {
                                row.bg(rgba(theme::palette().nav_selected))
                                    .text_color(rgb(theme::palette().ink))
                            })
                            .when(self.preview, |row| {
                                row.tab_index(0)
                                    .border_1()
                                    .focus(theme::focus_ring)
                                    .on_click(cx.listener(|inbox, _, window, cx| {
                                        if inbox.view.inbox_tab().is_none() {
                                            inbox.switch_view(MailView::Primary, cx);
                                        } else if !inbox.mail_page() {
                                            inbox.close_theme_dialog(cx);
                                            inbox.settings_page = None;
                                            inbox.work_page = None;
                                            inbox.drafts_page = false;
                                            cx.notify();
                                        }
                                        if inbox.composer.is_none() && inbox.setup.is_none() {
                                            inbox.focus.focus(window);
                                        }
                                    }))
                            }),
                    )
                    .when(ready, |mail| {
                        let snoozed = count(MailView::Snoozed);
                        mail.child(
                            rail_control("drafts-outbox", "drafts", "Drafts")
                                .when(self.drafts_visible(), |row| {
                                    row.bg(rgba(theme::palette().nav_selected))
                                        .text_color(rgb(theme::palette().ink))
                                })
                                .when_some(draft_count, |row, count| row.child(count_badge(count)))
                                .tab_index(0)
                                .border_1()
                                .focus(theme::focus_ring)
                                .on_click(cx.listener(|inbox, _, window, cx| {
                                    inbox.show_drafts(window, cx)
                                })),
                        )
                        .when(
                            snoozed > 0 || current && self.view == MailView::Snoozed,
                            |mail| {
                                mail.child(self.mail_view_row(
                                    MailView::Snoozed,
                                    "snooze",
                                    snoozed,
                                    cx,
                                ))
                            },
                        )
                        .child(self.mail_view_row(
                            MailView::Handled,
                            "done",
                            count(MailView::Handled),
                            cx,
                        ))
                        .child(self.mail_view_row(MailView::Done, "archive", 0, cx))
                        .child(self.mail_view_row(MailView::Sent, "sent", 0, cx))
                        .child(self.mail_view_row(MailView::Waiting, "reply", waiting_due, cx))
                        .child(self.mail_view_row(
                            MailView::Cached,
                            "cached",
                            0,
                            cx,
                        ))
                        .children(
                            self.sidebar
                                .inbox
                                .pinned_views
                                .iter()
                                .enumerate()
                                .filter_map(|(index, id)| {
                                    let view = self
                                        .settings_pages
                                        .saved_views
                                        .as_ref()?
                                        .iter()
                                        .find(|v| &v.id == id)?
                                        .clone();
                                    let label = if self.settings.privacy {
                                        format!("Saved view {}", index + 1)
                                    } else {
                                        view.name.clone()
                                    };
                                    let palette = theme::palette();
                                    Some(
                                        keep_pointer_focus(
                                            div().id(gpui::SharedString::from(format!(
                                                "pinned-saved-view-{index}"
                                            ))),
                                        )
                                        .w_full()
                                        .h(px(theme::NAV_HEIGHT))
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .rounded(px(theme::CONTROL_RADIUS))
                                        .border_1()
                                        .border_color(gpui::transparent_black())
                                        .text_size(px(theme::LABEL_SIZE))
                                        .text_color(rgb(palette.nav_ink))
                                        .cursor_pointer()
                                        .hover(|row| row.bg(rgba(theme::palette().nav_selected)))
                                        .tab_index(0)
                                        .focus(theme::focus_ring)
                                        .child(
                                            theme::icon("filter")
                                                .text_color(rgb(palette.muted)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(label),
                                        )
                                        .on_click(cx.listener(move |inbox, _, window, cx| {
                                            inbox.open_saved_view(&view, cx);
                                            if inbox.composer.is_none() && inbox.setup.is_none() {
                                                inbox.focus.focus(window);
                                            }
                                        })),
                                    )
                                }),
                        )
                    })
                }),
        );
        // Keep Accounts inside the main nav flow (Workspace -> Mail -> Accounts)
        // matching the Electron sidebar so it sits naturally below Mail.
        nav = nav.child(
            div()
                .mt_4()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(self.rail_section(Heading::Accounts, "Accounts", cx))
                .when(!self.sidebar.folded(Heading::Accounts), |group| {
                    let all_active = self.account_filter.is_none();
                    group
                        .when(!accounts.is_empty(), |group| {
                            group.child(
                                rail_control("account-all", "accounts", "All accounts")
                                    .relative()
                                    .when(all_active, |row| {
                                        row.text_color(rgb(theme::palette().accent))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .top(px(6.))
                                                    .bottom(px(6.))
                                                    .w(px(2.))
                                                    .rounded_full()
                                                    .bg(rgb(theme::palette().accent)),
                                            )
                                    })
                                    .when(self.preview, |row| {
                                        row.tab_index(0)
                                            .border_1()
                                            .border_color(gpui::transparent_black())
                                            .focus(theme::focus_ring)
                                            .on_click(cx.listener(|inbox, event, window, cx| {
                                                inbox.activate_account_filter(
                                                    None, event, window, cx,
                                                );
                                            }))
                                    }),
                            )
                        })
                        .children(accounts.iter().enumerate().map(|(index, account)| {
                            let label = self.account_label(index, account);
                            let id = account.id.clone();
                            let active = self.account_filter.as_ref() == Some(&account.id);
                            div()
                                .id(("account-filter", index))
                                .relative()
                                .w_full()
                                .min_h(px(theme::nav_height()))
                                .px_2()
                                .flex()
                                .items_center()
                                .gap_2()
                                .rounded(px(theme::CONTROL_RADIUS))
                                .border_1()
                                .border_color(gpui::transparent_black())
                                .text_size(px(theme::LABEL_SIZE))
                                .text_color(rgb(theme::palette().nav_ink))
                                .when(active, |row| {
                                    row.text_color(rgb(theme::palette().accent))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .top(px(6.))
                                                .bottom(px(6.))
                                                .w(px(2.))
                                                .rounded_full()
                                                .bg(rgb(theme::palette().accent)),
                                        )
                                })
                                .when(self.preview, |row| {
                                    row.cursor_pointer()
                                        .hover(|row| row.bg(rgba(theme::palette().nav_selected)))
                                        .tab_index(0)
                                        .focus(theme::focus_ring)
                                        .on_click(cx.listener(move |inbox, event, window, cx| {
                                            inbox.activate_account_filter(
                                                Some(id.clone()),
                                                event,
                                                window,
                                                cx,
                                            );
                                        }))
                                })
                                .child(sender_visual::provider(
                                    account,
                                    self.settings.privacy,
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .w_full()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .overflow_hidden()
                                                .child(label),
                                        )
                                        .when_some(
                                            account.sync_status.as_deref().or(account
                                                .error
                                                .as_ref()
                                                .map(|_| "Sync failed")),
                                            |row, status| {
                                                row.child(
                                                    div()
                                                        .font_family(theme::META_FONT)
                                                        .text_size(px(theme::META_SIZE))
                                                        .text_color(rgb(theme::palette().muted))
                                                        .child(status.to_owned()),
                                                )
                                            },
                                        ),
                                )
                        }))
                        .when(ready, |group| {
                            group.child(
                                rail_control("account-add", "add", "Add account")
                                    .track_focus(&self.account_buttons[0])
                                    .border_1()
                                    .border_color(gpui::transparent_black())
                                    .focus(theme::focus_ring)
                                    .on_click(cx.listener(|inbox, _, window, cx| {
                                        inbox.show_account_form(window, cx)
                                    })),
                            )
                        })
                }),
        );
        div()
            .w(px(theme::SIDEBAR_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(theme::HEADER_HEIGHT))
                    .flex_none()
                    .pt(px(theme::HEADER_TOP_INSET))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .when(
                        cfg!(windows) && !self.sidebar.appearance.window_controls_right,
                        |brand| {
                            #[cfg(windows)]
                            let inset = self.caption_reserved_width();
                            #[cfg(not(windows))]
                            let inset = 0.0_f32;
                            brand.pl(px(inset))
                        },
                    )
                    .when(self.preview, |header| {
                        header.child(
                            icon_control(
                                "sidebar-toggle",
                                "sidebar",
                                "Hide sidebar ([)",
                                &self.rail_focus[1],
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_sidebar(cx))),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .px_1()
                            .flex()
                            .items_center()
                            .when(cfg!(windows), |brand| {
                                brand
                                    .occlude()
                                    .window_control_area(gpui::WindowControlArea::Drag)
                            })
                            .child(theme::brand()),
                    ),
            )
            .child(nav)
            .when_some(self.status.as_ref(), |rail, status| {
                rail.child(
                    div()
                        .flex_none()
                        .px_4()
                        .pb_2()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(theme::palette().muted))
                        .child(status.clone()),
                )
            })
            .when(ready, |rail| {
                let selected = self.account_filter.as_ref().and_then(|filter| {
                    accounts
                        .iter()
                        .position(|account| &account.id == filter)
                        .map(|index| (index, accounts[index]))
                });
                let card_label = selected.map_or_else(
                    || "Accounts".to_owned(),
                    |(index, account)| self.account_label(index, account),
                );
                let card_detail = match accounts.len() {
                    0 => "Connect an account".to_owned(),
                    1 => "1 connected account".to_owned(),
                    count => format!("{count} connected accounts"),
                };
                rail.child(
                    div()
                        .flex_none()
                        .mx_3()
                        .py_1p5()
                        .border_t_1()
                        .border_color(rgb(theme::palette().rule))
                        .child(
                            keep_pointer_focus(div().id("account-card"))
                                .track_focus(&self.rail_focus[2])
                                .w_full()
                                .px_2()
                                .py_1()
                                .flex()
                                .items_center()
                                .gap_2()
                                .rounded(px(theme::CONTROL_RADIUS))
                                .cursor_pointer()
                                .hover(|card| card.bg(rgba(theme::palette().nav_selected)))
                                .border_1()
                                .border_color(gpui::transparent_black())
                                .focus(theme::focus_ring)
                                .on_click(cx.listener(|inbox, _, window, cx| {
                                    inbox.select_settings_section(Section::Accounts, cx);
                                    inbox.work_page = None;
                                    inbox.drafts_page = false;
                                    inbox.confirm_trash = None;
                                    inbox.focus.focus(window);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(theme::ACCOUNT_CARD_AVATAR))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(theme::CONTROL_RADIUS))
                                        .border_1()
                                        .border_color(rgb(theme::palette().rule))
                                        .bg(rgb(theme::palette().raised))
                                        .child(match selected {
                                            Some((_, account)) => sender_visual::provider_sized(
                                                account,
                                                self.settings.privacy,
                                                18.,
                                            )
                                            .into_any_element(),
                                            None if accounts.len() == 1 => {
                                                sender_visual::provider_sized(
                                                    accounts[0],
                                                    self.settings.privacy,
                                                    18.,
                                                )
                                                .into_any_element()
                                            }
                                            None => theme::icon("accounts")
                                                .size(px(16.))
                                                .text_color(rgb(theme::palette().muted))
                                                .into_any_element(),
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_size(px(theme::PREVIEW_SIZE))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(theme::palette().ink))
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .overflow_hidden()
                                                .child(card_label),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme::META_FONT)
                                                .text_size(px(theme::META_SIZE))
                                                .text_color(rgb(theme::palette().muted))
                                                .child(card_detail),
                                        ),
                                ),
                        ),
                )
            })
            .when(ready, |rail| {
                let last_sync = self
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.last_sync);
                let synced = !running && last_sync.is_some();
                let sync_status = if running {
                    "Syncing…".into()
                } else if let Some(last_sync) = last_sync {
                    format!("Synced {}", theme::relative_date(last_sync, now_millis()))
                } else {
                    "Not synced".into()
                };
                rail.child(
                    div()
                        .min_h(px(theme::FOOTER_HEIGHT))
                        .py_2()
                        .flex_none()
                        .px_3()
                        .border_t_1()
                        .border_color(rgb(theme::palette().rule))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(6.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(if synced {
                                    theme::palette().success
                                } else {
                                    theme::palette().muted
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(theme::palette().muted))
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(sync_status),
                        )
                        .child(
                            icon_control(
                                "settings",
                                "settings",
                                if self.settings_page.is_some() {
                                    "Close settings"
                                } else {
                                    "Settings"
                                },
                                &self.rail_focus[0],
                            )
                            .when(self.settings_page.is_some(), |button| {
                                button.bg(rgba(theme::palette().nav_selected))
                            })
                            .on_click(
                                cx.listener(|inbox, _, window, cx| {
                                    inbox.toggle_settings(window, cx)
                                }),
                            ),
                        )
                        .child(
                            icon_control(
                                "sync",
                                "sync",
                                if running { "Syncing…" } else { "Sync" },
                                &self.account_buttons[1],
                            )
                            .on_click(cx.listener(
                                |inbox, _, window, cx| {
                                    inbox.account_buttons[1].focus(window);
                                    inbox.start_sync(cx);
                                },
                            )),
                        ),
                )
            })
    }

}
