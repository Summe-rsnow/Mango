//! Touch-sized (`48dp`) mobile buttons, bottom-sheet options, and toolbar triggers.

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use super::{
    BorderRole, ButtonKind, ControlRole, MotionToken, PRESS_ICON_SCALE, PRESS_SCALE, RadiusTier,
    SurfaceRole, TextRole, border_color, color, control_color, effective_duration_for,
    effective_scale, focus_ring, icons, radius_tier, surface_color, text_color_role,
};

/// Real `48dp` clickable button for mobile CTAs, BatchBar actions, and dialogs.
pub fn touch_action_button(
    kind: ButtonKind,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y = label.clone().map(Some);
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y)
        .min_h(px(48.0))
        .px_4()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || match kind {
            ButtonKind::Primary => theme().primary,
            ButtonKind::Destructive => theme().destructive,
            ButtonKind::Secondary => border_color(BorderRole::Subtle),
            ButtonKind::Ghost => border_color(BorderRole::Subtle).opacity(0.0),
        })
        .bg(move || match kind {
            ButtonKind::Primary => theme().primary,
            ButtonKind::Destructive => theme().destructive,
            ButtonKind::Secondary => surface_color(SurfaceRole::Raised),
            ButtonKind::Ghost => surface_color(SurfaceRole::Base).opacity(0.0),
        })
        .hover(move |s| s.opacity(0.92))
        .active(|s| s.opacity(0.84).scale(move || effective_scale(PRESS_SCALE)))
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(focus_ring)
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || match kind {
                    ButtonKind::Primary => theme().primary_foreground,
                    ButtonKind::Destructive => color("destructive-foreground"),
                    ButtonKind::Secondary | ButtonKind::Ghost => text_color_role(TextRole::Primary),
                }),
        )
}

/// Real `48dp` clickable button with an SVG icon for mobile CTAs and Settings actions.
pub fn touch_action_with_icon(
    kind: ButtonKind,
    icon_svg: &'static str,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y = label.clone().map(Some);
    base_button()
        .on_press(on_press)
        .accessibility_label(a11y)
        .min_h(px(48.0))
        .px_4()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || match kind {
            ButtonKind::Primary => theme().primary,
            ButtonKind::Destructive => theme().destructive,
            ButtonKind::Secondary => border_color(BorderRole::Subtle),
            ButtonKind::Ghost => border_color(BorderRole::Subtle).opacity(0.0),
        })
        .bg(move || match kind {
            ButtonKind::Primary => theme().primary,
            ButtonKind::Destructive => theme().destructive,
            ButtonKind::Secondary => surface_color(SurfaceRole::Raised),
            ButtonKind::Ghost => surface_color(SurfaceRole::Base).opacity(0.0),
        })
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.84).scale(move || effective_scale(PRESS_SCALE)))
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icon_svg, 16.0, move || match kind {
            ButtonKind::Primary => theme().primary_foreground,
            ButtonKind::Destructive => color("destructive-foreground"),
            ButtonKind::Secondary | ButtonKind::Ghost => text_color_role(TextRole::Primary),
        }))
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || match kind {
                    ButtonKind::Primary => theme().primary_foreground,
                    ButtonKind::Destructive => color("destructive-foreground"),
                    ButtonKind::Secondary | ButtonKind::Ghost => text_color_role(TextRole::Primary),
                }),
        )
}

/// Real `48dp` clickable option button inside structured mobile bottom sheets.
pub fn sheet_option_button(
    is_active: impl Fn() -> bool + Copy + 'static,
    trailing_icon: Option<&'static str>,
    leading_icon: Option<&'static str>,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y = label.clone().map(Some);
    let mut btn = base_button()
        .on_press(on_press)
        .selected(is_active)
        .accessibility_label(a11y)
        .min_h(px(48.0))
        .px_3p5()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || {
            if is_active() {
                theme().primary
            } else {
                border_color(BorderRole::Subtle)
            }
        })
        .bg(move || {
            if is_active() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Raised)
            }
        })
        .active(|s| {
            s.bg(move || control_color(ControlRole::Pressed))
                .scale(move || effective_scale(PRESS_SCALE))
        })
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Hover))
        .focus_visible(focus_ring);
    if let Some(svg) = leading_icon {
        btn = btn.child(icons::svg_icon(svg, 15.0, move || {
            if is_active() {
                theme().accent_foreground
            } else {
                text_color_role(TextRole::Secondary)
            }
        }));
    }
    btn = btn.child(
        text(label)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || {
                if is_active() {
                    theme().accent_foreground
                } else {
                    text_color_role(TextRole::Primary)
                }
            }),
    );
    if let Some(svg) = trailing_icon {
        btn = btn.child(when(is_active, move || {
            icons::svg_icon(svg, 14.0, move || theme().accent_foreground)
        }));
    }
    btn
}

/// Compact `48dp` mobile filter icon trigger with optional active indicator dot.
pub fn mobile_filter_trigger(
    is_active: impl Fn() -> bool + Copy + 'static,
    a11y_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let a11y = a11y_label.into_reactive().map(Some);
    base_button()
        .test_id("library-filter-drawer-btn")
        .on_press(on_press)
        .accessibility_label(a11y)
        .relative()
        .w(px(48.0))
        .h(px(48.0))
        .items_center()
        .justify_center()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || {
            if is_active() {
                theme().primary
            } else {
                border_color(BorderRole::Subtle)
            }
        })
        .bg(move || {
            if is_active() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Raised)
            }
        })
        .active(|s| {
            s.bg(move || control_color(ControlRole::Pressed))
                .scale(move || effective_scale(PRESS_ICON_SCALE))
        })
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icons::FILTER, 18.0, move || {
            if is_active() {
                theme().accent_foreground
            } else {
                text_color_role(TextRole::Primary)
            }
        }))
        .child(when(is_active, || {
            view()
                .absolute()
                .top(px(8.0))
                .right(px(8.0))
                .w(px(7.0))
                .h(px(7.0))
                .rounded_full()
                .bg(move || theme().primary)
        }))
}

/// Minimal `48x48dp` icon-only button for mobile toolbar rows.
pub fn mobile_toolbar_icon_button(
    icon_svg: &'static str,
    is_active: impl Fn() -> bool + Copy + 'static,
    a11y_label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let a11y = a11y_label.into_reactive().map(Some);
    base_button()
        .on_press(on_press)
        .selected(is_active)
        .accessibility_label(a11y)
        .w(px(48.0))
        .h(px(48.0))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || {
            if is_active() {
                control_color(ControlRole::Selected)
            } else {
                surface_color(SurfaceRole::Base).opacity(0.0)
            }
        })
        .active(|s| {
            s.bg(move || control_color(ControlRole::Pressed))
                .scale(move || effective_scale(PRESS_ICON_SCALE))
        })
        .transition()
        .ease_out()
        .duration(move || effective_duration_for(MotionToken::Press))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icon_svg, 20.0, move || {
            if is_active() {
                color("star-active")
            } else {
                text_color_role(TextRole::Primary)
            }
        }))
}
