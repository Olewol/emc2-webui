use emc2_gpui_prototype::sidebar_layout::{AccentColor, AppearanceMode, ThemePreset};
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{
    Inbox, theme,
    ui::{ControlTooltip, keep_pointer_focus, segment_tab, segmented_group, setting_row, switch},
};

use super::settings_card;

impl Inbox {
    pub(crate) fn appearance_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let prefs = self.sidebar.appearance;
        let dark = theme::is_dark();

        let mode_row = setting_row(
            "Mode",
            Some("Follow the system appearance, or choose light or dark.".into()),
            segmented_group(AppearanceMode::ALL.into_iter().map(|mode| {
                segment_tab(
                    SharedString::from(format!("appearance-mode-{}", mode.id())),
                    mode.label(),
                    None,
                    prefs.mode == mode,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_appearance_mode(mode, cx);
                }))
            })),
        );

        let theme_row = div()
            .w_full()
            .px_4()
            .py_3()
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
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.ink))
                            .child("Theme"),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(
                                "Tints the window frame and sidebar while keeping mail neutral.",
                            ),
                    ),
            )
            .child(div().w_full().flex().items_start().gap_2().children(
                ThemePreset::ALL.into_iter().map(|preset| {
                    let active = prefs.theme == preset;
                    let preview = theme::palette_for(dark, preset, prefs.accent);
                    keep_pointer_focus(div().id(SharedString::from(format!(
                        "appearance-theme-{}",
                        preset.id()
                    ))))
                    .flex_1()
                    .min_w_0()
                    .p_2()
                    .rounded(px(theme::CARD_RADIUS))
                    .border_1()
                    .border_color(rgb(if active { palette.accent } else { palette.rule }))
                    .bg(rgb(if active {
                        palette.selected
                    } else {
                        palette.pane
                    }))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1p5()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus(theme::focus_ring)
                    .when(!active, |card| {
                        card.hover(|card| card.bg(rgb(palette.control_hover)))
                    })
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.set_theme_preset(preset, cx);
                    }))
                    .child(
                        div()
                            .w_full()
                            .h(px(44.))
                            .p(px(5.))
                            .rounded(px(theme::CONTROL_RADIUS))
                            .border_1()
                            .border_color(rgb(preview.rule))
                            .bg(rgb(preview.frame))
                            .flex()
                            .gap_1()
                            .child(
                                div()
                                    .w(px(18.))
                                    .h_full()
                                    .rounded(px(theme::SEGMENT_RADIUS))
                                    .bg(rgb(preview.raised)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .rounded(px(theme::SEGMENT_RADIUS))
                                    .bg(rgb(preview.pane))
                                    .border_l_2()
                                    .border_color(rgb(preview.accent)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if active { palette.ink } else { palette.muted }))
                            .child(preset.label(dark)),
                    )
                }),
            ))
            .into_any_element();

        let accent_row = setting_row(
            "Accent",
            Some(SharedString::from(format!(
                "{} accent for primary actions and selection.",
                prefs.accent.label()
            ))),
            div()
                .flex()
                .items_center()
                .gap_1()
                .children(AccentColor::ALL.into_iter().map(|accent| {
                    let active = prefs.accent == accent;
                    let swatch = theme::accent_swatch(accent, dark);
                    let label = accent.label();
                    keep_pointer_focus(div().id(SharedString::from(format!(
                        "appearance-accent-{}",
                        accent.id()
                    ))))
                    .size(px(26.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_2()
                    .border_color(if active {
                        rgb(palette.accent).into()
                    } else {
                        gpui::transparent_black()
                    })
                    .cursor_pointer()
                    .tab_index(0)
                    .focus(theme::focus_ring)
                    .when(!active, |item| {
                        item.hover(|item| item.border_color(rgb(palette.control_border)))
                    })
                    .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.set_accent_color(accent, cx);
                    }))
                    .child(div().size(px(18.)).rounded_full().bg(rgb(swatch)))
                })),
        );

        let sidebar_row = setting_row(
            "Show sidebar",
            Some("Press [ to show or hide it at any time.".into()),
            switch("settings-sidebar", self.sidebar.open)
                .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_sidebar(cx))),
        );

        div().flex().flex_col().gap_3().child(settings_card(vec![
            mode_row,
            theme_row,
            accent_row,
            sidebar_row,
        ]))
    }
}
