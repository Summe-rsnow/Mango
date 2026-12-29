//! Virtualized series and chapter card/row primitives (zero per-row local signals).

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use super::{
    BorderRole, ControlRole, MotionToken, PRESS_ICON_SCALE, RadiusTier, SurfaceRole, TextRole,
    border_color, control_color, effective_duration_for, effective_scale, focus_ring, icons,
    radius_tier, surface_color, text_color_role,
};

/// Interactive cover/footer press surface inside a virtualized SeriesCard (`L02`).
pub fn series_card_button<M>(
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y_label)
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
}

/// 44pt+ compact/mobile touch action trigger on a SeriesCard (`L02`).
pub fn series_card_touch_action_button<M>(
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    base_button()
        .test_id("library-card-action-btn")
        .on_press(on_press)
        .accessibility_label(a11y_label)
        .absolute()
        .bottom(px(2.0))
        .right(px(2.0))
        .w(px(44.0))
        .h(px(44.0))
        .items_center()
        .justify_center()
        .active(|s| s.scale(move || effective_scale(PRESS_ICON_SCALE)))
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(focus_ring)
        .child(
            view()
                .w(px(28.0))
                .h(px(28.0))
                .rounded_full()
                .border_1()
                .border_color(move || border_color(BorderRole::Subtle))
                .bg(move || surface_color(SurfaceRole::Raised).opacity(0.92))
                .items_center()
                .justify_center()
                .child(icons::svg_icon(icons::MORE_HORIZONTAL, 15.0, move || {
                    text_color_role(TextRole::Primary)
                })),
        )
}

/// Virtualized novel chapter row (`L06`) with semantic roles, `H` hover wash, `I` selection,
/// `.tabular_nums()`, and zero per-row press scale or local signals.
pub fn novel_chapter_row<M>(
    row_h: f32,
    is_current: impl Fn() -> bool + Copy + 'static,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .on_press(on_press)
        .selected(is_current)
        .accessibility_label(a11y_label)
        .w_full()
        .h(px(row_h))
        .px_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2p5()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || {
            if is_current() {
                theme().primary
            } else {
                border_color(BorderRole::Subtle)
            }
        })
        .bg(move || {
            if is_current() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Raised)
            }
        })
        .hover(move |s| {
            s.bg(move || {
                if is_current() {
                    control_color(ControlRole::Selected)
                } else {
                    surface_color(SurfaceRole::Inset)
                }
            })
            .border_color(move || border_color(BorderRole::Focus))
        })
        .active(|s| s.bg(move || control_color(ControlRole::Pressed)))
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
}

/// Virtualized comic chapter tile (`L06`) with semantic roles, active-chapter highlight,
/// `H` hover border/wash, `.tabular_nums()`, and zero per-row local signals.
pub fn comic_chapter_card<M>(
    is_current: impl Fn() -> bool + Copy + 'static,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    base_button()
        .on_press(on_press)
        .selected(is_current)
        .accessibility_label(a11y_label)
        .w_full()
        .h(px(200.0))
        .overflow_hidden()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || {
            if is_current() {
                theme().primary
            } else {
                border_color(BorderRole::Subtle)
            }
        })
        .bg(move || {
            if is_current() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Raised)
            }
        })
        .hover(move |s| {
            s.border_color(move || border_color(BorderRole::Focus))
                .bg(move || {
                    if is_current() {
                        control_color(ControlRole::Selected)
                    } else {
                        surface_color(SurfaceRole::Inset)
                    }
                })
        })
        .active(|s| s.bg(move || control_color(ControlRole::Pressed)))
        .transition_colors()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring)
}
