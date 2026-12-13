//! Settings shell layout (left section rail + right section content router).

use emc2_gpui_prototype::settings_sections::{Group, Section};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb, rgba};

use crate::{
    Inbox,
    settings::SettingsField,
    sidebar::rail_control,
    theme,
    ui::{
        ActionKind, compact_button, icon_button, keep_pointer_focus,
    },
};

impl Inbox {
    pub(crate) fn settings_view(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let query = self.settings_pages.section_filter.clone();
        let has_query = !query.trim().is_empty();
        let filter_row = div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().flex_1().min_w_0().child(self.settings_text_box(
                "settings-filter-input",
                SettingsField::SectionFilter,
                &self.settings_pages.section_filter,
                "Filter settings",
                false,
                false,
                cx,
            )))
            .when(!self.settings_pages.section_filter.is_empty(), |row| {
                row.child(
                    compact_button("settings-filter-clear", "×", ActionKind::Ghost, true).on_click(
                        cx.listener(|inbox, _, _, cx| {
                            inbox.settings_pages.section_filter.clear();
                            cx.notify();
                        }),
                    ),
                )
            });
        let filtered_groups: Vec<Div> = Group::ALL
            .into_iter()
            .filter_map(|group| {
                let items = group.filtered_sections(&query);
                if items.is_empty() {
                    return None;
                }
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .px_2()
                                .pb_1()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(palette.muted))
                                .child(group.label()),
                        )
                        .children(items.into_iter().map(|item| {
                            keep_pointer_focus(rail_control(
                                item.label(),
                                item.icon(),
                                item.label(),
                            ))
                            .tab_index(0)
                            .border_1()
                            .focus(theme::focus_ring)
                            .when(item == section, |row| {
                                row.bg(rgba(palette.nav_selected))
                                    .text_color(rgb(palette.ink))
                            })
                            .on_click(cx.listener(
                                move |inbox, _, _, cx| {
                                    inbox.select_settings_section(item, cx);
                                },
                            ))
                        })),
                )
            })
            .collect();
        let empty_filter = has_query && filtered_groups.is_empty();
        let rail = div()
            .id("settings-rail")
            .w(px(theme::SETTINGS_RAIL_WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .px_3()
            .py_4()
            .border_r_1()
            .border_color(rgb(palette.rule))
            .flex()
            .flex_col()
            .gap_4()
            .child(filter_row)
            .children(filtered_groups)
            .when(empty_filter, |rail| {
                rail.child(
                    div()
                        .px_2()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.muted))
                        .child("No matching settings."),
                )
            });
        let can_back = self.settings_pages.can_go_back();
        let can_forward = self.settings_pages.can_go_forward();
        let top_bar = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette.muted))
                    .child(section.group().label()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon_button("settings-back", "back", "Previous settings section")
                            .when(!can_back, |b| b.opacity(0.4).cursor_default())
                            .when(can_back, |b| {
                                b.on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_go_back(cx);
                                }))
                            }),
                    )
                    .child(
                        icon_button("settings-forward", "chevron-right", "Next settings section")
                            .when(!can_forward, |b| b.opacity(0.4).cursor_default())
                            .when(can_forward, |b| {
                                b.on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_go_forward(cx);
                                }))
                            }),
                    )
                    .child(
                        icon_button("settings-close", "close", "Close settings").on_click(
                            cx.listener(|inbox, _, window, cx| {
                                inbox.settings_pages.clear_feedback();
                                inbox.toggle_settings(window, cx);
                            }),
                        ),
                    ),
            );
        let body = div()
            .id("settings-body")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .child(
                div().w_full().flex_none().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(px(theme::SETTINGS_MEASURE))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(top_bar)
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.ink))
                                        .child(section.label()),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::LABEL_SIZE))
                                        .text_color(rgb(palette.muted))
                                        .child(section.description()),
                                ),
                        )
                        .child(self.settings_content(section, cx)),
                ),
            );
        div().size_full().flex().child(rail).child(body)
    }

    fn settings_content(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let banner = self.settings_feedback_banner();
        let content = match section {
            Section::Templates => self.templates_section(cx),
            Section::Inbox => self.inbox_section(cx),
            Section::Sorting => self.sorting_section(cx),
            Section::Reminders => self.reminders_section(cx),
            Section::Branding => self.branding_section(cx),
            Section::Notifications => self.notifications_section(cx),
            Section::Appearance => self.appearance_section(cx),
            Section::Agents => self.agents_section(cx),
            Section::Connections => self.connections_section(cx),
            Section::PhoneAccess => self.phone_access_section(cx),
            Section::Accounts => self.accounts_section(cx),
            Section::Privacy => self.privacy_section(cx),
            Section::Interaction => self.interaction_section(cx),
            Section::About => self.about_section(cx),
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .when_some(banner, |container, banner| container.child(banner))
            .child(content)
    }
}
