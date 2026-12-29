//! Series Detail view: minimal adaptive toolbar (desktop `⋯` menu / mobile `bottom_sheet`),
//! hero metadata & cover, inline edit form, and chapters grid.

mod chapters;
mod edit_form;
mod hero;

use std::path::Path;

use bento::shell::{
    ViewportClass, bottom_scroll_clearance, effective_safe_insets, is_mobile_platform,
    page_horizontal_padding,
};
use bento::ui::bottom_sheet;
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::store::{self, DetailTransitionKind};
use crate::ui::{
    BorderRole, ButtonKind, MotionToken, NAVIGATION_MS, NAVIGATION_SHIFT_PT, SurfaceRole, TextRole,
    action_with_icon, border_color, detail_favorite_button, empty_state, icons, is_reduced_motion,
    mobile_toolbar_icon_button, more_menu_trigger, sheet_option_button, styled_menu,
    styled_menu_item, styled_menu_item_checked, styled_menu_separator, surface_color, t,
    text_color_role, touch_action_with_icon, trigger_layout_animation,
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
        .child(when(
            move || is_mobile || compact.get(),
            detail_menu_bottom_sheet,
        ))
}

fn detail_menu_bottom_sheet() -> impl IntoElement {
    let status_fn = move || {
        store::detail()
            .map(|d| d.status)
            .unwrap_or(ReadingStatus::None)
    };
    bottom_sheet(
        store::detail_menu_sheet_open,
        store::set_detail_menu_sheet_open,
        move || {
            SharedString::from(
                store::detail()
                    .map(|d| d.name)
                    .unwrap_or_else(|| t("ActionMore").to_owned()),
            )
        },
        None,
        0.65,
        move || {
            view()
                .w_full()
                .gap_4()
                .pb_2()
                .child(
                    view()
                        .w_full()
                        .gap_2()
                        .child(touch_action_with_icon(
                            ButtonKind::Secondary,
                            icons::EDIT,
                            move || {
                                SharedString::from(if store::detail_edit_mode() {
                                    t("EditCancel")
                                } else {
                                    t("ContextEdit")
                                })
                            },
                            || {
                                store::set_detail_menu_sheet_open(false);
                                trigger_layout_animation(MotionToken::Layout);
                                store::toggle_detail_edit_mode();
                            },
                        ))
                        .child(touch_action_with_icon(
                            ButtonKind::Secondary,
                            icons::CAMERA,
                            move || SharedString::from(t("ChangeCover")),
                            || {
                                store::set_detail_menu_sheet_open(false);
                                if let Some(d) = untracked(store::detail) {
                                    store::open_cover_picker(&d.path);
                                }
                            },
                        )),
                )
                .child(
                    view()
                        .w_full()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(move || border_color(BorderRole::Subtle))
                        .child(
                            text(move || t("DetailReadingStatus"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        )
                        .child(
                            view().flex_row().flex_wrap().gap_2().children(
                                [
                                    (ReadingStatus::WantToRead, "EditStatusWantToRead"),
                                    (ReadingStatus::Completed, "EditStatusCompleted"),
                                    (ReadingStatus::OnHold, "EditStatusOnHold"),
                                    (ReadingStatus::None, "EditStatusNone"),
                                ]
                                .into_iter()
                                .map(|(st, key)| {
                                    sheet_option_button(
                                        move || status_fn() == st,
                                        Some(icons::CHECK),
                                        None,
                                        move || SharedString::from(t(key)),
                                        move || {
                                            if let Some(d) = untracked(store::detail) {
                                                store::set_series_status(&d.path, st);
                                            }
                                            store::set_detail_menu_sheet_open(false);
                                        },
                                    )
                                }),
                            ),
                        ),
                )
        },
    )
}

fn detail_toolbar(is_mobile: bool, compact: Memo<bool>) -> impl IntoElement {
    let is_fav = move || store::detail().is_some_and(|d| d.is_favorite);
    let status_fn = move || {
        store::detail()
            .map(|d| d.status)
            .unwrap_or(ReadingStatus::None)
    };

    let use_mobile_bar = move || is_mobile || compact.get();

    view()
        .w_full()
        .pl(move || px(page_horizontal_padding().0))
        .pr(move || px(page_horizontal_padding().1))
        .pt(move || {
            if is_mobile {
                px(effective_safe_insets().top + 4.0)
            } else {
                px(10.0)
            }
        })
        .pb(move || if is_mobile { px(6.0) } else { px(10.0) })
        .border_b_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised))
        .child(
            when(use_mobile_bar, move || {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(mobile_toolbar_icon_button(
                        icons::ARROW_LEFT,
                        || false,
                        move || SharedString::from(t("ReaderBack")),
                        store::go_back_from_detail,
                    ))
                    .child(when(
                        move || store::detail().is_some(),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(mobile_toolbar_icon_button(
                                    icons::STAR_FILLED,
                                    is_fav,
                                    move || {
                                        SharedString::from(if is_fav() {
                                            t("ContextUnfavorite")
                                        } else {
                                            t("ContextFavorite")
                                        })
                                    },
                                    || {
                                        if let Some(d) = untracked(store::detail) {
                                            store::toggle_favorite(&d.path);
                                        }
                                    },
                                ))
                                .child(mobile_toolbar_icon_button(
                                    icons::MORE_HORIZONTAL,
                                    store::detail_menu_sheet_open,
                                    move || SharedString::from(t("ActionMore")),
                                    || store::set_detail_menu_sheet_open(true),
                                ))
                        },
                    ))
            })
            .otherwise(move || {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(action_with_icon(
                        ButtonKind::Ghost,
                        icons::ARROW_LEFT,
                        move || SharedString::from(t("ReaderBack")),
                        || false,
                        store::go_back_from_detail,
                    ))
                    .child(when(
                        move || store::detail().is_some(),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(detail_favorite_button(
                                    false,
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
                                ))
                                .child(
                                    styled_menu()
                                        .trigger(more_menu_trigger(move || {
                                            SharedString::from(t("ActionMore"))
                                        }))
                                        .child(styled_menu_item(
                                            move || {
                                                SharedString::from(if store::detail_edit_mode() {
                                                    t("EditCancel")
                                                } else {
                                                    t("EditAction")
                                                })
                                            },
                                            || {
                                                trigger_layout_animation(MotionToken::Layout);
                                                store::toggle_detail_edit_mode();
                                            },
                                        ))
                                        .child(styled_menu_item(
                                            move || SharedString::from(t("ChangeCover")),
                                            || {
                                                if let Some(d) = untracked(store::detail) {
                                                    store::open_cover_picker(&d.path);
                                                }
                                            },
                                        ))
                                        .child(styled_menu_item(
                                            move || SharedString::from(t("SettingsOpenDir")),
                                            || {
                                                if let Some(d) = untracked(store::detail)
                                                    && let Err(err) =
                                                        bento::shell::reveal_in_file_manager(
                                                            Path::new(&d.path),
                                                        )
                                                {
                                                    store::notices().notify_bad(err.to_string());
                                                }
                                            },
                                        ))
                                        .child(styled_menu_separator())
                                        .child(styled_menu_item_checked(
                                            move || status_fn() == ReadingStatus::WantToRead,
                                            move || SharedString::from(t("EditStatusWantToRead")),
                                            || {
                                                if let Some(d) = untracked(store::detail) {
                                                    store::set_series_status(
                                                        &d.path,
                                                        ReadingStatus::WantToRead,
                                                    );
                                                }
                                            },
                                        ))
                                        .child(styled_menu_item_checked(
                                            move || status_fn() == ReadingStatus::Completed,
                                            move || SharedString::from(t("EditStatusCompleted")),
                                            || {
                                                if let Some(d) = untracked(store::detail) {
                                                    store::set_series_status(
                                                        &d.path,
                                                        ReadingStatus::Completed,
                                                    );
                                                }
                                            },
                                        ))
                                        .child(styled_menu_item_checked(
                                            move || status_fn() == ReadingStatus::OnHold,
                                            move || SharedString::from(t("EditStatusOnHold")),
                                            || {
                                                if let Some(d) = untracked(store::detail) {
                                                    store::set_series_status(
                                                        &d.path,
                                                        ReadingStatus::OnHold,
                                                    );
                                                }
                                            },
                                        ))
                                        .child(styled_menu_item_checked(
                                            move || status_fn() == ReadingStatus::None,
                                            move || SharedString::from(t("EditStatusNone")),
                                            || {
                                                if let Some(d) = untracked(store::detail) {
                                                    store::set_series_status(
                                                        &d.path,
                                                        ReadingStatus::None,
                                                    );
                                                }
                                            },
                                        )),
                                )
                        },
                    ))
            }),
        )
}
