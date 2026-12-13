//! Shared GPUI interface primitives backed by `theme` tokens.
//!
//! Every view (inbox, reader, composer, Settings, work pages) should compose
//! buttons, icon controls, segmented tabs, switches, cards and text rows from
//! this module so spacing, radii and focus behavior stay uniform.

use std::{f32::consts::FRAC_PI_2, f32::consts::PI, time::Duration};

use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, ElementId, FocusHandle, FontWeight,
    IntoElement, MouseButton, SharedString, Stateful, Transformation, Window, div,
    ease_out_quint, prelude::*, px, radians, rgb,
};

use crate::theme;

/// Keeps keyboard focus where it was when a pointer presses a control, so a
/// mouse click never leaves a keyboard focus outline behind.
pub(crate) fn keep_pointer_focus<T: InteractiveElement>(element: T) -> T {
    element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// Floating tooltip bubble inset below the pointer so it clears neighboring controls.
pub(crate) struct ControlTooltip(pub(crate) &'static str);

impl Render for ControlTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pt(px(theme::TOOLTIP_OFFSET)).child(
            theme::menu_shadow(div())
                .px_2()
                .py_1()
                .rounded(px(theme::TOOLTIP_RADIUS))
                .bg(rgb(theme::palette().raised))
                .text_color(rgb(theme::palette().ink))
                .text_size(px(theme::PREVIEW_SIZE))
                .whitespace_nowrap()
                .border_1()
                .border_color(rgb(theme::palette().quiet_border))
                .child(self.0),
        )
    }
}

/// Base geometry for quiet inline controls; reserves a transparent 1px border
/// so keyboard focus swaps color without shifting layout.
pub(crate) fn control_base(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .h(px(theme::CONTROL_HEIGHT))
        .flex()
        .items_center()
        .text_size(px(theme::LABEL_SIZE))
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .when(!label.is_empty(), |button| button.child(label))
}

/// Quiet inline button with a soft hover fill.
pub(crate) fn control(id: &'static str, label: &'static str) -> Stateful<Div> {
    control_base(id, label).hover(|button| {
        button
            .bg(rgb(theme::palette().selected))
            .text_color(rgb(theme::palette().ink))
    })
}

/// Keyboard-focusable variant of `control`.
pub(crate) fn focused_control(
    id: &'static str,
    label: &'static str,
    focus: &FocusHandle,
) -> Stateful<Div> {
    control(id, label)
        .track_focus(focus)
        .focus(theme::focus_ring)
}

/// Quiet icon-only button without a resting border, with hover wash and tooltip.
pub(crate) fn icon_button(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
) -> Stateful<Div> {
    keep_pointer_focus(control_base(id, ""))
        .p_0()
        .size(px(theme::CONTROL_HEIGHT))
        .flex_none()
        .justify_center()
        .text_color(rgb(theme::palette().muted))
        .hover(|button| {
            button
                .bg(rgb(theme::palette().control_hover))
                .text_color(rgb(theme::palette().ink))
        })
        .tab_index(0)
        .focus(theme::focus_ring)
        .child(theme::icon(icon))
        .tooltip(move |_, cx| cx.new(|_| ControlTooltip(label)).into())
}

/// Quiet secondary text action button (subtle fill on hover, no harsh resting outline).
pub(crate) fn text_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(control_base(id, label))
        .px_3()
        .bg(rgb(palette.soft))
        .text_color(rgb(palette.ink))
        .hover(|button| button.bg(rgb(palette.control_hover)))
        .tab_index(0)
        .focus(theme::focus_ring)
}

#[derive(Clone, Copy)]
pub(crate) enum ActionKind {
    Primary,
    Secondary,
    Ghost,
}

/// Labelled form action button: filled primary, quiet tonal secondary, or borderless ghost.
pub(crate) fn action_button(
    id: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    kind: ActionKind,
    enabled: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    let (bg, ink, hover, radius) = match kind {
        ActionKind::Primary => (
            Some(palette.primary),
            palette.primary_ink,
            palette.primary_hover,
            theme::PRIMARY_RADIUS,
        ),
        ActionKind::Secondary => (
            Some(palette.soft),
            palette.ink,
            palette.control_hover,
            theme::CONTROL_RADIUS,
        ),
        ActionKind::Ghost => (
            None,
            palette.nav_ink,
            palette.selected,
            theme::CONTROL_RADIUS,
        ),
    };
    div()
        .id(id)
        .h(px(theme::FIELD_HEIGHT))
        .px_4()
        .flex()
        .items_center()
        .rounded(px(radius))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(px(theme::LABEL_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(ink))
        .when_some(bg, |button, bg| button.bg(rgb(bg)))
        .track_focus(focus)
        .focus(theme::focus_ring)
        .child(label)
        .map(|button| {
            if enabled {
                keep_pointer_focus(button)
                    .cursor_pointer()
                    .hover(move |button| button.bg(rgb(hover)))
            } else {
                button.opacity(0.55).cursor_default()
            }
        })
}

/// Compact inline action button for Settings cards, editors and Agent review.
/// Uses tonal secondary fill with no resting border and `PRIMARY_RADIUS` for primary actions.
pub(crate) fn compact_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ActionKind,
    enabled: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    let (bg, ink, hover, radius) = match kind {
        ActionKind::Primary => (
            Some(palette.primary),
            palette.primary_ink,
            palette.primary_hover,
            theme::PRIMARY_RADIUS,
        ),
        ActionKind::Secondary => (
            Some(palette.soft),
            palette.ink,
            palette.control_hover,
            theme::CONTROL_RADIUS,
        ),
        ActionKind::Ghost => (
            None,
            palette.nav_ink,
            palette.selected,
            theme::CONTROL_RADIUS,
        ),
    };
    div()
        .id(id.into())
        .h(px(theme::CONTROL_HEIGHT))
        .px_3()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(px(theme::PREVIEW_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(ink))
        .when_some(bg, |button, bg| button.bg(rgb(bg)))
        .tab_index(0)
        .focus(theme::focus_ring)
        .child(label.into())
        .map(|button| {
            if enabled {
                keep_pointer_focus(button)
                    .cursor_pointer()
                    .hover(move |button| button.bg(rgb(hover)))
            } else {
                button.opacity(0.55).cursor_default()
            }
        })
}

/// Compact pill badge for status labels and scopes.
pub(crate) fn status_pill(label: impl Into<SharedString>, active: bool) -> Div {
    let palette = theme::palette();
    div()
        .h(px(22.))
        .px_2()
        .flex_none()
        .flex()
        .items_center()
        .rounded_full()
        .bg(rgb(if active {
            palette.selected
        } else {
            palette.soft
        }))
        .text_size(px(theme::META_SIZE + 1.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if active {
            palette.accent
        } else {
            palette.muted
        }))
        .child(label.into())
}

/// Selectable chip for multi-select category/scope filters in Settings.
pub(crate) fn toggle_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .h(px(theme::CONTROL_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(if selected {
            rgb(palette.accent).into()
        } else {
            gpui::transparent_black()
        })
        .bg(rgb(if selected {
            palette.selected
        } else {
            palette.soft
        }))
        .text_size(px(theme::PREVIEW_SIZE))
        .font_weight(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if selected { palette.ink } else { palette.muted }))
        .hover(move |chip| {
            if selected {
                chip
            } else {
                chip.bg(rgb(palette.control_hover))
                    .text_color(rgb(palette.ink))
            }
        })
        .cursor_pointer()
        .tab_index(0)
        .focus(theme::focus_ring)
        .child(label.into())
}

/// Sub-section heading inside Settings pages.
pub(crate) fn section_heading(title: &'static str) -> Div {
    let palette = theme::palette();
    div()
        .pt_2()
        .text_size(px(theme::PREVIEW_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(title)
}

/// Inline status or error feedback banner for Settings and Agent review.
pub(crate) fn feedback_banner(message: impl Into<SharedString>, is_error: bool) -> Div {
    let palette = theme::palette();
    let ink = if is_error {
        palette.danger
    } else {
        palette.accent
    };
    div()
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(rgb(if is_error {
            palette.danger
        } else {
            palette.rule
        }))
        .bg(rgb(palette.raised))
        .text_size(px(theme::PREVIEW_SIZE))
        .text_color(rgb(ink))
        .child(message.into())
}

/// Compact mono count label for sidebar rows, tabs and section headings.
pub(crate) fn count_badge(count: usize) -> Div {
    div()
        .flex_none()
        .font_family(theme::META_FONT)
        .text_size(px(theme::META_SIZE))
        .text_color(rgb(theme::palette().muted))
        .child(count.to_string())
}

/// Plain muted shortcut hint without a keycap border or background.
#[allow(dead_code)]
pub(crate) fn shortcut_hint(key: SharedString) -> Div {
    div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .font_family(theme::META_FONT)
        .text_size(px(theme::META_SIZE))
        .text_color(rgb(theme::palette().muted))
        .child(key)
}

/// On/off toggle switch; knob sits right and track fills with accent when on.
pub(crate) fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .flex_none()
        .w(px(theme::SWITCH_WIDTH))
        .h(px(theme::SWITCH_HEIGHT))
        .p(px(2.))
        .flex()
        .items_center()
        .when(on, |track| track.justify_end())
        .rounded_full()
        .bg(rgb(if on {
            palette.primary
        } else {
            palette.control_border
        }))
        .cursor_pointer()
        .tab_index(0)
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(theme::focus_ring)
        .child(div().size(px(14.)).rounded_full().bg(rgb(if on {
            palette.primary_ink
        } else {
            palette.pane
        })))
}

/// Container for mutually exclusive segmented options (Settings and work pages).
pub(crate) fn segmented_group(children: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    let palette = theme::palette();
    div()
        .flex()
        .flex_none()
        .p(px(2.))
        .gap_0p5()
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(rgb(palette.rule))
        .bg(rgb(if theme::is_dark() {
            palette.pane
        } else {
            palette.soft
        }))
        .children(children)
}

/// One option inside `segmented_group`, with optional trailing mono count.
pub(crate) fn segment_tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: Option<usize>,
    active: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .h(px(theme::TAB_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(theme::SEGMENT_RADIUS))
        .text_size(px(theme::LABEL_SIZE))
        .cursor_pointer()
        .tab_index(0)
        .border_1()
        .border_color(gpui::transparent_black())
        .focus(theme::focus_ring)
        .when(active, |tab| {
            tab.bg(rgb(if theme::is_dark() {
                palette.soft
            } else {
                palette.raised
            }))
            .border_color(rgb(if theme::is_dark() {
                palette.quiet_border
            } else {
                palette.rule
            }))
            .text_color(rgb(palette.ink))
            .font_weight(FontWeight::MEDIUM)
            .shadow_sm()
        })
        .when(!active, |tab| {
            tab.text_color(rgb(palette.muted))
                .hover(|tab| tab.text_color(rgb(palette.ink)))
        })
        .child(label.into())
        .when_some(count, |tab, count| tab.child(count_badge(count)))
}

/// Grouped hairline-separated card shared across Settings and workspace pages.
pub(crate) fn card(rows: Vec<AnyElement>) -> Div {
    let palette = theme::palette();
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(theme::CARD_RADIUS))
        .border_1()
        .border_color(rgb(palette.rule))
        .bg(rgb(palette.raised))
        .overflow_hidden()
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .w_full()
                .when(index > 0, |row| {
                    row.border_t_1().border_color(rgb(palette.rule))
                })
                .child(row)
        }))
}

/// Standard two-column Settings row: title + optional description on the left, control on the right.
pub(crate) fn setting_row(
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    control: impl IntoElement,
) -> AnyElement {
    let palette = theme::palette();
    div()
        .w_full()
        .min_h(px(52.))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .gap_4()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(label.into()),
                )
                .when_some(detail, |text, detail| {
                    text.child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(detail),
                    )
                }),
        )
        .child(control)
        .into_any_element()
}

/// Single-line ellipsized text. GPUI caches a `nowrap` text measure from its first
/// layout probe, so `line_clamp(1)` keeps the ellipsis at the actual width.
pub(crate) fn text_line(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .line_clamp(1)
        .text_size(px(size))
        .text_color(rgb(color))
        .child(text.into())
}

const DISCLOSURE_ANIMATION_MS: u64 = 160;
const DROPDOWN_ANIMATION_MS: u64 = 140;

/// Smoothly fades and settles a newly revealed dropdown menu or disclosure body.
pub(crate) fn animated_reveal(
    id: impl Into<ElementId>,
    child: impl IntoElement,
) -> AnyElement {
    div()
        .w_full()
        .child(child)
        .with_animation(
            id,
            Animation::new(Duration::from_millis(DISCLOSURE_ANIMATION_MS))
                .with_easing(ease_out_quint()),
            |el, delta| el.opacity(0.2 + 0.8 * delta).mt(px(-4. * (1. - delta))),
        )
        .into_any_element()
}

/// Chevron icon for expandable disclosures: points right at rest and smoothly
/// rotates 90 degrees downward when expanded.
pub(crate) fn disclosure_chevron(
    id: impl Into<ElementId>,
    open: bool,
    color: u32,
) -> AnyElement {
    if open {
        theme::icon("chevron-right")
            .size(px(12.))
            .text_color(rgb(color))
            .with_animation(
                id,
                Animation::new(Duration::from_millis(DISCLOSURE_ANIMATION_MS))
                    .with_easing(ease_out_quint()),
                |icon, delta| icon.with_transformation(Transformation::rotate(radians(FRAC_PI_2 * delta))),
            )
            .into_any_element()
    } else {
        theme::icon("chevron-right")
            .size(px(12.))
            .text_color(rgb(color))
            .into_any_element()
    }
}

/// Chevron icon for dropdown triggers: points down at rest and smoothly
/// rotates 180 degrees upward when open.
pub(crate) fn dropdown_chevron(
    id: impl Into<ElementId>,
    open: bool,
    color: u32,
) -> AnyElement {
    if open {
        theme::icon("chevron")
            .size(px(12.))
            .text_color(rgb(color))
            .with_animation(
                id,
                Animation::new(Duration::from_millis(DROPDOWN_ANIMATION_MS))
                    .with_easing(ease_out_quint()),
                |icon, delta| icon.with_transformation(Transformation::rotate(radians(PI * delta))),
            )
            .into_any_element()
    } else {
        theme::icon("chevron")
            .size(px(12.))
            .text_color(rgb(color))
            .into_any_element()
    }
}

/// Select/dropdown trigger button with clear resting border, surface fill,
/// hover elevation, and trailing animated chevron affordance.
pub(crate) fn dropdown_trigger(
    id: impl Into<ElementId>,
    chevron_id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    open: bool,
    enabled: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    let chevron_color = if open { palette.accent } else { palette.muted };
    div()
        .id(id.into())
        .h(px(theme::CONTROL_HEIGHT))
        .min_w(px(136.))
        .px_3()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(px(theme::CONTROL_RADIUS))
        .border_1()
        .border_color(rgb(if open {
            palette.accent
        } else {
            palette.rule
        }))
        .bg(rgb(if open {
            palette.selected
        } else {
            palette.soft
        }))
        .text_size(px(theme::LABEL_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.ink))
        .tab_index(0)
        .focus(theme::focus_ring)
        .child(div().truncate().child(label.into()))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(dropdown_chevron(chevron_id, open, chevron_color)),
        )
        .map(|button| {
            if enabled {
                keep_pointer_focus(button).cursor_pointer().hover(move |button| {
                    button
                        .bg(rgb(if open {
                            palette.selected
                        } else {
                            palette.control_hover
                        }))
                        .border_color(rgb(if open {
                            palette.accent
                        } else {
                            palette.control_border
                        }))
                })
            } else {
                button.opacity(0.55).cursor_default()
            }
        })
}

/// Elevated dropdown menu container with shadow and smooth reveal animation.
pub(crate) fn dropdown_menu(
    id: impl Into<ElementId>,
    items: Vec<AnyElement>,
) -> AnyElement {
    let palette = theme::palette();
    animated_reveal(
        id,
        theme::menu_shadow(div())
            .w_full()
            .p_1()
            .rounded(px(theme::CARD_RADIUS))
            .border_1()
            .border_color(rgb(palette.quiet_border))
            .bg(rgb(palette.raised))
            .flex()
            .flex_col()
            .gap_0p5()
            .children(items),
    )
}

/// Selectable option row inside `dropdown_menu` with hover highlight and active check.
pub(crate) fn dropdown_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .w_full()
        .px_2p5()
        .py_1p5()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .rounded(px(theme::SEGMENT_RADIUS))
        .border_1()
        .border_color(gpui::transparent_black())
        .tab_index(0)
        .focus(theme::focus_ring)
        .cursor_pointer()
        .bg(if selected {
            rgb(palette.selected).into()
        } else {
            gpui::transparent_black()
        })
        .hover(move |row| {
            row.bg(rgb(if selected {
                palette.selected
            } else {
                palette.control_hover
            }))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(if selected {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(palette.ink))
                        .child(label.into()),
                )
                .when_some(detail, |col, detail| {
                    col.child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(detail),
                    )
                }),
        )
        .when(selected, |row| {
            row.child(
                theme::icon("check")
                    .size(px(14.))
                    .flex_none()
                    .text_color(rgb(palette.accent)),
            )
        })
}

/// Interactive expandable disclosure row header with clear hover affordance,
/// optional trailing action hint, and an animated chevron badge.
#[allow(dead_code)]
pub(crate) fn disclosure_header(
    id: impl Into<ElementId>,
    chevron_id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    trailing_label: Option<SharedString>,
    open: bool,
) -> Stateful<Div> {
    let palette = theme::palette();
    keep_pointer_focus(div().id(id.into()))
        .w_full()
        .min_h(px(52.))
        .px_4()
        .py_2()
        .flex()
        .items_center()
        .gap_3()
        .cursor_pointer()
        .tab_index(0)
        .focus(theme::focus_ring)
        .bg(if open {
            rgb(palette.soft).into()
        } else {
            gpui::transparent_black()
        })
        .hover(move |row| row.bg(rgb(palette.control_hover)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(theme::LABEL_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(palette.ink))
                        .child(label.into()),
                )
                .when_some(detail, |text, detail| {
                    text.child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(detail),
                    )
                }),
        )
        .when_some(trailing_label, |row, hint| {
            row.child(
                div()
                    .flex_none()
                    .text_size(px(theme::PREVIEW_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if open { palette.accent } else { palette.muted }))
                    .child(hint),
            )
        })
        .child(
            div()
                .size(px(22.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(theme::CONTROL_RADIUS))
                .border_1()
                .border_color(rgb(if open {
                    palette.accent
                } else {
                    palette.rule
                }))
                .bg(rgb(if open {
                    palette.selected
                } else {
                    palette.soft
                }))
                .child(disclosure_chevron(
                    chevron_id,
                    open,
                    if open { palette.accent } else { palette.muted },
                )),
        )
}

/// Animated expandable disclosure body panel inside a Settings card.
pub(crate) fn disclosure_body(
    id: impl Into<ElementId>,
    content: impl IntoElement,
) -> AnyElement {
    let palette = theme::palette();
    animated_reveal(
        id,
        div()
            .w_full()
            .px_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(palette.rule))
            .bg(rgb(palette.soft))
            .child(content),
    )
}
