//! Desktop buttons, menu triggers, and sort controls built on Bento semantic tokens.

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use super::{
    BorderRole, ControlRole, MotionToken, PRESS_SCALE, RadiusTier, SurfaceRole, TextRole,
    border_color, color, control_color, cover_image, effective_duration_for, effective_scale,
    focus_ring, icons, radius_tier, surface_color, text_color_role,
};

/// Desktop sidebar language switcher pill (`L09`) with semantic roles, `P`/`H`, and `focus_ring`.
pub fn locale_pill_button(
    label: impl IntoReactive<SharedString>,
    value_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y_label = label.clone().map(Some);
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y_label)
        .w_full()
        .h(px(34.0))
        .px(px(10.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised))
        .hover(|s| {
            s.bg(move || control_color(ControlRole::Hover))
                .border_color(move || border_color(BorderRole::Focus))
        })
        .active(|s| {
            s.bg(move || control_color(ControlRole::Pressed))
                .scale(move || effective_scale(PRESS_SCALE))
        })
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icons::svg_icon(icons::GLOBE, 14.0, move || {
                    text_color_role(TextRole::Secondary)
                }))
                .child(
                    text(label)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || text_color_role(TextRole::Primary)),
                ),
        )
        .child(
            text(value_label)
                .text_xs()
                .text_color(move || text_color_role(TextRole::Secondary)),
        )
}

/// Cover picker candidate thumbnail tile (`L08`) with reactive `P`/`H` motion and `focus_ring`.
pub fn cover_candidate_tile(
    a11y_label: impl IntoReactive<SharedString>,
    image_path: impl Fn() -> Option<String> + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let a11y_label = a11y_label.into_reactive().map(Some);
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y_label)
        .w(px(112.0))
        .h(px(156.0))
        .overflow_hidden()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised))
        .hover(|s| s.border_color(move || border_color(BorderRole::Focus)))
        .active(|s| s.scale(move || effective_scale(PRESS_SCALE)))
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(cover_image(image_path, ResizeMode::Cover))
}

/// Detail toolbar favorite toggle pill (`L05`) with distinct selected/hover/focus states.
pub fn detail_favorite_button(
    is_mobile: bool,
    is_fav: impl Fn() -> bool + Copy + 'static,
    a11y_label: impl IntoReactive<SharedString>,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let a11y_label = a11y_label.into_reactive().map(Some);
    base_button()
        .on_press(on_press)
        .selected(is_fav)
        .accessibility_label(a11y_label)
        .h(px(if is_mobile { 44.0 } else { 30.0 }))
        .px_2p5()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || {
            if is_fav() {
                theme().primary
            } else {
                border_color(BorderRole::Subtle)
            }
        })
        .bg(move || {
            if is_fav() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Base)
            }
        })
        .hover(move |s| {
            s.bg(move || control_color(ControlRole::Hover))
                .border_color(move || border_color(BorderRole::Focus))
        })
        .active(|s| {
            s.bg(move || control_color(ControlRole::Pressed))
                .scale(move || effective_scale(PRESS_SCALE))
        })
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icons::STAR_FILLED, 14.0, move || {
            if is_fav() {
                color("star-active")
            } else {
                text_color_role(TextRole::Secondary).opacity(0.55)
            }
        }))
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if is_fav() {
                        theme().accent_foreground
                    } else {
                        text_color_role(TextRole::Primary)
                    }
                }),
        )
}

/// Detail hero cover-edit scrim button (`L04`) active during inline edit mode.
pub fn cover_edit_scrim_button(
    is_mobile: bool,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y_label = label.clone().map(Some);
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y_label)
        .absolute()
        .inset_0()
        .min_h(px(if is_mobile { 44.0 } else { 32.0 }))
        .items_center()
        .justify_center()
        .gap_1p5()
        .bg(move || color("scrim"))
        .hover(|s| s.opacity(0.95))
        .active(|s| s.opacity(0.85))
        .transition_opacity()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icons::CAMERA, 24.0, move || {
            theme().primary_foreground
        }))
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        )
}

/// Keyboard-focusable dropdown trigger button used inside the Library bulk BatchBar (`L03`).
pub fn batch_menu_trigger(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y_label = label.clone().map(Some);
    base_button()
        .accessibility_label(a11y_label)
        .h(px(28.0))
        .px(px(10.0))
        .flex_row()
        .items_center()
        .gap_1()
        .rounded(move || radius_tier(RadiusTier::Sm))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Base))
        .hover(|s| {
            s.bg(move || control_color(ControlRole::Hover))
                .border_color(move || border_color(BorderRole::Focus))
        })
        .active(|s| s.bg(move || control_color(ControlRole::Pressed)))
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || text_color_role(TextRole::Primary)),
        )
        .child(icons::svg_icon(icons::CHEVRON_DOWN, 12.0, move || {
            text_color_role(TextRole::Secondary)
        }))
}

/// Sort chip button displaying localized label and SVG arrow indicator when active.
pub fn sort_chip_button(
    is_active: impl Fn() -> bool + Copy + 'static,
    is_asc: impl Fn() -> bool + Copy + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y = label.clone().map(Some);
    base_button()
        .on_press(on_press)
        .selected(is_active)
        .accessibility_label(a11y)
        .h(px(28.0))
        .px_2p5()
        .flex_row()
        .items_center()
        .gap_1()
        .rounded(move || radius_tier(RadiusTier::Sm))
        .bg(move || {
            if is_active() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Base).opacity(0.0)
            }
        })
        .hover(move |s| {
            s.bg(move || {
                if is_active() {
                    control_color(ControlRole::Selected)
                } else {
                    control_color(ControlRole::Hover)
                }
            })
        })
        .active(|s| s.bg(move || control_color(ControlRole::Pressed)))
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if is_active() {
                        theme().accent_foreground
                    } else {
                        text_color_role(TextRole::Secondary)
                    }
                }),
        )
        .child(when(is_active, move || {
            view()
                .child(when(is_asc, || {
                    icons::svg_icon(icons::ARROW_UP, 12.0, move || theme().accent_foreground)
                }))
                .child(when(
                    move || !is_asc(),
                    || icons::svg_icon(icons::ARROW_DOWN, 12.0, move || theme().accent_foreground),
                ))
        }))
}

/// Overflow menu trigger button (`⋯`) for desktop Detail toolbar.
pub fn more_menu_trigger(a11y_label: impl IntoReactive<SharedString>) -> impl IntoElement {
    let a11y = a11y_label.into_reactive().map(Some);
    base_button()
        .accessibility_label(a11y)
        .w(px(30.0))
        .h(px(30.0))
        .items_center()
        .justify_center()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Base))
        .hover(|s| {
            s.bg(move || control_color(ControlRole::Hover))
                .border_color(move || border_color(BorderRole::Focus))
        })
        .active(|s| s.bg(move || control_color(ControlRole::Pressed)))
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icons::MORE_HORIZONTAL, 16.0, move || {
            text_color_role(TextRole::Primary)
        }))
}
