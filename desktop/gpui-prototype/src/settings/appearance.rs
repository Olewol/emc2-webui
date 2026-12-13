#[cfg(windows)]
use emc2_gpui_prototype::sidebar_layout::WindowControlsStyle;
use emc2_gpui_prototype::{
    custom_themes::{CustomTheme, MAX_CUSTOM_THEMES, PaletteField, ThemeScheme},
    sidebar_layout::{
        AccentColor, AppearanceMode, Density, ReaderToolbarMode, ReadingPane, ThemePreset,
        ViewportEdges, WindowTransparency,
    },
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

fn theme_choice_card(
    id: SharedString,
    label: SharedString,
    active: bool,
    frame_color: u32,
    raised_color: u32,
    pane_color: u32,
    accent_color: u32,
    rule_color: u32,
) -> gpui::Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id))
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
        .child(
            div()
                .w_full()
                .h(px(44.))
                .p(px(5.))
                .rounded(px(theme::CONTROL_RADIUS))
                .border_1()
                .border_color(rgb(rule_color))
                .bg(rgb(frame_color))
                .flex()
                .gap_1()
                .child(
                    div()
                        .w(px(18.))
                        .h_full()
                        .rounded(px(theme::SEGMENT_RADIUS))
                        .bg(rgb(raised_color)),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .rounded(px(theme::SEGMENT_RADIUS))
                        .bg(rgb(pane_color))
                        .border_l_2()
                        .border_color(rgb(accent_color)),
                ),
        )
        .child(
            div()
                .w_full()
                .truncate()
                .text_center()
                .text_size(px(theme::PREVIEW_SIZE))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(if active { palette.ink } else { palette.muted }))
                .child(label),
        )
}
impl Inbox {
    pub(crate) fn appearance_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let prefs = self.sidebar.appearance;
        let dark = theme::is_dark();
        let scheme = ThemeScheme::from_dark(dark);
        let selected_custom: Option<CustomTheme> = self.custom_themes.active_theme().cloned();
        let library_full = self.custom_themes.is_full();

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

        let mut theme_cards: Vec<AnyElement> = ThemePreset::ALL
            .into_iter()
            .map(|preset| {
                let active = selected_custom.is_none() && prefs.theme == preset;
                let preview = theme::palette_for(dark, preset, prefs.accent);
                theme_choice_card(
                    SharedString::from(format!("appearance-theme-{}", preset.id())),
                    SharedString::from(preset.label(dark)),
                    active,
                    preview.frame,
                    preview.raised,
                    preview.pane,
                    preview.accent,
                    preview.rule,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_theme_preset(preset, cx);
                }))
                .into_any_element()
            })
            .collect();

        for custom in &self.custom_themes.themes {
            let active = self.custom_themes.active_id.as_deref() == Some(custom.id.as_str());
            let custom_pal = custom.palettes.for_scheme(scheme);
            let theme_id = custom.id.clone();
            theme_cards.push(
                theme_choice_card(
                    SharedString::from(format!("appearance-custom-{}", custom.id)),
                    SharedString::from(custom.name.clone()),
                    active,
                    custom_pal.color_u32(PaletteField::Canvas),
                    custom_pal.color_u32(PaletteField::Raised),
                    custom_pal.color_u32(PaletteField::Surface),
                    custom_pal.color_u32(PaletteField::Accent),
                    custom_pal.color_u32(PaletteField::Border),
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_custom_theme(theme_id.clone(), cx);
                }))
                .into_any_element(),
            );
        }

        let mut theme_rows = Vec::new();
        while !theme_cards.is_empty() {
            let take = theme_cards.len().min(4);
            let mut row_items: Vec<AnyElement> = theme_cards.drain(..take).collect();
            while row_items.len() < 4 {
                row_items.push(div().flex_1().min_w_0().into_any_element());
            }
            theme_rows.push(div().w_full().flex().items_start().gap_2().children(row_items));
        }

        let create_source = selected_custom.clone();
        let library_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                compact_button(
                    "appearance-create-theme",
                    "Create theme",
                    ActionKind::Secondary,
                    !library_full,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.open_create_theme(create_source.clone(), cx);
                })),
            )
            .child(
                compact_button(
                    "appearance-import-theme",
                    "Import theme",
                    ActionKind::Secondary,
                    !library_full,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.open_import_theme(cx);
                })),
            );

        let selected_actions = selected_custom.as_ref().map(|custom| {
            let for_edit = custom.clone();
            let for_dup = custom.clone();
            let for_export = custom.clone();
            let for_delete = custom.clone();
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    compact_button(
                        "appearance-edit-theme",
                        "Edit theme",
                        ActionKind::Secondary,
                        true,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.open_edit_theme(for_edit.clone(), cx);
                    })),
                )
                .child(
                    compact_button(
                        "appearance-duplicate-theme",
                        "Duplicate theme",
                        ActionKind::Secondary,
                        !library_full,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.open_create_theme(Some(for_dup.clone()), cx);
                    })),
                )
                .child(
                    compact_button(
                        "appearance-export-theme",
                        "Export theme",
                        ActionKind::Secondary,
                        true,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.export_custom_theme(for_export.clone(), cx);
                    })),
                )
                .child(
                    compact_button(
                        "appearance-delete-theme",
                        "Delete theme",
                        ActionKind::Secondary,
                        true,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.open_delete_theme(for_delete.clone(), cx);
                    })),
                )
        });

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
            .child(div().w_full().flex().flex_col().gap_2().children(theme_rows))
            .child(library_actions)
            .when(library_full, |container| {
                container.child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.muted))
                        .child(format!(
                            "{MAX_CUSTOM_THEMES} custom themes saved. Delete one to make room."
                        )),
                )
            })
            .when_some(selected_actions, |container, actions| {
                container.child(actions)
            })
            .into_any_element();

        let mut card_rows = vec![mode_row, theme_row];
        if selected_custom.is_none() {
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
            card_rows.push(accent_row);
        }

        let sidebar_row = setting_row(
            "Show sidebar",
            Some("Press [ to show or hide it at any time.".into()),
            switch("settings-sidebar", self.sidebar.open)
                .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_sidebar(cx))),
        );
        card_rows.push(sidebar_row);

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
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        compact_button(
                            "appearance-opacity-dec",
                            "-",
                            ActionKind::Secondary,
                            opacity > 0,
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
                            opacity < 100,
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
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(settings_card(card_rows))
            .when_some(self.theme_dialog_card(cx), |container, card| {
                container.child(card)
            })
            .child(section_heading("Window and layout"))
            .child(settings_card(window_rows))
    }
}
