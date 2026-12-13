#[cfg(windows)]
use emc2_gpui_prototype::sidebar_layout::WindowControlsStyle;
use emc2_gpui_prototype::sidebar_layout::{
    AccentColor, AppearanceMode, Density, ReaderToolbarMode, ReadingPane, ThemePreset,
    ViewportEdges, WindowTransparency,
};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{
    Inbox, theme,
    ui::{
        ActionKind, ControlTooltip, compact_button, keep_pointer_focus, section_heading,
        segment_tab, segmented_group, setting_row, switch,
    },
};

use super::settings_card;

const OPACITY_STEP: u8 = 5;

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

        let mut window_rows: Vec<AnyElement> = Vec::new();

        window_rows.push(setting_row(
            "Transparency",
            Some("Tint the window frame while keeping reading panes solid.".into()),
            segmented_group(
                WindowTransparency::choices(cfg!(target_os = "macos"))
                    .iter()
                    .copied()
                    .map(|mode| {
                segment_tab(
                    SharedString::from(format!("appearance-transparency-{}", mode.id())),
                    mode.label(),
                    None,
                    prefs.transparency == mode,
                )
                .on_click(cx.listener(move |inbox, _, window, cx| {
                    inbox.set_window_transparency(mode, window, cx);
                }))
            })),
        ));

        if prefs.transparency != WindowTransparency::Off {
            let opacity = prefs.window_opacity;
            let dec = opacity.saturating_sub(OPACITY_STEP);
            let inc = (opacity + OPACITY_STEP).min(100);
            let track = div()
                .w(px(147.))
                .h(px(16.))
                .flex()
                .items_center()
                .children((0..=20u8).map(|step| {
                    let pct = step * OPACITY_STEP;
                    let filled = pct <= opacity;
                    let is_thumb = (opacity / OPACITY_STEP) == step;
                    keep_pointer_focus(div().id(SharedString::from(format!(
                        "appearance-opacity-{pct}"
                    ))))
                    .w(px(7.))
                    .h(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |inbox, _, _, cx| {
                            inbox.set_window_opacity(pct, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(
                        move |inbox, event: &gpui::MouseMoveEvent, _, cx| {
                            if event.dragging() && inbox.sidebar.appearance.window_opacity != pct {
                                inbox.set_window_opacity(pct, cx);
                            }
                        },
                    ))
                    .child(if is_thumb {
                        div()
                            .size(px(12.))
                            .rounded_full()
                            .bg(rgb(palette.accent))
                            .border_1()
                            .border_color(rgb(palette.pane))
                    } else {
                        div().w_full().h(px(4.)).bg(rgb(if filled {
                            palette.accent
                        } else {
                            palette.rule
                        }))
                    })
                }));

            window_rows.push(setting_row(
                "Window opacity",
                Some("Adjust how opaque the translucent window frame appears.".into()),
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        compact_button(
                            "appearance-opacity-dec",
                            "-",
                            ActionKind::Secondary,
                            opacity == 0,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.set_window_opacity(dec, cx);
                        })),
                    )
                    .child(track)
                    .child(
                        compact_button(
                            "appearance-opacity-inc",
                            "+",
                            ActionKind::Secondary,
                            opacity >= 100,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.set_window_opacity(inc, cx);
                        })),
                    )
                    .child(
                        div()
                            .w(px(36.))
                            .text_right()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(format!("{opacity}%")),
                    ),
            ));
        }

        window_rows.push(setting_row(
            "Reading pane",
            Some("Open messages beside the list or across the full window width.".into()),
            segmented_group(ReadingPane::ALL.into_iter().map(|pane| {
                segment_tab(
                    SharedString::from(format!("appearance-reading-{}", pane.id())),
                    pane.label(),
                    None,
                    prefs.reading_pane == pane,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_reading_pane(pane, cx);
                }))
            })),
        ));

        if prefs.reading_pane == ReadingPane::FullWidth {
            window_rows.push(setting_row(
                "Full-width reader toolbar",
                Some("Choose how navigation and actions appear above a full-width message.".into()),
                segmented_group(ReaderToolbarMode::ALL.into_iter().map(|mode| {
                    segment_tab(
                        SharedString::from(format!("appearance-reader-toolbar-{}", mode.id())),
                        mode.label(),
                        None,
                        prefs.reader_toolbar == mode,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.set_reader_toolbar(mode, cx);
                    }))
                })),
            ));
        }

        window_rows.push(setting_row(
            "Viewport edges",
            Some("Inset rounds the working pane inside the frame; flush fills edge to edge.".into()),
            segmented_group(ViewportEdges::ALL.into_iter().map(|edges| {
                segment_tab(
                    SharedString::from(format!("appearance-viewport-edges-{}", edges.id())),
                    edges.label(),
                    None,
                    prefs.viewport_edges == edges,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_viewport_edges(edges, cx);
                }))
            })),
        ));

        window_rows.push(setting_row(
            "Density",
            Some("Choose comfortable or compact row spacing in the list and sidebar.".into()),
            segmented_group(Density::ALL.into_iter().map(|density| {
                segment_tab(
                    SharedString::from(format!("appearance-density-{}", density.id())),
                    density.label(),
                    None,
                    prefs.density == density,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_density(density, cx);
                }))
            })),
        ));

        #[cfg(windows)]
        {
            window_rows.push(setting_row(
                "Window controls",
                Some("Choose macOS traffic lights or Windows caption buttons.".into()),
                segmented_group(WindowControlsStyle::ALL.into_iter().map(|style| {
                    segment_tab(
                        SharedString::from(format!("appearance-window-controls-{}", style.id())),
                        style.label(),
                        None,
                        prefs.window_controls == style,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.set_window_controls(style, cx);
                    }))
                })),
            ));
            window_rows.push(setting_row(
                "Show on the right",
                Some("Place window controls in the top-right corner of the frame.".into()),
                switch(
                    "appearance-window-controls-right",
                    prefs.window_controls_right,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.toggle_window_controls_right(cx);
                })),
            ));
        }
        #[cfg(not(windows))]
        {
            let (desc, label) = if cfg!(target_os = "macos") {
                (
                    "macOS uses native traffic lights in the top-left corner.",
                    "Native macOS",
                )
            } else {
                (
                    "Linux uses your desktop environment's native window controls.",
                    "Native Linux",
                )
            };
            window_rows.push(setting_row(
                "Window controls",
                Some(desc.into()),
                div()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .text_color(rgb(palette.muted))
                    .child(label),
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(settings_card(vec![
                mode_row,
                theme_row,
                accent_row,
                sidebar_row,
            ]))
            .child(section_heading("Window and layout"))
            .child(settings_card(window_rows))
    }
}
