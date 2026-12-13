//! Native Today, Calendar, Projects, Agent review and Contacts pages.

use std::cmp::Reverse;

use emc2_gpui_prototype::{
    mail::MailView,
    mail_date,
    preview::preview_text,
    workspace::{
        self, CalendarEvent, Commitment, ContactList, Entry, EntryKind, Project, Proposal, Snooze,
        Status, TodayTab, WorkPage, Workspace,
    },
};
use gpui::{
    Context, Div, ElementId, FontWeight, SharedString, Stateful, Window, div, prelude::*, px, rgb,
    rgba,
};
use time::Date;

use crate::{
    Inbox, now_millis, theme,
    ui::{
        ActionKind, card, compact_button, feedback_banner, icon_button, keep_pointer_focus,
        segment_tab as tab, segmented_group as tabs, text_button, text_line,
    },
};

const HIDDEN: &str = "••••••••";
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const CELL_ENTRIES: usize = 3;

/// One service response a page shows; the last good data stays up while it refreshes.
pub(crate) struct Feed<T> {
    data: Option<T>,
    failed: bool,
    pending: bool,
}

impl<T> Default for Feed<T> {
    fn default() -> Self {
        Self {
            data: None,
            failed: false,
            pending: false,
        }
    }
}

impl<T> Feed<T> {
    fn finish<E>(&mut self, result: Result<T, E>) {
        self.pending = false;
        match result {
            Ok(data) => {
                self.data = Some(data);
                self.failed = false;
            }
            Err(_) => self.failed = true,
        }
    }
}

pub(crate) struct WorkState {
    workspace: Feed<Workspace>,
    contacts: Feed<ContactList>,
    events: Feed<Vec<CalendarEvent>>,
    month: Date,
    day: Date,
    today_tab: TodayTab,
    agent_history: bool,
    recent_contacts: bool,
    project: Option<String>,
    proposal_pending: Option<String>,
    proposal_error: Option<String>,
}

impl WorkState {
    pub(crate) fn new(now: u64) -> Self {
        let today = mail_date::day(now);
        Self {
            workspace: Feed::default(),
            contacts: Feed::default(),
            events: Feed::default(),
            month: workspace::first_of_month(today),
            day: today,
            today_tab: TodayTab::Open,
            agent_history: false,
            recent_contacts: false,
            project: None,
            proposal_pending: None,
            proposal_error: None,
        }
    }
}

fn status_color(status: Status) -> u32 {
    let palette = theme::palette();
    match status {
        Status::NeedsReply => palette.accent,
        Status::NeedsWork => palette.warning,
        Status::Waiting => palette.muted,
        Status::Done => palette.success,
        Status::Cancelled => palette.control_border,
    }
}

fn entry_color(kind: EntryKind) -> u32 {
    let palette = theme::palette();
    match kind {
        EntryKind::Event => palette.accent,
        EntryKind::Deadline => palette.warning,
        EntryKind::FollowUp => palette.primary,
        EntryKind::Snoozed => palette.muted,
    }
}

fn dot(color: u32, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(rgb(color))
}

fn section(title: impl Into<SharedString>, count: usize, rows: Vec<gpui::AnyElement>) -> Div {
    let palette = theme::palette();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .text_size(px(theme::PREVIEW_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.muted))
                .child(title.into())
                .child(
                    div()
                        .font_family(theme::META_FONT)
                        .text_size(px(theme::META_SIZE))
                        .font_weight(FontWeight::NORMAL)
                        .child(count.to_string()),
                ),
        )
        .child(card(rows))
}

fn empty(icon: &'static str, title: &'static str, body: &'static str) -> Div {
    let palette = theme::palette();
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .py_6()
        .gap_2()
        .child(
            div()
                .size(px(40.))
                .mb_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgb(palette.selected))
                .text_color(rgb(palette.muted))
                .child(theme::icon(icon)),
        )
        .child(
            div()
                .text_size(px(theme::BODY_SIZE + 1.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.ink))
                .child(title),
        )
        .child(
            div()
                .max_w(px(360.))
                .text_center()
                .text_size(px(theme::LABEL_SIZE))
                .text_color(rgb(palette.muted))
                .child(body),
        )
}

fn notice(text: &'static str) -> Div {
    let palette = theme::palette();
    div()
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(theme::CONTROL_RADIUS))
        .bg(rgb(palette.selected))
        .text_size(px(theme::PREVIEW_SIZE))
        .text_color(rgb(palette.muted))
        .child(theme::icon("info"))
        .child(text)
}

/// A list row: leading mark, a title over a meta line, and a chevron when it opens an email.
fn item_row(
    id: ElementId,
    mark: impl IntoElement,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    trailing: Option<SharedString>,
    opens: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id))
        .min_h(px(54.))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .gap_3()
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    text_line(title, theme::LABEL_SIZE, palette.ink)
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(text_line(meta, theme::PREVIEW_SIZE, palette.muted)),
        )
        .when_some(trailing, |row, text| {
            row.child(
                div()
                    .flex_none()
                    .font_family(theme::META_FONT)
                    .text_size(px(theme::META_SIZE))
                    .text_color(rgb(palette.muted))
                    .child(text),
            )
        })
        .when(opens, |row| {
            row.cursor_pointer()
                .tab_index(0)
                .border_1()
                .focus(theme::focus_ring)
                .hover(|row| row.bg(rgb(palette.selected)))
                .child(theme::icon("chevron-right").text_color(rgb(palette.muted)))
        })
}

fn weekday_date(day: Date) -> String {
    format!("{}, {}", day.weekday(), mail_date::month_day(day))
}

impl Inbox {
    pub(crate) fn open_work_page(
        &mut self,
        page: WorkPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_theme_dialog(cx);
        self.settings_page = None;
        self.drafts_page = false;
        self.work_page = Some(page);
        self.confirm_trash = None;
        self.load_work(page, cx);
        if self.composer.is_none() && self.setup.is_none() {
            self.focus.focus(window);
        }
        cx.notify();
    }

    pub(crate) fn close_work_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.work_page = None;
        self.focus.focus(window);
        cx.notify();
    }

    pub(crate) fn load_work_if_needed(&mut self, page: WorkPage, cx: &mut Context<Self>) {
        if self.work.workspace.data.is_none()
            && !self.work.workspace.pending
            && !self.work.workspace.failed
        {
            self.load_work(page, cx);
        }
    }

    fn load_work(&mut self, page: WorkPage, cx: &mut Context<Self>) {
        match page {
            WorkPage::Contacts => self.load_contacts(cx),
            WorkPage::Calendar => {
                self.load_workspace(cx);
                self.load_events(cx);
            }
            _ => self.load_workspace(cx),
        }
    }

    fn load_workspace(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.work.workspace.pending, true) {
            return;
        }
        let api = self.api.clone();
        let load = cx
            .background_executor()
            .spawn(async move { api.workspace() });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |inbox, cx| {
                inbox.work.workspace.finish(result);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_contacts(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.work.contacts.pending, true) {
            return;
        }
        let api = self.api.clone();
        let load = cx
            .background_executor()
            .spawn(async move { api.contacts() });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |inbox, cx| {
                inbox.work.contacts.finish(result);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn load_events(&mut self, cx: &mut Context<Self>) {
        let month = self.work.month;
        let ranges = [-1, 0, 1].map(|by| {
            workspace::month_range(workspace::shift_month(month, by), mail_date::local_midnight)
        });
        self.work.events.pending = true;
        let api = self.api.clone();
        let load = cx.background_executor().spawn(async move {
            let feeds = ranges
                .iter()
                .map(|(from, to)| api.calendar(from, to))
                .collect::<emc2_gpui_prototype::mail::Result<Vec<_>>>()?;
            emc2_gpui_prototype::mail::Result::Ok(workspace::merge_feeds(feeds))
        });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            this.update(cx, |inbox, cx| {
                // A later month's request owns the feed once the user has moved on.
                if inbox.work.month == month {
                    inbox.work.events.finish(result);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn show_month(&mut self, month: Date, cx: &mut Context<Self>) {
        let today = mail_date::day(now_millis());
        self.work.month = month;
        self.work.day = if workspace::first_of_month(today) == month {
            today
        } else {
            month
        };
        self.work.events.data = None;
        self.load_events(cx);
        cx.notify();
    }

    /// Leaves the workspace page for the email an item came from.
    fn open_source_mail(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let row_for = |inbox: &Self| {
            let snapshot = inbox.snapshot.as_ref()?;
            inbox
                .rows
                .iter()
                .position(|&index| snapshot.messages[index].id == id)
        };
        self.work_page = None;
        let mut row = row_for(self);
        if row.is_none() {
            self.show_all_mail(cx);
            self.set_account_filter(None, cx);
            self.switch_view(MailView::Cached, cx);
            row = row_for(self);
        }
        match row {
            Some(row) => self.open_row(row, cx),
            None => self.status = Some("That email is no longer stored on this computer.".into()),
        }
        if self.composer.is_none() && self.setup.is_none() {
            self.focus.focus(window);
        }
        cx.notify();
    }

    fn in_work_scope(&self, account_id: &str) -> bool {
        self.account_filter
            .as_ref()
            .is_none_or(|id| id == account_id)
    }

    fn account_name(&self, id: &str) -> Option<String> {
        self.rail_accounts()
            .into_iter()
            .enumerate()
            .find(|(_, account)| account.id == id)
            .map(|(index, account)| self.account_label(index, account))
    }

    /// Privacy numbers projects in list order, as Electron does.
    fn project_name(&self, index: usize, project: &Project) -> String {
        if self.settings.privacy {
            format!("Project {}", index + 1)
        } else {
            project.name.clone()
        }
    }

    fn private(&self, text: &str) -> String {
        if self.settings.privacy {
            HIDDEN.to_owned()
        } else {
            text.to_owned()
        }
    }

    pub(crate) fn work_view(&self, page: WorkPage, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let (actions, body) = match page {
            WorkPage::Today => (self.today_tabs(cx), self.today_body(cx)),
            WorkPage::Calendar => (self.calendar_nav(cx), self.calendar_body(cx)),
            WorkPage::Projects => (div(), self.projects_body(cx)),
            WorkPage::Agents => (self.agent_tabs(cx), self.agents_body(cx)),
            WorkPage::Contacts => (self.contact_tabs(cx), self.contacts_body(cx)),
        };
        let pending = match page {
            WorkPage::Contacts => self.work.contacts.pending,
            WorkPage::Calendar => self.work.workspace.pending || self.work.events.pending,
            _ => self.work.workspace.pending,
        };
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
                            .child(page.label()),
                    )
                    .child(text_line(
                        page.description(),
                        theme::LABEL_SIZE,
                        palette.muted,
                    )),
            )
            .child(actions)
            .child(
                icon_button(
                    "work-refresh",
                    "sync",
                    if pending { "Refreshing…" } else { "Refresh" },
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.load_work(page, cx);
                    cx.notify();
                })),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(div().flex_1().min_h_0().flex().child(body))
    }

    /// The scrolling column most pages use; Calendar and Projects lay out their own panes.
    fn work_column(id: &'static str, content: impl IntoElement) -> Div {
        div().size_full().child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .px_6()
                .py_5()
                .child(
                    div().w_full().flex().justify_center().child(
                        div()
                            .w_full()
                            .max_w(px(theme::SETTINGS_MEASURE + 120.))
                            .flex()
                            .flex_col()
                            .gap_5()
                            .child(content),
                    ),
                ),
        )
    }

    /// Full-pane centered container for empty, loading, and unavailable work page states.
    fn work_empty(id: &'static str, content: impl IntoElement) -> Div {
        div().size_full().child(
            div()
                .id(id)
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .px_6()
                .pb_10()
                .child(content),
        )
    }

    /// Loading and failure states for a page whose data has not arrived yet.
    fn unavailable<T>(feed: &Feed<T>, icon: &'static str, failed: &'static str) -> Option<Div> {
        if feed.data.is_some() {
            None
        } else if feed.failed {
            Some(empty(
                icon,
                failed,
                "The mail service did not answer. Refresh to try again.",
            ))
        } else {
            Some(
                div()
                    .py_16()
                    .flex()
                    .justify_center()
                    .text_size(px(theme::LABEL_SIZE))
                    .text_color(rgb(theme::palette().muted))
                    .child("Loading…"),
            )
        }
    }

    fn commitments(&self) -> Vec<&Commitment> {
        self.work
            .workspace
            .data
            .iter()
            .flat_map(|workspace| &workspace.commitments)
            .filter(|item| self.in_work_scope(&item.account_id))
            .collect()
    }

    fn today_tabs(&self, cx: &mut Context<Self>) -> Div {
        let items = self.commitments();
        let loaded = self.work.workspace.data.is_some();
        tabs(TodayTab::ALL.into_iter().map(|item| {
            let id = match item {
                TodayTab::Open => "today-open",
                TodayTab::Waiting => "today-waiting",
                TodayTab::Completed => "today-completed",
            };
            let count = items.iter().filter(|work| item.includes(work)).count();
            tab(
                id,
                item.label(),
                loaded.then_some(count),
                self.work.today_tab == item,
            )
            .on_click(cx.listener(move |inbox, _, _, cx| {
                inbox.work.today_tab = item;
                cx.notify();
            }))
        }))
    }

    fn work_meta(&self, item: &Commitment, now: u64) -> String {
        let mut parts = vec![item.status.label().to_owned()];
        if self.account_filter.is_none()
            && let Some(name) = self.account_name(&item.account_id)
        {
            parts.push(name);
        }
        if let Some(day) = item.deadline() {
            parts.push(format!("Due {}", mail_date::month_day(day)));
        }
        if let Some(at) = item.follow_up_at.filter(|_| item.open()) {
            parts.push(if at <= now {
                "Follow up now".to_owned()
            } else {
                format!("Follow up {}", mail_date::full_date(at))
            });
        }
        if item.source_unavailable {
            parts.push("Email no longer stored".to_owned());
        }
        parts.join(" · ")
    }

    fn work_row(&self, item: &Commitment, now: u64, cx: &mut Context<Self>) -> gpui::AnyElement {
        let source = (!item.source_unavailable).then(|| item.source_mail_id.clone());
        let mark = if item.due(now) {
            dot(theme::palette().danger, 8.)
        } else {
            dot(status_color(item.status), 8.)
        };
        item_row(
            ElementId::Name(format!("work-{}", item.id).into()),
            mark,
            self.private(&item.text),
            self.work_meta(item, now),
            None,
            source.is_some(),
        )
        .when_some(source, |row, id| {
            row.on_click(
                cx.listener(move |inbox, _, window, cx| inbox.open_source_mail(&id, window, cx)),
            )
        })
        .into_any_element()
    }

    fn today_body(&self, cx: &mut Context<Self>) -> Div {
        if let Some(state) =
            Self::unavailable(&self.work.workspace, "today", "Today could not load.")
        {
            return Self::work_empty("today-body", state);
        }
        let now = now_millis();
        let tab = self.work.today_tab;
        let mut items: Vec<_> = self
            .commitments()
            .into_iter()
            .filter(|item| tab.includes(item))
            .collect();
        workspace::sort_work(&mut items, now);
        if items.is_empty() {
            return Self::work_empty(
                "today-body",
                empty(
                    "today",
                    "No work in this view.",
                    "Track work from an email when it needs a reply or follow-up.",
                ),
            );
        }
        let groups: Vec<(&str, Vec<&Commitment>)> = if tab == TodayTab::Open {
            let (due, later): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| item.due(now));
            [("Follow up now", due), ("Open work", later)]
                .into_iter()
                .filter(|(_, items)| !items.is_empty())
                .collect()
        } else {
            vec![(tab.label(), items)]
        };
        Self::work_column(
            "today-body",
            div()
                .flex()
                .flex_col()
                .gap_5()
                .children(groups.into_iter().map(|(title, items)| {
                    let count = items.len();
                    section(
                        title,
                        count,
                        items
                            .into_iter()
                            .map(|item| self.work_row(item, now, cx))
                            .collect(),
                    )
                })),
        )
    }

    fn calendar_nav(&self, cx: &mut Context<Self>) -> Div {
        let month = self.work.month;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                div()
                    .mr_2()
                    .text_size(px(theme::BODY_SIZE + 2.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::palette().ink))
                    .child(workspace::month_title(month)),
            )
            .child(
                icon_button("calendar-prev", "prev", "Previous month").on_click(cx.listener(
                    move |inbox, _, _, cx| inbox.show_month(workspace::shift_month(month, -1), cx),
                )),
            )
            .child(text_button("calendar-today", "Today").on_click(cx.listener(
                |inbox, _, _, cx| {
                    let today = mail_date::day(now_millis());
                    inbox.show_month(workspace::first_of_month(today), cx);
                },
            )))
            .child(
                icon_button("calendar-next", "next", "Next month").on_click(cx.listener(
                    move |inbox, _, _, cx| inbox.show_month(workspace::shift_month(month, 1), cx),
                )),
            )
    }

    fn entries_for(
        &self,
        day: Date,
        events: &[CalendarEvent],
        snoozed: &[Snooze<'_>],
    ) -> Vec<Entry> {
        let commitments: Vec<Commitment> = self.commitments().into_iter().cloned().collect();
        workspace::day_entries(day, events, &commitments, snoozed)
    }

    fn calendar_body(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let now = now_millis();
        let today = mail_date::day(now);
        let month = self.work.month;
        let events: Vec<CalendarEvent> = self
            .work
            .events
            .data
            .iter()
            .flatten()
            .filter(|event| {
                event
                    .account_id
                    .as_deref()
                    .is_none_or(|id| self.in_work_scope(id))
            })
            .cloned()
            .collect();
        let snoozed: Vec<Snooze<'_>> = self
            .snapshot
            .iter()
            .flat_map(|snapshot| &snapshot.messages)
            .filter(|mail| self.in_work_scope(&mail.account_id) && !mail.archived)
            .filter_map(|mail| {
                let until = mail.snoozed_until.filter(|&until| until > now)?;
                Some(Snooze {
                    mail_id: &mail.id,
                    subject: &mail.subject,
                    until,
                })
            })
            .collect();
        let grid = workspace::month_grid(month);
        let weeks = grid.chunks(7).map(|week| {
            div()
                .flex_1()
                .min_h(px(76.))
                .flex()
                .children(week.iter().map(|&day| {
                    let entries = self.entries_for(day, &events, &snoozed);
                    let outside = day.month() != month.month();
                    let selected = day == self.work.day;
                    let more = entries.len().saturating_sub(CELL_ENTRIES);
                    keep_pointer_focus(div().id(ElementId::Name(format!("day-{day}").into())))
                        .flex_1()
                        .min_w_0()
                        .p_1()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .border_t_1()
                        .border_l_1()
                        .border_color(rgb(palette.rule))
                        .cursor_pointer()
                        .tab_index(0)
                        .focus(theme::focus_ring)
                        // Selection drives the agenda, not the current date.
                        // Reserve blue for today's numbered marker, including
                        // when month navigation selects its first day.
                        .when(selected, |cell| cell.bg(rgb(palette.soft)))
                        .when(!selected, |cell| {
                            cell.hover(|cell| cell.bg(rgb(palette.selected)))
                        })
                        .child(
                            div().flex().child(
                                div()
                                    .size(px(22.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .font_family(theme::META_FONT)
                                    .text_size(px(theme::PREVIEW_SIZE - 1.))
                                    .text_color(rgb(if outside {
                                        palette.control_border
                                    } else {
                                        palette.ink
                                    }))
                                    .when(day == today, |number| {
                                        number
                                            .bg(rgb(palette.primary))
                                            .text_color(rgb(palette.primary_ink))
                                            .font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .child(day.day().to_string()),
                            ),
                        )
                        .children(entries.iter().take(CELL_ENTRIES).map(|entry| {
                            div()
                                .h(px(18.))
                                .px_1()
                                .flex()
                                .items_center()
                                .gap_1()
                                .rounded(px(4.))
                                .bg(rgb(palette.selected))
                                .child(dot(entry_color(entry.kind), 6.))
                                .child(text_line(
                                    self.private(&entry.title),
                                    theme::META_SIZE + 1.,
                                    if outside {
                                        palette.muted
                                    } else {
                                        palette.body_ink
                                    },
                                ))
                        }))
                        .when(more > 0, |cell| {
                            cell.child(
                                div()
                                    .px_1()
                                    .text_size(px(theme::META_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(format!("+{more} more")),
                            )
                        })
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.work.day = day;
                            cx.notify();
                        }))
                }))
        });
        let grid = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(30.))
                    .children(WEEKDAYS.map(|name| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .flex()
                            .items_center()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.muted))
                            .child(name)
                    })),
            )
            .child(
                div()
                    .id("calendar-weeks")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_b_1()
                    .border_color(rgb(palette.rule))
                    .children(weeks),
            );
        let day = self.work.day;
        let entries = self.entries_for(day, &events, &snoozed);
        let agenda = div()
            .id("calendar-agenda")
            .w(px(288.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .pl_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(theme::BODY_SIZE + 1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child(weekday_date(day)),
                    )
                    .child(text_line(
                        match entries.len() {
                            0 => "Nothing scheduled".to_owned(),
                            1 => "1 item".to_owned(),
                            count => format!("{count} items"),
                        },
                        theme::PREVIEW_SIZE,
                        palette.muted,
                    )),
            )
            .when(!entries.is_empty(), |agenda| {
                agenda.child(card(
                    entries
                        .iter()
                        .enumerate()
                        .map(|(index, entry)| {
                            let when = entry
                                .at
                                .map_or_else(|| "All day".to_owned(), mail_date::clock);
                            let source = entry.mail_id.clone();
                            item_row(
                                ("agenda", index).into(),
                                dot(entry_color(entry.kind), 8.),
                                self.private(&entry.title),
                                format!("{} · {when}", entry.kind.label()),
                                None,
                                source.is_some(),
                            )
                            .when_some(source, |row, id| {
                                row.on_click(cx.listener(move |inbox, _, window, cx| {
                                    inbox.open_source_mail(&id, window, cx)
                                }))
                            })
                            .into_any_element()
                        })
                        .collect(),
                ))
            })
            .when(self.work.events.failed, |agenda| {
                agenda.child(notice(
                    "Calendar events could not load. Deadlines, follow-ups and snoozed email still show.",
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_1()
                    .children(
                        [
                            EntryKind::Event,
                            EntryKind::Deadline,
                            EntryKind::FollowUp,
                            EntryKind::Snoozed,
                        ]
                        .map(|kind| {
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(dot(entry_color(kind), 6.))
                                .child(kind.label())
                        }),
                    ),
            );
        div()
            .size_full()
            .px_6()
            .py_4()
            .flex()
            .child(grid)
            .child(agenda)
    }

    fn projects_body(&self, cx: &mut Context<Self>) -> Div {
        if let Some(state) =
            Self::unavailable(&self.work.workspace, "projects", "Projects could not load.")
        {
            return Self::work_empty("projects-body", state);
        }
        let palette = theme::palette();
        let now = now_millis();
        let workspace = self.work.workspace.data.as_ref().expect("checked above");
        let mut projects: Vec<_> = workspace
            .projects
            .iter()
            .filter(|project| {
                self.account_filter.is_none()
                    || project.account_ids.iter().any(|id| self.in_work_scope(id))
            })
            .collect();
        projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.name.cmp(&b.name)));
        if projects.is_empty() {
            return Self::work_empty(
                "projects-body",
                empty(
                    "projects",
                    "No projects yet.",
                    "Projects group related email, tasks and decisions.",
                ),
            );
        }
        let commitments = self.commitments();
        let selected_index = self
            .work
            .project
            .as_ref()
            .and_then(|id| projects.iter().position(|project| &project.id == id))
            .unwrap_or(0);
        let selected = projects[selected_index];
        let list = div()
            .id("project-list")
            .w(px(248.))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .border_r_1()
            .border_color(rgb(palette.rule))
            .flex()
            .flex_col()
            .gap_0p5()
            .children(projects.iter().enumerate().map(|(index, project)| {
                let open = commitments
                    .iter()
                    .filter(|item| item.project_id.as_ref() == Some(&project.id) && item.open())
                    .count();
                let id = project.id.clone();
                let active = project.id == selected.id;
                keep_pointer_focus(
                    div().id(ElementId::Name(format!("project-{}", project.id).into())),
                )
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_0p5()
                .rounded(px(theme::CONTROL_RADIUS))
                .cursor_pointer()
                .tab_index(0)
                .border_1()
                .focus(theme::focus_ring)
                .when(active, |row| row.bg(rgba(palette.nav_selected)))
                .when(!active, |row| {
                    row.hover(|row| row.bg(rgb(palette.selected)))
                })
                .child(
                    text_line(
                        self.project_name(index, project),
                        theme::LABEL_SIZE,
                        palette.ink,
                    )
                    .font_weight(FontWeight::MEDIUM),
                )
                .child(text_line(
                    format!(
                        "{} email{} · {open} open",
                        project.source_mail_ids.len(),
                        if project.source_mail_ids.len() == 1 {
                            ""
                        } else {
                            "s"
                        }
                    ),
                    theme::PREVIEW_SIZE,
                    palette.muted,
                ))
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.work.project = Some(id.clone());
                    cx.notify();
                }))
            }));
        let mut tasks: Vec<_> = commitments
            .iter()
            .copied()
            .filter(|item| item.project_id.as_ref() == Some(&selected.id))
            .collect();
        workspace::sort_work(&mut tasks, now);
        tasks.sort_by_key(|item| !item.open());
        let mut decisions: Vec<_> = workspace
            .decisions
            .iter()
            .filter(|decision| decision.project_id == selected.id)
            .collect();
        decisions.sort_by_key(|decision| Reverse(decision.created_at));
        let messages = self
            .snapshot
            .as_ref()
            .map_or(&[][..], |snapshot| &snapshot.messages);
        let stored: Vec<_> = selected
            .source_mail_ids
            .iter()
            .filter_map(|id| messages.iter().find(|mail| &mail.id == id))
            .collect();
        let missing = selected.source_mail_ids.len() - stored.len();
        let emails: Vec<_> = stored
            .into_iter()
            .filter(|mail| self.in_work_scope(&mail.account_id))
            .collect();
        let detail = div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette.ink))
                    .child(self.project_name(selected_index, selected)),
            )
            .when(
                tasks.is_empty() && decisions.is_empty() && emails.is_empty(),
                |detail| {
                    detail.child(empty(
                        "projects",
                        "Nothing in this project yet.",
                        "Tasks, emails and decisions linked to it will appear here.",
                    ))
                },
            )
            .when(!tasks.is_empty(), |detail| {
                detail.child(section(
                    "Tasks",
                    tasks.len(),
                    tasks
                        .iter()
                        .map(|item| self.work_row(item, now, cx))
                        .collect(),
                ))
            })
            .when(!emails.is_empty(), |detail| {
                detail.child(section(
                    "Emails",
                    emails.len(),
                    emails
                        .iter()
                        .map(|mail| {
                            let id = mail.id.clone();
                            item_row(
                                ElementId::Name(format!("project-mail-{}", mail.id).into()),
                                theme::icon("inbox").text_color(rgb(palette.muted)),
                                self.private(&mail.subject),
                                self.private(&mail.sender),
                                (!self.settings.privacy)
                                    .then(|| theme::relative_date(mail.date, now).into()),
                                true,
                            )
                            .on_click(cx.listener(move |inbox, _, window, cx| {
                                inbox.open_source_mail(&id, window, cx)
                            }))
                            .into_any_element()
                        })
                        .collect(),
                ))
            })
            .when(missing > 0, |detail| {
                detail.child(text_line(
                    if missing == 1 {
                        "1 linked email is no longer stored on this computer.".to_owned()
                    } else {
                        format!("{missing} linked emails are no longer stored on this computer.")
                    },
                    theme::PREVIEW_SIZE,
                    palette.muted,
                ))
            })
            .when(!decisions.is_empty(), |detail| {
                detail.child(section(
                    "Decisions",
                    decisions.len(),
                    decisions
                        .iter()
                        .map(|decision| {
                            item_row(
                                ElementId::Name(format!("decision-{}", decision.id).into()),
                                theme::icon("check").text_color(rgb(palette.success)),
                                self.private(&decision.text),
                                format!(
                                    "Decided {}",
                                    theme::relative_date(decision.created_at, now)
                                ),
                                None,
                                false,
                            )
                            .into_any_element()
                        })
                        .collect(),
                ))
            });
        div().size_full().flex().child(list).child(
            div()
                .id("project-detail")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .px_6()
                .py_5()
                .child(div().max_w(px(theme::SETTINGS_MEASURE + 80.)).child(detail)),
        )
    }

    fn proposals(&self) -> Vec<&Proposal> {
        self.work
            .workspace
            .data
            .iter()
            .flat_map(|workspace| &workspace.proposals)
            .filter(|proposal| self.in_work_scope(&proposal.account_id))
            .collect()
    }

    fn agent_tabs(&self, cx: &mut Context<Self>) -> Div {
        let proposals = self.proposals();
        let loaded = self.work.workspace.data.is_some();
        let pending = proposals
            .iter()
            .filter(|proposal| proposal.pending())
            .count();
        tabs([
            tab(
                "agents-review",
                "Review",
                loaded.then_some(pending),
                !self.work.agent_history,
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.work.agent_history = false;
                cx.notify();
            })),
            tab(
                "agents-history",
                "History",
                loaded.then_some(proposals.len() - pending),
                self.work.agent_history,
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.work.agent_history = true;
                cx.notify();
            })),
        ])
    }

    fn proposal_card(
        &self,
        index: usize,
        proposal: &Proposal,
        now: u64,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = theme::palette();
        let (pill_bg, pill_ink) = match proposal.status.as_str() {
            "pending" => (palette.accent_wash, palette.accent),
            "succeeded" => (palette.selected, palette.success),
            "failed" => (palette.selected, palette.danger),
            _ => (palette.selected, palette.muted),
        };
        let mut meta = Vec::new();
        if self.account_filter.is_none()
            && let Some(name) = self.account_name(&proposal.account_id)
        {
            meta.push(name);
        }
        if let Some(origin) = proposal
            .origin
            .as_deref()
            .filter(|origin| !origin.is_empty())
        {
            meta.push(format!("From {origin}"));
        }
        meta.push(theme::relative_date(proposal.created_at, now));
        let recipients: Vec<_> = [("To", "to"), ("Cc", "cc"), ("Bcc", "bcc")]
            .into_iter()
            .filter_map(|(label, field)| {
                let people = proposal.recipients(field);
                (!people.is_empty()).then(|| {
                    let people = if self.settings.privacy {
                        HIDDEN.to_owned()
                    } else {
                        people.join(", ")
                    };
                    format!("{label} {people}")
                })
            })
            .collect();
        let body = proposal.body().map(|raw| {
            if proposal.pending() {
                raw.trim().to_owned()
            } else {
                let text = preview_text(raw);
                if text.chars().count() > 280 {
                    format!("{}…", text.chars().take(280).collect::<String>().trim_end())
                } else {
                    text
                }
            }
        });
        let extra_fields: Vec<String> = if proposal.pending() {
            proposal
                .payload
                .as_object()
                .map(|map| {
                    map.iter()
                        .filter(|(k, v)| {
                            !matches!(
                                k.as_str(),
                                "subject" | "body" | "text" | "to" | "cc" | "bcc"
                            ) && !v.is_null()
                                && v.as_str().map(|s| !s.is_empty()).unwrap_or(true)
                        })
                        .map(|(k, v)| {
                            let val = if self.settings.privacy {
                                HIDDEN.to_owned()
                            } else if let Some(s) = v.as_str() {
                                s.to_owned()
                            } else {
                                v.to_string()
                            };
                            format!("{k}: {val}")
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        div()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(theme::CARD_RADIUS))
            .border_1()
            .border_color(rgb(palette.rule))
            .bg(rgb(palette.raised))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child(proposal.action_label()),
                    )
                    .child(
                        div()
                            .h(px(20.))
                            .px_2()
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(rgb(pill_bg))
                            .text_size(px(theme::META_SIZE + 1.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(pill_ink))
                            .child(proposal.status_label()),
                    )
                    .child(div().flex_1())
                    .child(text_line(
                        meta.join(" · "),
                        theme::PREVIEW_SIZE,
                        palette.muted,
                    )),
            )
            .when_some(proposal.subject(), |card, subject| {
                card.child(
                    text_line(self.private(subject), theme::BODY_SIZE + 1., palette.ink)
                        .font_weight(FontWeight::MEDIUM),
                )
            })
            .children(
                recipients
                    .into_iter()
                    .map(|line| text_line(line, theme::PREVIEW_SIZE, palette.muted)),
            )
            .children(
                extra_fields
                    .into_iter()
                    .map(|line| text_line(line, theme::PREVIEW_SIZE, palette.muted)),
            )
            .when_some(body.filter(|_| !self.settings.privacy), |card, body| {
                card.child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .text_color(rgb(palette.body_ink))
                        .child(body),
                )
            })
            .when(proposal.pending() && self.settings.privacy, |card| {
                card.child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.warning))
                        .child("Turn off Privacy mode to inspect and approve this action."),
                )
            })
            .when(proposal.source_changed && proposal.pending(), |card| {
                card.child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.warning))
                        .child("The source email changed after this was prepared."),
                )
            })
            .when_some(proposal.receipt.as_ref(), |card, receipt| {
                card.child(text_line(
                    format!("{} · {}", receipt.message, mail_date::full_date(receipt.at)),
                    theme::PREVIEW_SIZE,
                    palette.muted,
                ))
            })
            .when(proposal.pending(), |card| {
                let busy = self.work.proposal_pending.is_some();
                let this_busy = self.work.proposal_pending.as_deref() == Some(proposal.id.as_str());
                let can_act = !busy && !proposal.digest.is_empty();
                let can_approve = can_act && !self.settings.privacy;
                let approve_id = proposal.id.clone();
                let approve_digest = proposal.digest.clone();
                let reject_id = proposal.id.clone();
                let reject_digest = proposal.digest.clone();
                card.child(
                    div()
                        .pt_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            compact_button(
                                SharedString::from(format!("proposal-approve-{index}")),
                                if this_busy { "Working…" } else { "Approve" },
                                ActionKind::Primary,
                                can_approve,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    if can_approve {
                                        inbox.act_on_proposal(
                                            approve_id.clone(),
                                            approve_digest.clone(),
                                            true,
                                            cx,
                                        );
                                    }
                                },
                            )),
                        )
                        .child(
                            compact_button(
                                SharedString::from(format!("proposal-reject-{index}")),
                                "Reject",
                                ActionKind::Secondary,
                                can_act,
                            )
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    if can_act {
                                        inbox.act_on_proposal(
                                            reject_id.clone(),
                                            reject_digest.clone(),
                                            false,
                                            cx,
                                        );
                                    }
                                },
                            )),
                        ),
                )
            })
    }

    fn act_on_proposal(
        &mut self,
        id: String,
        digest: String,
        approve: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.snapshot.as_ref().map(|s| s.csrf.clone()) else {
            return;
        };
        self.work.proposal_pending = Some(id.clone());
        self.work.proposal_error = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx.background_executor().spawn(async move {
            if approve {
                api.approve_proposal(&csrf, &id, &digest)
            } else {
                api.reject_proposal(&csrf, &id, &digest)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.work.proposal_pending = None;
                match result {
                    Ok(()) => {
                        inbox.load_workspace(cx);
                        inbox.refresh(cx);
                    }
                    Err(err) => {
                        inbox.work.proposal_error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn agents_body(&self, cx: &mut Context<Self>) -> Div {
        if let Some(state) = Self::unavailable(
            &self.work.workspace,
            "agents",
            "Agent review could not load.",
        ) {
            return Self::work_empty("agents-body", state);
        }
        let now = now_millis();
        let history = self.work.agent_history;
        let mut proposals: Vec<_> = self
            .proposals()
            .into_iter()
            .filter(|proposal| proposal.pending() != history)
            .collect();
        proposals.sort_by_key(|proposal| Reverse(proposal.created_at));
        if proposals.is_empty() {
            return Self::work_empty(
                "agents-body",
                if history {
                    empty(
                        "agents",
                        "No completed actions yet.",
                        "Approved and rejected assistant actions will appear here.",
                    )
                } else {
                    empty(
                        "agents",
                        "Nothing waiting for review.",
                        "Proposed changes will appear here.",
                    )
                },
            );
        }
        let content = div()
            .flex()
            .flex_col()
            .gap_3()
            .when_some(self.work.proposal_error.as_ref(), |list, err| {
                list.child(feedback_banner(err.clone(), true))
            })
            .children(
                proposals
                    .into_iter()
                    .enumerate()
                    .map(|(index, proposal)| self.proposal_card(index, proposal, now, cx)),
            );
        Self::work_column("agents-body", content)
    }

    fn contact_tabs(&self, cx: &mut Context<Self>) -> Div {
        let contacts = self.work.contacts.data.as_ref();
        let saved = contacts.map(|list| {
            list.saved
                .iter()
                .filter(|contact| self.in_work_scope(&contact.account_id))
                .count()
        });
        let recent = contacts.map(|list| {
            list.recent
                .iter()
                .filter(|contact| self.in_work_scope(&contact.account_id))
                .count()
        });
        tabs([
            tab("contacts-saved", "Saved", saved, !self.work.recent_contacts).on_click(
                cx.listener(|inbox, _, _, cx| {
                    inbox.work.recent_contacts = false;
                    cx.notify();
                }),
            ),
            tab(
                "contacts-recent",
                "Recent",
                recent,
                self.work.recent_contacts,
            )
            .on_click(cx.listener(|inbox, _, _, cx| {
                inbox.work.recent_contacts = true;
                cx.notify();
            })),
        ])
    }

    fn avatar(&self, name: &str, account_id: &str) -> Div {
        let palette = theme::palette();
        let index = self
            .rail_accounts()
            .iter()
            .position(|account| account.id == account_id)
            .unwrap_or(0);
        let initial = if self.settings.privacy {
            "•".to_owned()
        } else {
            name.trim_start()
                .chars()
                .next()
                .map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect())
        };
        div()
            .size(px(30.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(rgb(palette.selected))
            .text_size(px(theme::LABEL_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(palette.category_ink[index % 6]))
            .child(initial)
    }

    fn contacts_body(&self, _: &mut Context<Self>) -> Div {
        if self.snapshot.is_some() && self.rail_accounts().is_empty() {
            return Self::work_empty(
                "contacts-body",
                empty(
                    "contacts",
                    "Connect an account to save contacts.",
                    "Saved contacts and recent recipients belong to an account. Connect mail first, then return here.",
                ),
            );
        }
        if let Some(state) =
            Self::unavailable(&self.work.contacts, "contacts", "Contacts could not load.")
        {
            return Self::work_empty("contacts-body", state);
        }
        let contacts = self.work.contacts.data.as_ref().expect("checked above");
        let account = |id: &str| {
            self.account_filter
                .is_none()
                .then(|| self.account_name(id))
                .flatten()
                .map(SharedString::from)
        };
        let rows: Vec<gpui::AnyElement> = if self.work.recent_contacts {
            let mut recent: Vec<_> = contacts
                .recent
                .iter()
                .filter(|contact| self.in_work_scope(&contact.account_id))
                .collect();
            recent.sort_by_key(|contact| Reverse(contact.last_sent_at));
            recent
                .into_iter()
                .map(|contact| {
                    item_row(
                        ElementId::Name(format!("recent-{}", contact.id).into()),
                        self.avatar(&contact.email, &contact.account_id),
                        self.private(&contact.email),
                        format!(
                            "Last emailed {}",
                            mail_date::full_date(contact.last_sent_at)
                        ),
                        account(&contact.account_id),
                        false,
                    )
                    .into_any_element()
                })
                .collect()
        } else {
            let mut saved: Vec<_> = contacts
                .saved
                .iter()
                .filter(|contact| self.in_work_scope(&contact.account_id))
                .collect();
            saved.sort_by_key(|contact| contact.name.to_lowercase());
            saved
                .into_iter()
                .map(|contact| {
                    let name = if contact.name.trim().is_empty() {
                        &contact.email
                    } else {
                        &contact.name
                    };
                    item_row(
                        ElementId::Name(format!("contact-{}", contact.id).into()),
                        self.avatar(name, &contact.account_id),
                        self.private(name),
                        self.private(&contact.email),
                        account(&contact.account_id),
                        false,
                    )
                    .into_any_element()
                })
                .collect()
        };
        match (rows.is_empty(), self.work.recent_contacts) {
            (true, false) => Self::work_empty(
                "contacts-body",
                empty(
                    "contacts",
                    "No saved contacts.",
                    "Save people you write to often so their names and addresses are easy to reuse.",
                ),
            ),
            (true, true) => Self::work_empty(
                "contacts-body",
                empty(
                    "contacts",
                    "No recent recipients.",
                    "People you write to will appear here for quick access.",
                ),
            ),
            (false, _) => Self::work_column("contacts-body", card(rows)),
        }
    }
}
