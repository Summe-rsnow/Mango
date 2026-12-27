//! Mango UI design system layer built on `bento::ui`, `bento::motion`, and semantic `theme()` tokens.

pub mod icons;

pub use bento::motion::{
    MotionToken, NAVIGATION_MS, NAVIGATION_SHIFT_PT, PRESS_ICON_SCALE, PRESS_SCALE,
    effective_duration_for, effective_scale, is_reduced_motion, layout_animation,
    shared_element_transition, trigger_layout_animation,
};
pub use bento::ui::color;
pub use bento::ui::*;

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::store;

/// Reactive bilingual lookup for UI copy key `key`.
pub fn t(key: &'static str) -> &'static str {
    crate::i18n::t(store::locale(), key)
}

/// Maps a [`ReadingStatus`] to its localized text label.
pub fn status_label(status: ReadingStatus) -> &'static str {
    match status {
        ReadingStatus::None => t("EditStatusNone"),
        ReadingStatus::WantToRead => t("EditStatusWantToRead"),
        ReadingStatus::Completed => t("EditStatusCompleted"),
        ReadingStatus::OnHold => t("EditStatusOnHold"),
    }
}

/// Maps a [`ReadingStatus`] to its semantic [`ValueTone`].
pub fn status_tone(status: ReadingStatus) -> ValueTone {
    match status {
        ReadingStatus::WantToRead => ValueTone::Info,
        ReadingStatus::Completed => ValueTone::Ok,
        ReadingStatus::OnHold => ValueTone::Warn,
        ReadingStatus::None => ValueTone::Neutral,
    }
}

/// Renders a localized status badge combining text and semantic tone.
pub fn status_badge_for(status: ReadingStatus) -> impl IntoElement {
    status_badge(move || status_label(status), move || status_tone(status))
}

/// Renders a reactive localized status badge for recycled cells (zero per-row signals).
pub fn status_badge_reactive(
    status: impl Fn() -> ReadingStatus + Copy + 'static,
) -> impl IntoElement {
    status_badge(
        move || status_label(status()),
        move || status_tone(status()),
    )
}

/// Renders a cover or candidate thumbnail image resolved asynchronously via `store`.
/// Safe inside `list` cells (uses zero local signals) and reactive to `is_reduced_motion()`.
pub fn cover_image(
    path: impl Fn() -> Option<String> + Copy + 'static,
    fit: ResizeMode,
) -> impl IntoElement {
    view()
        .relative()
        .w_full()
        .h_full()
        .overflow_hidden()
        .bg(move || surface_color(SurfaceRole::Inset))
        .items_center()
        .justify_center()
        .child(icons::svg_icon(icons::IMAGE, 28.0, move || {
            text_color_role(TextRole::Secondary).opacity(0.45)
        }))
        .child(
            image(move || {
                if let Some(p) = path() {
                    if let Some(src) = store::image_src_for(&p) {
                        return src;
                    }
                    store::request_image(&p);
                }
                nsh_core::element::ImageSrc::from("")
            })
            .object_fit(fit)
            .fade_duration(move || effective_duration_for(MotionToken::Swap))
            .on_load(move |_: &Size<DevicePixels>| {
                if let Some(p) = path() {
                    store::clear_image_failed(&p);
                }
            })
            .on_error(move |_: &str| {
                if let Some(p) = path() {
                    store::mark_image_failed(&p);
                }
            })
            .absolute()
            .inset_0()
            .w_full()
            .h_full(),
        )
}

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

/// Minimal bottom-left corner icon badge identifying Manga vs Novel on series covers.
pub fn media_kind_corner_badge(is_novel: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .absolute()
        .bottom(px(8.0))
        .left(px(8.0))
        .w(px(22.0))
        .h(px(22.0))
        .rounded(move || radius_tier(RadiusTier::Sm))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised).opacity(0.88))
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(when(is_novel, || {
            icons::svg_icon(icons::BOOK_OPEN, 12.0, move || {
                text_color_role(TextRole::Primary)
            })
        }))
        .child(when(
            move || !is_novel(),
            || {
                icons::svg_icon(icons::IMAGE, 12.0, move || {
                    text_color_role(TextRole::Secondary)
                })
            },
        ))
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
