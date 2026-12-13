use super::*;
use std::{cmp::Ordering, collections::HashSet};

const BATCH_LIMIT: usize = 200;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Newest,
    Oldest,
    Relevance,
}

pub(super) struct Controls {
    header_focus: [FocusHandle; 3],
    history: Vec<MailView>,
    location: usize,
    query: String,
    search_version: u64,
    matches: Option<HashSet<(String, String)>>,
    error: Option<String>,
    filter_open: bool,
    unread: bool,
    pinned: bool,
    relevance: u8,
    sort: Sort,
    checked: HashSet<(String, String)>,
    batch_trash: bool,
    reader_focus: [FocusHandle; 5],
    more_open: bool,
    history_reader: Option<String>,
}

impl Controls {
    pub fn new(cx: &mut Context<Inbox>) -> Self {
        Self {
            header_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            history: vec![MailView::Primary],
            location: 0,
            query: String::new(),
            search_version: 0,
            matches: None,
            error: None,
            filter_open: false,
            unread: false,
            pinned: false,
            relevance: 0,
            sort: Sort::Newest,
            checked: HashSet::new(),
            batch_trash: false,
            reader_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            more_open: false,
            history_reader: None,
        }
    }

    pub fn clear_checked(&mut self) {
        self.checked.clear();
    }

    pub fn is_checked(&self, mail: &Summary) -> bool {
        self.checked
            .contains(&(mail.id.clone(), mail.account_id.clone()))
    }

    pub fn toggle_checked(&mut self, identity: (String, String)) -> Result<bool, &'static str> {
        toggle_checked_set(&mut self.checked, identity)
    }

    pub fn visit(&mut self, view: MailView) {
        if self.history[self.location] != view {
            self.checked.clear();
            self.history_reader = None;
            self.history.truncate(self.location + 1);
            self.history.push(view);
            self.location += 1;
        }
    }

    pub fn includes(&self, view: MailView, mail: &Summary, now: u64) -> bool {
        let scope = if self.query.is_empty() {
            view.includes(mail, now)
        } else {
            self.matches.as_ref().is_some_and(|matches| {
                matches.contains(&(mail.account_id.clone(), mail.id.clone()))
            })
        };
        scope
            && (!self.unread || mail.unread)
            && (!self.pinned || mail.pinned)
            && (self.relevance == 0 || self.relevance == mail.relevance)
    }

    pub fn compare(&self, a: &Summary, b: &Summary) -> Ordering {
        let date = match self.sort {
            Sort::Newest | Sort::Relevance => b.date.cmp(&a.date),
            Sort::Oldest => a.date.cmp(&b.date),
        };
        if self.sort == Sort::Relevance {
            b.relevance.cmp(&a.relevance).then(date)
        } else {
            date
        }
        .then_with(|| a.id.cmp(&b.id))
    }
}

impl Inbox {
    pub fn reader_heading(
        &self,
        row: usize,
        mail: &Summary,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::Stateful<Div>> {
        let action = if mail.pinned {
            MailAction::Unpin
        } else {
            MailAction::Pin
        };
        let mut buttons = vec![
            toolbar_toggle(
                "reader-pin",
                "star",
                if mail.pinned {
                    "Unpin email"
                } else {
                    "Pin email"
                },
                &self.controls.reader_focus[3],
                mail.pinned,
            )
            .on_click(cx.listener(move |inbox, _, _, cx| inbox.act_on(row, action, cx))),
        ];
        if self.reply_available(false) {
            buttons.push(
                reader_icon(
                    "reader-reply",
                    "reply",
                    "Reply",
                    &self.controls.reader_focus[4],
                )
                .on_click(
                    cx.listener(|inbox, _, window, cx| {
                        inbox.compose_from_reader(false, window, cx)
                    }),
                ),
            );
        }
        buttons
    }

    pub fn reader_reply_actions(&self, cx: &mut Context<Self>) -> Div {
        let reply = self.reply_available(false);
        let forward = self.reply_available(true);
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .when(reply || forward, |actions| actions.pt_2())
            .when(reply, |actions| {
                actions.child(Self::reader_reply_button(
                    "reply-prompt",
                    "Reply".into(),
                    false,
                    cx,
                ))
            })
            .when(forward, |actions| {
                actions.child(
                    Self::reader_reply_button("forward-under-body", "Forward".into(), true, cx)
                        .flex_none(),
                )
            })
    }

    fn reader_reply_button(
        id: &'static str,
        label: String,
        forward: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        toolbar_button(id, "", if forward { "Forward" } else { "Reply" }, true)
            .tab_index(0)
            .h(px(theme::ICON_CELL))
            .px_3()
            .gap_2()
            .text_color(rgb(theme::palette().nav_ink))
            .child(theme::icon(if forward { "forward" } else { "reply" }))
            .child(
                div()
                    .min_w_0()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
            .on_click(cx.listener(move |inbox, _, window, cx| {
                inbox.compose_from_reader(forward, window, cx);
            }))
    }

    pub fn reader_navigation(&self, cx: &mut Context<Self>) -> Div {
        let row = self.open.unwrap_or(0);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                reader_icon(
                    "reader-more",
                    "more",
                    "More email actions",
                    &self.controls.reader_focus[0],
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.controls.more_open = !inbox.controls.more_open;
                    cx.notify();
                })),
            )
            .when(self.controls.more_open, |bar| {
                let mut bar = bar;
                if let Some(mail) = self.selected_mail() {
                    for (id, label, action) in [
                        ("reader-read", "Mark read", MailAction::Read),
                        ("reader-unread", "Mark unread", MailAction::Unread),
                        ("reader-inbox", "Move to Inbox", MailAction::Inbox),
                        ("reader-unsnooze", "Unsnooze", MailAction::Unsnooze),
                    ] {
                        if self.view.allows(mail, action, now_millis()) {
                            bar = bar.child(reader_button(id, label).on_click(cx.listener(
                                move |inbox, _, window, cx| {
                                    inbox.controls.more_open = false;
                                    inbox.controls.reader_focus[0].focus(window);
                                    inbox.act(action, cx);
                                },
                            )));
                        }
                    }
                }
                bar
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .child(
                        toolbar_icon(
                            "reader-prev",
                            "prev",
                            "Previous email",
                            &self.controls.reader_focus[1],
                            row != 0,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.step_reader(-1, cx))),
                    )
                    .child(
                        toolbar_icon(
                            "reader-next",
                            "next",
                            "Next email",
                            &self.controls.reader_focus[2],
                            row + 1 < self.rows.len(),
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.step_reader(1, cx))),
                    ),
            )
    }

    fn step_reader(&mut self, direction: isize, cx: &mut Context<Self>) {
        if let Some(row) = self.open.and_then(|row| row.checked_add_signed(direction))
            && row < self.rows.len()
        {
            self.selected = row;
            self.open_row(row, cx);
            self.reveal_mail_row(row, ScrollStrategy::Center);
        }
    }
    fn visible_batch(&self) -> impl Iterator<Item = &Summary> {
        self.snapshot
            .iter()
            .flat_map(|snapshot| self.rows.iter().map(|&row| &snapshot.messages[row]))
    }

    pub fn checkbox(&self, row: usize, mail: &Summary, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let identity = (mail.id.clone(), mail.account_id.clone());
        let checked = self.controls.checked.contains(&identity);
        let palette = theme::palette();
        div()
            .id(("select-message", row))
            .tab_index(0)
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(theme::CONTROL_RADIUS))
            .cursor_pointer()
            .focus(theme::focus_ring)
            .child(
                div()
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .rounded(px(4.))
                    .when(checked, |box_control| {
                        box_control
                            .bg(rgb(palette.accent))
                            .border_color(rgb(palette.accent))
                            .child(
                                theme::icon("check")
                                    .size(px(13.))
                                    .text_color(rgb(palette.primary_ink)),
                            )
                    })
                    .when(!checked, |box_control| {
                        box_control
                            .bg(rgb(palette.pane))
                            .border_color(rgb(palette.control_border))
                    }),
            )
            .on_click(cx.listener(move |inbox, _, _, cx| {
                cx.stop_propagation();
                inbox.toggle_checked(identity.clone(), cx);
            }))
    }

    pub fn toggle_checked(&mut self, identity: (String, String), cx: &mut Context<Self>) {
        if !self.preview || self.action_pending {
            return;
        }
        if let Err(message) = self.controls.toggle_checked(identity) {
            self.status = Some(message.into());
        }
        cx.notify();
    }

    pub fn toggle_selected_checked(&mut self, cx: &mut Context<Self>) {
        let Some(mail) = self.selected_mail() else {
            return;
        };
        let identity = (mail.id.clone(), mail.account_id.clone());
        self.toggle_checked(identity, cx);
    }

    pub fn batch_bar(&self, show_single_actions: bool, cx: &mut Context<Self>) -> Div {
        let count = self.controls.checked.len();
        let all = count > 0
            && self.visible_batch().take(BATCH_LIMIT).all(|mail| {
                self.controls
                    .checked
                    .contains(&(mail.id.clone(), mail.account_id.clone()))
            });
        let can_select = !self.rows.is_empty() && !self.action_pending;
        let mut bar = div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .gap_2()
            .min_h(px(theme::LIST_TOOLBAR_HEIGHT))
            .px(px(theme::row_inset()))
            .py_1p5()
            .border_b_1()
            .border_color(rgb(theme::palette().rule))
            .child(
                control_base("bulk-select-all", "")
                    .pl_0()
                    .gap_2()
                    .child({
                        let palette = theme::palette();
                        div()
                            .size(px(18.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .rounded(px(4.))
                            .when(all, |box_control| {
                                box_control
                                    .bg(rgb(palette.accent))
                                    .border_color(rgb(palette.accent))
                                    .child(
                                        theme::icon("check")
                                            .size(px(13.))
                                            .text_color(rgb(palette.primary_ink)),
                                    )
                            })
                            .when(!all, |box_control| {
                                box_control
                                    .bg(rgb(palette.pane))
                                    .border_color(rgb(palette.control_border))
                            })
                    })
                    .child("Select all")
                    .when(!can_select, |button| {
                        button
                            .cursor_default()
                            .text_color(rgb(theme::palette().control_disabled))
                    })
                    .when(can_select, |button| {
                        button
                            .tab_index(0)
                            .border_1()
                            .focus(theme::focus_ring)
                            .hover(|button| button.bg(theme::hover()))
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                if inbox.action_pending {
                                    return;
                                }
                                let visible = inbox
                                    .visible_batch()
                                    .take(BATCH_LIMIT + 1)
                                    .map(|mail| (mail.id.clone(), mail.account_id.clone()))
                                    .collect::<Vec<_>>();
                                if visible
                                    .iter()
                                    .take(BATCH_LIMIT)
                                    .all(|id| inbox.controls.checked.contains(id))
                                {
                                    inbox.controls.checked.clear();
                                } else {
                                    inbox.controls.checked =
                                        visible.iter().take(BATCH_LIMIT).cloned().collect();
                                    if visible.len() > BATCH_LIMIT {
                                        inbox.status =
                                            Some("Selection limited to 200 messages.".into());
                                    }
                                }
                                cx.notify();
                            }))
                    }),
            );
        if count == 0 && show_single_actions && self.selected_mail().is_some() {
            return bar.child(self.mail_controls(false, cx));
        }
        let mut actions = div().flex().items_center().gap_1();
        for (id, icon, label, action) in [
            ("batch-done", "done", "Done", MailAction::Archive),
            ("batch-read", "read", "Mark read", MailAction::Read),
            (
                "batch-snooze",
                "snooze",
                "Snooze",
                MailAction::Snooze {
                    until: now_millis() + 3_600_000,
                },
            ),
            ("batch-trash", "trash", "Move to Trash", MailAction::Trash),
        ] {
            let enabled = count > 0
                && !self.action_pending
                && self.visible_batch().any(|mail| {
                    self.controls
                        .checked
                        .contains(&(mail.id.clone(), mail.account_id.clone()))
                        && self.view.allows(mail, action, now_millis())
                });
            let button = control_base(id, "")
                .size(px(theme::ICON_CELL))
                .p_0()
                .justify_center()
                .child(theme::icon(icon).text_color(rgb(if enabled {
                    theme::palette().nav_ink
                } else {
                    theme::palette().control_disabled
                })))
                .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into());
            actions = actions.child(if enabled {
                button
                    .tab_index(0)
                    .border_1()
                    .focus(theme::focus_ring)
                    .hover(|button| button.bg(theme::hover()))
                    .on_click(cx.listener(move |inbox, _, window, cx| {
                        if matches!(action, MailAction::Trash) {
                            if inbox.action_pending {
                                return;
                            }
                            inbox.controls.batch_trash = true;
                            inbox.mail_control_focus[5].focus(window);
                            cx.notify();
                        } else {
                            inbox.act_checked(action, cx);
                        }
                    }))
            } else {
                button.cursor_default()
            });
        }
        bar = bar.child(actions);
        if show_single_actions
            && self.undo.is_some()
            && !self.action_pending
            && !self.sync_pending
            && !self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.syncing)
        {
            bar = bar.child(self.undo_control(false, cx));
        }
        if count > 0 {
            bar = bar.child(
                div()
                    .font_family(theme::META_FONT)
                    .text_size(px(theme::META_SIZE))
                    .text_color(rgb(theme::palette().muted))
                    .child(format!("{count} selected")),
            );
        }
        bar
    }

    pub fn batch_trash(&self) -> bool {
        self.controls.batch_trash
    }

    pub fn clear_batch_trash(&mut self) {
        self.controls.batch_trash = false;
    }

    pub fn act_checked(&mut self, action: MailAction, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        if self.action_pending || self.sync_pending || snapshot.syncing {
            return;
        }
        let items = self
            .visible_batch()
            .filter_map(|mail| {
                let identity = (mail.id.clone(), mail.account_id.clone());
                (self.controls.checked.contains(&identity)
                    && self.view.allows(mail, action, now_millis()))
                .then_some(identity)
            })
            .collect::<Vec<_>>();
        if items.is_empty() {
            return;
        }
        let api = self.api.clone();
        let csrf = snapshot.csrf.clone();
        let count = items.len();
        self.action_pending = true;
        let work = cx
            .background_executor()
            .spawn(async move { api.batch(&csrf, &items, action) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.action_pending = false;
                inbox.controls.checked.clear();
                inbox.status = Some(match result {
                    Ok(done) if done == count => format!("{done} messages updated."),
                    Ok(done) => format!(
                        "{done} of {count} updates confirmed. Check refreshed mail before retrying."
                    ),
                    Err(_) => {
                        "Batch update not confirmed. Check refreshed mail before retrying.".into()
                    }
                });
                inbox.refresh(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn apply_controls(&mut self, cx: &mut Context<Self>) {
        let (selected, opened) = self.row_identities();
        self.rebuild_rows(selected, opened, cx);
        self.reveal_mail_row(self.selected, ScrollStrategy::Center);
        cx.notify();
    }

    /// Drops search and the Unread, Pinned and relevance filters so the view lists every email.
    pub fn show_all_mail(&mut self, cx: &mut Context<Self>) {
        self.controls.unread = false;
        self.controls.pinned = false;
        self.controls.relevance = 0;
        if self.controls.query.is_empty() {
            self.apply_controls(cx);
        } else {
            self.search_input
                .update(cx, |input, cx| input.set_text(String::new(), cx));
            self.search(String::new(), cx);
        }
    }

    pub fn search(&mut self, query: String, cx: &mut Context<Self>) {
        if self.controls.query == query {
            return;
        }
        self.controls.query = query.clone();
        self.controls.checked.clear();
        self.controls.error = None;
        self.controls.matches = None;
        self.apply_controls(cx);
        self.refresh_search(cx);
    }

    pub fn apply_saved_view_controls(
        &mut self,
        def: &emc2_gpui_prototype::mail::SavedViewDefinition,
        cx: &mut Context<Self>,
    ) {
        let query = def.query.trim().to_owned();
        self.controls.query = query.clone();
        self.search_input
            .update(cx, |input, cx| input.set_text(query, cx));
        self.controls.matches = None;
        self.controls.error = None;
        self.controls.checked.clear();
        self.controls.pinned = false;
        self.controls.unread = def.read_filter == "unread";
        self.controls.relevance = match def.relevance_filter.as_str() {
            "high" | "3" => 3,
            "medium" | "2" => 2,
            "low" | "1" => 1,
            _ => 0,
        };
        self.controls.sort = match def.sort.as_str() {
            "oldest" => Sort::Oldest,
            "relevance" => Sort::Relevance,
            _ => Sort::Newest,
        };
        self.refresh_search(cx);
    }

    pub fn refresh_search(&mut self, cx: &mut Context<Self>) {
        self.controls.search_version += 1;
        let version = self.controls.search_version;
        let query = self.controls.query.clone();
        if query.is_empty() {
            return;
        }
        let api = self.api.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(Duration::from_millis(200)).await;
            if !this
                .update(cx, |inbox, _| inbox.controls.search_version == version)
                .unwrap_or(false)
            {
                return;
            }
            let result = executor.spawn(async move { api.search(&query) }).await;
            this.update(cx, |inbox, cx| {
                if inbox.controls.search_version != version {
                    return;
                }
                match result {
                    Ok(matches) => {
                        inbox.controls.error = None;
                        inbox.controls.matches = Some(matches);
                    }
                    Err(_) => {
                        inbox.controls.error =
                            Some("Search unavailable. Check the search terms and try again.".into())
                    }
                }
                inbox.apply_controls(cx);
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn navigate_to_folder(
        &mut self,
        view: MailView,
        pinned: bool,
        cx: &mut Context<Self>,
    ) {
        self.search_input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        self.search(String::new(), cx);
        self.controls.pinned = pinned;
        self.switch_view(view, cx);
    }

    pub(crate) fn move_view_history(&mut self, direction: isize, window: &mut Window, cx: &mut Context<Self>) {
        if direction == -1
            && let Some(row) = self.open
        {
            self.controls.history_reader = self.snapshot.as_ref().and_then(|snapshot| {
                self.rows
                    .get(row)
                    .map(|&index| snapshot.messages[index].id.clone())
            });
            self.close_reader();
            self.reveal_mail_row(self.selected, ScrollStrategy::Center);
            self.focus.focus(window);
            cx.notify();
            return;
        }
        if direction == 1
            && self.open.is_none()
            && let Some(id) = self.controls.history_reader.take()
        {
            let row = self.visible_batch().position(|mail| mail.id == id);
            if let Some(row) = row {
                self.selected = row;
                self.open_row(row, cx);
                self.reveal_mail_row(row, ScrollStrategy::Center);
                self.focus.focus(window);
                return;
            }
        }
        let Some(next) = self.controls.location.checked_add_signed(direction) else {
            return;
        };
        let Some(&view) = self.controls.history.get(next) else {
            return;
        };
        self.controls.location = next;
        self.controls.checked.clear();
        self.search_input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        self.search(String::new(), cx);
        self.display_view(view, cx);
        self.focus.focus(window);
    }

    pub fn search_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let focus = self.search_input.read(cx).focus.clone();
        let key = &event.keystroke;
        if focus.is_focused(window) {
            if key.key == "escape"
                || key.key == "enter" && !self.search_input.read(cx).field.is_composing()
            {
                if key.key == "escape" {
                    self.search_input
                        .update(cx, |input, cx| input.set_text(String::new(), cx));
                }
                self.focus.focus(window);
                cx.stop_propagation();
            }
            return true;
        }
        let sequence_pending = self
            .pending_sequence
            .as_ref()
            .is_some_and(|(_, started)| {
                now_millis().saturating_sub(*started) <= SEQUENCE_TIMEOUT_MS
            });
        if self.composer.is_none()
            && !sequence_pending
            && self.interaction.matches_shortcut(
                &emc2_gpui_prototype::interaction::Shortcut::from_keystroke(
                    &key.key,
                    key.key_char.as_deref(),
                    key.modifiers.control,
                    key.modifiers.platform,
                    key.modifiers.alt,
                    key.modifiers.shift,
                ),
                emc2_gpui_prototype::interaction::InteractionAction::Search,
                None,
                cfg!(target_os = "macos"),
            )
        {
            focus.focus(window);
            cx.stop_propagation();
            return true;
        }
        if self.controls.filter_open && key.key == "escape" {
            self.controls.filter_open = false;
            self.controls.header_focus[2].focus(window);
            cx.notify();
            cx.stop_propagation();
            return true;
        }
        false
    }

    pub fn header_controls(
        &self,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, gpui::AnyElement, Vec<gpui::AnyElement>) {
        let controls = &self.controls;
        let back = self.open.is_some() || controls.location > 0;
        let forward = (self.open.is_none() && controls.history_reader.is_some())
            || controls.location + 1 < controls.history.len();
        let filter = controls.filter_open
            || controls.unread
            || controls.pinned
            || controls.relevance > 0
            || controls.sort != Sort::Newest;
        let title = div()
            .max_w(px(theme::HEADER_TITLE_WIDTH))
            .flex_none()
            .whitespace_nowrap()
            .text_ellipsis()
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.page_title())
            .into_any_element();
        let mut search = div()
            .flex_basis(px(theme::HEADER_SEARCH_WIDTH))
            .min_w(px(180.));
        // Search narrows to its minimum before the title side gives up space.
        search.style().flex_shrink = Some(1000.);
        let search = search.child(self.search_input.clone()).into_any_element();
        let trailing = vec![
            theme::toolbar_group()
                .child(self.commands_button(cx))
                .child(
                    toolbar_toggle(
                        "mail-filter",
                        "filter",
                        "Filters and sort",
                        &controls.header_focus[2],
                        filter,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.controls.filter_open = !inbox.controls.filter_open;
                        cx.notify();
                    })),
                )
                .into_any_element(),
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .when(cfg!(windows), |space| {
                    space
                        .occlude()
                        .window_control_area(gpui::WindowControlArea::Drag)
                })
                .into_any_element(),
            theme::toolbar_group()
                .child(
                    toolbar_icon(
                        "navigation-back",
                        "back",
                        "Back",
                        &controls.header_focus[0],
                        back,
                    )
                    .on_click(
                        cx.listener(|inbox, _, window, cx| inbox.move_view_history(-1, window, cx)),
                    ),
                )
                .child(
                    toolbar_icon(
                        "navigation-forward",
                        "forward",
                        "Forward",
                        &controls.header_focus[1],
                        forward,
                    )
                    .on_click(
                        cx.listener(|inbox, _, window, cx| inbox.move_view_history(1, window, cx)),
                    ),
                )
                .into_any_element(),
        ];
        (title, search, trailing)
    }

    pub fn search_feedback(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mut rows = Vec::new();
        if let Some(error) = self.controls.error.as_ref() {
            rows.push(
                div()
                    .px_4()
                    .py_2()
                    .text_color(rgb(theme::palette().muted))
                    .child(error.clone()),
            );
        } else if !self.controls.query.is_empty() && self.controls.matches.is_none() {
            rows.push(
                div()
                    .px_4()
                    .py_2()
                    .text_color(rgb(theme::palette().muted))
                    .child("Searching…"),
            );
        }
        if self.controls.filter_open {
            rows.push(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(theme::palette().rule))
                    .child(
                        filter_button(
                            "unread-filter",
                            if self.controls.unread {
                                "Unread"
                            } else {
                                "All mail"
                            },
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.controls.unread = !inbox.controls.unread;
                            inbox.apply_controls(cx);
                        })),
                    )
                    .child(
                        filter_button(
                            "relevance-filter",
                            match self.controls.relevance {
                                1 => "Low relevance",
                                2 => "Medium relevance",
                                3 => "High relevance",
                                _ => "All relevance",
                            },
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.controls.relevance = (inbox.controls.relevance + 1) % 4;
                            inbox.apply_controls(cx);
                        })),
                    )
                    .child(
                        filter_button(
                            "sort-filter",
                            match self.controls.sort {
                                Sort::Newest => "Newest",
                                Sort::Oldest => "Oldest",
                                Sort::Relevance => "Relevance",
                            },
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.controls.sort = match inbox.controls.sort {
                                Sort::Newest => Sort::Oldest,
                                Sort::Oldest => Sort::Relevance,
                                Sort::Relevance => Sort::Newest,
                            };
                            inbox.apply_controls(cx);
                        })),
                    )
                    .child(
                        filter_button(
                            "pinned-filter",
                            if self.controls.pinned {
                                "Pinned only"
                            } else {
                                "Include unpinned"
                            },
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| {
                            inbox.controls.pinned = !inbox.controls.pinned;
                            inbox.apply_controls(cx);
                        })),
                    )
                    .child(
                        filter_button("reset-mail-filters", "Reset filters and sort").on_click(
                            cx.listener(|inbox, _, _, cx| {
                                inbox.controls.unread = false;
                                inbox.controls.pinned = false;
                                inbox.controls.relevance = 0;
                                inbox.controls.sort = Sort::Newest;
                                inbox.apply_controls(cx);
                            }),
                        ),
                    ),
            );
        }
        rows
    }
}

pub(super) fn show_row_checkbox(preview: bool, hovered: bool, checked: bool) -> bool {
    preview && (hovered || checked)
}

fn toggle_checked_set(
    checked: &mut HashSet<(String, String)>,
    identity: (String, String),
) -> Result<bool, &'static str> {
    if checked.remove(&identity) {
        Ok(false)
    } else if checked.len() == BATCH_LIMIT {
        Err("Selection limited to 200 messages.")
    } else {
        checked.insert(identity);
        Ok(true)
    }
}

fn reader_button(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    toolbar_button(id, label, label, true)
        .tab_index(0)
        .text_color(rgb(theme::palette().nav_ink))
}

fn filter_button(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    control(id, label).tab_index(0).focus(theme::focus_ring)
}

#[cfg(test)]
mod tests {
    use super::{BATCH_LIMIT, show_row_checkbox, toggle_checked_set};
    use std::collections::HashSet;

    #[test]
    fn row_checkbox_appears_only_on_hover_or_when_checked() {
        assert!(!show_row_checkbox(true, false, false));
        assert!(show_row_checkbox(true, true, false));
        assert!(show_row_checkbox(true, false, true));
        assert!(show_row_checkbox(true, true, true));
        assert!(!show_row_checkbox(false, true, true));
    }

    #[test]
    fn toggle_checked_set_toggles_and_enforces_batch_limit() {
        let mut checked = HashSet::new();
        let id = ("m1".to_string(), "a1".to_string());
        assert_eq!(toggle_checked_set(&mut checked, id.clone()), Ok(true));
        assert!(checked.contains(&id));
        assert_eq!(toggle_checked_set(&mut checked, id.clone()), Ok(false));
        assert!(!checked.contains(&id));

        for i in 0..BATCH_LIMIT {
            assert_eq!(
                toggle_checked_set(&mut checked, (format!("m{i}"), "a1".to_string())),
                Ok(true)
            );
        }
        assert!(toggle_checked_set(&mut checked, ("overflow".to_string(), "a1".to_string())).is_err());
    }
}
