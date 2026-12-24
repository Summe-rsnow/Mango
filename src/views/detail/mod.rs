//! Series Detail view: toolbar, hero metadata & cover, inline edit form, and chapters grid.

mod chapters;
mod edit_form;
mod hero;

use std::path::Path;

use bento::shell::{
    ViewportClass, bottom_scroll_clearance, effective_safe_insets, horizontal_fading_scroll,
    is_mobile_platform, mobile_touch_icon, page_horizontal_padding,
};
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::store::{self, DetailTransitionKind};
use crate::ui::{
    BorderRole, ButtonKind, IconKind, MotionToken, NAVIGATION_MS, NAVIGATION_SHIFT_PT, SurfaceRole,
    action_with_icon, border_color, detail_favorite_button, empty_state, filter_chip,
    icon_action_with_tip, icons, is_reduced_motion, surface_color, t, trigger_layout_animation,
};

use chapters::chapters_section;
use edit_form::inline_edit_form;
use hero::hero_section;

/// Series Detail screen.
pub fn detail_screen() -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    let viewport_w = signal(if is_mobile { 390.0_f32 } else { 840.0_f32 });
    let compact =
        computed(move || ViewportClass::from_width(viewport_w.get(), is_mobile).is_compact());

    // `N` (260ms fade + <=8pt shift) runs ONLY when `X` shared-element is not active
    // and `is_reduced_motion()` is false.
    let enter_opacity = animated_value(1.0);
    let enter_y = animated_value(0.0);
    if untracked(store::detail_transition_kind) == DetailTransitionKind::Navigation
        && !untracked(is_reduced_motion)
    {
        enter_opacity.set(0.0);
        enter_y.set(NAVIGATION_SHIFT_PT);
        enter_opacity.timing(1.0, NAVIGATION_MS, Easing::EaseOut);
        enter_y.timing(0.0, NAVIGATION_MS, Easing::EaseOut);
    }
    effect(move || {
        if is_reduced_motion() {
            enter_opacity.set(1.0);
            enter_y.set(0.0);
        }
    });

    view()
        .test_id("detail-screen")
        .flex_1()
        .h_full()
        .bind_opacity(&enter_opacity)
        .bind_translate_y(&enter_y)
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if w > 0.0 && (w - viewport_w.get_untracked()).abs() > 2.0 {
                viewport_w.set(w);
            }
        })
        .child(detail_toolbar(is_mobile, compact))
        .child(
            when(
                move || store::detail().is_none(),
                || {
                    empty_state(
                        move || SharedString::from(t("LibraryChapterHeader")),
                        || SharedString::from(""),
                    )
                },
            )
            .otherwise(move || {
                scroll()
                    .flex_1()
                    .w_full()
                    .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
                    .on_scroll(move |e: &ScrollEvent| {
                        store::set_mobile_scroll_offset("detail", e.offset.y.0);
                    })
                    .child(
                        view()
                            .w_full()
                            .pt(px(if is_mobile { 14.0 } else { 24.0 }))
                            .pl(move || px(page_horizontal_padding().0))
                            .pr(move || px(page_horizontal_padding().1))
                            .pb(move || px(bottom_scroll_clearance()))
                            .gap_5()
                            .child(hero_section(is_mobile, compact))
                            .child(when(store::detail_edit_mode, move || {
                                inline_edit_form(is_mobile, compact)
                            }))
                            .child(chapters_section(is_mobile, viewport_w)),
                    )
            }),
        )
}

fn status_chips_row() -> impl IntoElement {
    let status_fn = move || {
        store::detail()
            .map(|d| d.status)
            .unwrap_or(ReadingStatus::None)
    };
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(filter_chip(
            move || status_fn() == ReadingStatus::WantToRead,
            move || SharedString::from(t("EditStatusWantToRead")),
            || {
                if let Some(d) = untracked(store::detail) {
                    store::set_series_status(&d.path, ReadingStatus::WantToRead);
                }
            },
        ))
        .child(filter_chip(
            move || status_fn() == ReadingStatus::Completed,
            move || SharedString::from(t("EditStatusCompleted")),
            || {
                if let Some(d) = untracked(store::detail) {
                    store::set_series_status(&d.path, ReadingStatus::Completed);
                }
            },
        ))
        .child(filter_chip(
            move || status_fn() == ReadingStatus::OnHold,
            move || SharedString::from(t("EditStatusOnHold")),
            || {
                if let Some(d) = untracked(store::detail) {
                    store::set_series_status(&d.path, ReadingStatus::OnHold);
                }
            },
        ))
        .child(filter_chip(
            move || status_fn() == ReadingStatus::None,
            move || SharedString::from(t("EditStatusNone")),
            || {
                if let Some(d) = untracked(store::detail) {
                    store::set_series_status(&d.path, ReadingStatus::None);
                }
            },
        ))
}

fn detail_toolbar(is_mobile: bool, compact: Memo<bool>) -> impl IntoElement {
    let is_fav = move || store::detail().is_some_and(|d| d.is_favorite);

    let back_btn = action_with_icon(
        ButtonKind::Ghost,
        icons::ARROW_LEFT,
        move || SharedString::from(t("ReaderBack")),
        || false,
        store::go_back_from_detail,
    );
    let edit_btn = action_with_icon(
        ButtonKind::Secondary,
        icons::EDIT,
        move || {
            SharedString::from(if store::detail_edit_mode() {
                t("EditCancel")
            } else {
                t("EditAction")
            })
        },
        || false,
        || {
            trigger_layout_animation(MotionToken::Layout);
            store::toggle_detail_edit_mode();
        },
    );

    let fav_btn = detail_favorite_button(
        is_mobile,
        is_fav,
        move || {
            SharedString::from(if is_fav() {
                t("ContextUnfavorite")
            } else {
                t("ContextFavorite")
            })
        },
        move || SharedString::from(t("EditFavoriteLabel")),
        || {
            if let Some(d) = untracked(store::detail) {
                store::toggle_favorite(&d.path);
            }
        },
    );

    let left_group = if is_mobile {
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                view()
                    .min_w(px(48.0))
                    .min_h(px(48.0))
                    .items_center()
                    .justify_center()
                    .child(mobile_touch_icon(
                        icons::ARROW_LEFT,
                        move || Some(SharedString::from(t("ReaderBack"))),
                        || false,
                        store::go_back_from_detail,
                    )),
            )
            .child(
                view()
                    .min_w(px(48.0))
                    .min_h(px(48.0))
                    .items_center()
                    .justify_center()
                    .child(mobile_touch_icon(
                        icons::EDIT,
                        move || {
                            Some(SharedString::from(if store::detail_edit_mode() {
                                t("EditCancel")
                            } else {
                                t("EditAction")
                            }))
                        },
                        store::detail_edit_mode,
                        || {
                            trigger_layout_animation(MotionToken::Layout);
                            store::toggle_detail_edit_mode();
                        },
                    )),
            )
            .into_element()
    } else {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(back_btn)
            .child(edit_btn)
            .into_element()
    };

    let right_group = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(fav_btn)
        .child(when(
            move || !is_mobile,
            || {
                icon_action_with_tip(
                    IconKind::Secondary,
                    icons::FOLDER_OPEN,
                    move || SharedString::from(t("SettingsOpenDir")),
                    move || SharedString::from(t("SettingsOpenDir")),
                    || false,
                    || {
                        if let Some(d) = untracked(store::detail)
                            && let Err(err) =
                                bento::shell::reveal_in_file_manager(Path::new(&d.path))
                        {
                            store::notices().notify_bad(err.to_string());
                        }
                    },
                )
            },
        ));

    view()
        .w_full()
        .pl(move || px(page_horizontal_padding().0))
        .pr(move || px(page_horizontal_padding().1))
        .pt(move || {
            if is_mobile {
                px(effective_safe_insets().top + 4.0)
            } else {
                px(12.0)
            }
        })
        .pb_2p5()
        .gap_2()
        .border_b_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(left_group)
                .child(when(move || !compact.get(), status_chips_row))
                .child(right_group),
        )
        .child(when(
            move || compact.get(),
            || {
                horizontal_fading_scroll(20.0)
                    .w_full()
                    .child(status_chips_row())
            },
        ))
}
