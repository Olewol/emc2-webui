//! Keyboard and mouse Settings section: opening behavior, mouse/phone
//! navigation toggles, customizable grouped shortcuts with sequence capture,
//! and Reset interaction defaults.

use emc2_gpui_prototype::interaction::{
    InteractionPreferences, OpeningMode, Shortcut, ShortcutGroup, is_modifier_key,
};
use gpui::{Context, Div, FontWeight, KeyDownEvent, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme};

use super::{
    ActionKind, ShortcutCapture, compact_button, keep_pointer_focus, section_heading, segment_tab,
    segmented_group, setting_row, settings_card, switch,
};

fn disclosure_row(
    id: &'static str,
    summary: &'static str,
    body: &'static str,
    open: bool,
    on_toggle: impl Fn(&mut Inbox, &gpui::ClickEvent, &mut gpui::Window, &mut Context<Inbox>) + 'static,
    cx: &mut Context<Inbox>,
) -> gpui::AnyElement {
    let palette = theme::palette();
    let marker = if open { "▾" } else { "▸" };
    div()
        .w_full()
        .px_4()
        .py_2()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            keep_pointer_focus(div().id(id))
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(theme::PREVIEW_SIZE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette.ink))
                .cursor_pointer()
                .tab_index(0)
                .focus(theme::focus_ring)
                .on_click(cx.listener(on_toggle))
                .child(div().text_color(rgb(palette.muted)).child(marker))
                .child(summary),
        )
        .when(open, |row| {
            row.child(
                div()
                    .pl_4()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .text_color(rgb(palette.muted))
                    .child(body),
            )
        })
        .into_any_element()
}

impl Inbox {
    pub(crate) fn handle_shortcut_capture(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(capture) = self.settings_pages.shortcut_capture.clone() else {
            return false;
        };
        let key = &event.keystroke;
        if key.key == "escape" {
            self.settings_pages.shortcut_capture = None;
            self.settings_pages.error = None;
            cx.stop_propagation();
            cx.notify();
            return true;
        }
        if key.key == "tab" {
            self.settings_pages.shortcut_capture = None;
            cx.notify();
            return false;
        }
        if is_modifier_key(&key.key) {
            cx.stop_propagation();
            return true;
        }
        match capture {
            ShortcutCapture::Sequence { action, first } => {
                let letter = (key.key.len() == 1
                    && key.key.as_bytes()[0].is_ascii_alphabetic()
                    && !key.modifiers.control
                    && !key.modifiers.platform
                    && !key.modifiers.alt
                    && !key.modifiers.shift)
                    .then(|| key.key.to_ascii_lowercase());
                let Some(letter) = letter else {
                    self.settings_pages.error =
                        Some("Sequences need two letters without modifiers.".to_owned());
                    self.settings_pages.status = None;
                    cx.stop_propagation();
                    cx.notify();
                    return true;
                };
                if let Some(prefix) = first {
                    let candidate = Shortcut::sequence(prefix, letter);
                    self.settings_pages.shortcut_capture = None;
                    match self.interaction.set_shortcut(action, candidate) {
                        Ok(()) => {
                            self.save_interaction();
                            self.settings_pages.error = None;
                            self.settings_pages.status = None;
                        }
                        Err(err) => {
                            self.settings_pages.error = Some(err);
                            self.settings_pages.status = None;
                        }
                    }
                } else {
                    self.settings_pages.shortcut_capture = Some(ShortcutCapture::Sequence {
                        action,
                        first: Some(letter),
                    });
                    self.settings_pages.error = None;
                    self.settings_pages.status = None;
                }
            }
            ShortcutCapture::Single(action) => {
                let candidate = Shortcut::from_keystroke(
                    &key.key,
                    key.key_char.as_deref(),
                    key.modifiers.control,
                    key.modifiers.platform,
                    key.modifiers.alt,
                    key.modifiers.shift,
                );
                match self.interaction.set_shortcut(action, candidate) {
                    Ok(()) => {
                        self.save_interaction();
                        self.settings_pages.shortcut_capture = None;
                        self.settings_pages.error = None;
                        self.settings_pages.status = None;
                    }
                    Err(err) => {
                        self.settings_pages.error = Some(err);
                        self.settings_pages.status = None;
                    }
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(crate) fn interaction_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let prefs = &self.interaction;
        let capture = &self.settings_pages.shortcut_capture;

        let general_card = settings_card(vec![
            setting_row(
                "Open email",
                None,
                segmented_group([
                    segment_tab(
                        "interaction-open-double",
                        "Double click",
                        None,
                        prefs.opening == OpeningMode::Double,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.interaction.opening = OpeningMode::Double;
                        inbox.save_interaction();
                        cx.notify();
                    })),
                    segment_tab(
                        "interaction-open-single",
                        "Single click",
                        None,
                        prefs.opening == OpeningMode::Single,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.interaction.opening = OpeningMode::Single;
                        inbox.save_interaction();
                        cx.notify();
                    })),
                ]),
            ),
            setting_row(
                "Mouse side buttons navigate Back / Forward",
                None,
                switch("interaction-mouse-history", prefs.mouse_history).on_click(cx.listener(
                    |inbox, _, _, cx| {
                        inbox.interaction.mouse_history ^= true;
                        inbox.save_interaction();
                        cx.notify();
                    },
                )),
            ),
            setting_row(
                "Phone swipes navigate Back / Forward",
                None,
                switch("interaction-touch-nav", prefs.touch_navigation).on_click(cx.listener(
                    |inbox, _, _, cx| {
                        inbox.interaction.touch_navigation ^= true;
                        inbox.save_interaction();
                        cx.notify();
                    },
                )),
            ),
            setting_row(
                "Phone mail gestures",
                None,
                switch("interaction-mail-gestures", prefs.mail_gestures).on_click(cx.listener(
                    |inbox, _, _, cx| {
                        inbox.interaction.mail_gestures ^= true;
                        inbox.save_interaction();
                        cx.notify();
                    },
                )),
            ),
            disclosure_row(
                "interaction-help-gestures",
                "Mail gestures",
                "Swipe left to archive, right to mark read or unread. Hold to select. Swipes pause while messages are selected.",
                self.settings_pages.interaction_help_mail_gestures,
                |inbox, _, _, cx| {
                    inbox.settings_pages.interaction_help_mail_gestures ^= true;
                    cx.notify();
                },
                cx,
            ),
        ]);

        let shortcuts_header = div()
            .w_full()
            .pt_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .text_size(px(theme::BODY_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette.ink))
                    .child("Keyboard shortcuts"),
            )
            .child(
                compact_button(
                    "interaction-reset-defaults",
                    "Reset interaction defaults",
                    ActionKind::Ghost,
                    true,
                )
                .text_color(rgb(palette.accent))
                .on_click(cx.listener(|inbox, _, _, cx| {
                    inbox.interaction = InteractionPreferences::default();
                    inbox.save_interaction();
                    inbox.settings_pages.shortcut_capture = None;
                    inbox.settings_pages.error = None;
                    inbox.settings_pages.status = Some("Interaction defaults restored.".to_owned());
                    cx.notify();
                })),
            );

        let group_cards = ShortcutGroup::ALL.into_iter().map(|group| {
            let rows: Vec<gpui::AnyElement> = group
                .actions()
                .map(|action| {
                    let is_single =
                        matches!(capture, Some(ShortcutCapture::Single(target)) if *target == action);
                    let sequence_first = match capture {
                        Some(ShortcutCapture::Sequence {
                            action: target,
                            first,
                        }) if *target == action => Some(first.as_deref()),
                        _ => None,
                    };
                    let active = is_single || sequence_first.is_some();
                    let button_text = if let Some(first) = sequence_first {
                        match first {
                            Some(letter) => format!("{} then …", letter.to_ascii_uppercase()),
                            None => "Press two letters…".to_owned(),
                        }
                    } else if is_single {
                        "Press a key…".to_owned()
                    } else {
                        prefs.shortcut_label(action)
                    };

                    let capture_box = keep_pointer_focus(
                        div().id(SharedString::from(format!("shortcut-key-{}", action.id()))),
                    )
                        .h(px(theme::CONTROL_HEIGHT))
                        .min_w(px(56.))
                        .px_2p5()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(theme::CONTROL_RADIUS))
                        .border_1()
                        .border_color(rgb(if active {
                            palette.accent
                        } else {
                            palette.control_border
                        }))
                        .bg(rgb(if active {
                            palette.selected
                        } else {
                            palette.pane
                        }))
                        .font_family(theme::META_FONT)
                        .text_size(px(theme::META_SIZE + 1.))
                        .text_color(rgb(if active {
                            palette.accent
                        } else {
                            palette.ink
                        }))
                        .cursor_pointer()
                        .tab_index(0)
                        .focus(theme::focus_ring)
                        .hover(move |el| {
                            if active {
                                el
                            } else {
                                el.bg(rgb(palette.control_hover))
                            }
                        })
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            inbox.settings_pages.active_field = None;
                            inbox.settings_pages.error = None;
                            inbox.settings_pages.status = None;
                            if matches!(
                                inbox.settings_pages.shortcut_capture,
                                Some(ShortcutCapture::Single(target)) if target == action
                            ) {
                                inbox.settings_pages.shortcut_capture = None;
                            } else {
                                inbox.settings_pages.shortcut_capture =
                                    Some(ShortcutCapture::Single(action));
                            }
                            cx.notify();
                        }))
                        .child(button_text);

                    let sequence_btn = compact_button(
                        SharedString::from(format!("shortcut-seq-{}", action.id())),
                        "Sequence",
                        if sequence_first.is_some() {
                            ActionKind::Primary
                        } else {
                            ActionKind::Secondary
                        },
                        true,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.error = None;
                        inbox.settings_pages.status = None;
                        inbox.settings_pages.shortcut_capture = Some(ShortcutCapture::Sequence {
                            action,
                            first: None,
                        });
                        cx.notify();
                    }));

                    setting_row(
                        action.label(),
                        None,
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_none()
                            .child(capture_box)
                            .child(sequence_btn),
                    )
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_heading(group.label()))
                .child(settings_card(rows))
        })
        .collect::<Vec<_>>();

        let help_card = settings_card(vec![
            disclosure_row(
                "interaction-help-sequences",
                "Sequence shortcuts",
                "Gmail defaults: G then I/T/D/A/S/B opens Inbox/Sent/Drafts/All cached/Pinned/Snoozed. U returns to the list. Choose Sequence and press two letters to customize a sequence. Sequences must finish within 1.5 seconds during use.",
                self.settings_pages.interaction_help_sequences,
                |inbox, _, _, cx| {
                    inbox.settings_pages.interaction_help_sequences ^= true;
                    cx.notify();
                },
                cx,
            ),
            disclosure_row(
                "interaction-help-fixed",
                "System and fixed shortcuts",
                "Fixed shortcuts: Ctrl/Cmd +, − and 0 resize or reset text. Page Up/Down selects the previous/next email. Enter also opens with the default O binding. Escape closes email or dialogs; Tab moves focus; 0–9 filters accounts. On Mac, Cmd+[ and Cmd+] go Back and Forward.",
                self.settings_pages.interaction_help_fixed,
                |inbox, _, _, cx| {
                    inbox.settings_pages.interaction_help_fixed ^= true;
                    cx.notify();
                },
                cx,
            ),
        ]);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(general_card)
            .child(shortcuts_header)
            .children(group_cards)
            .child(help_card)
    }
}
