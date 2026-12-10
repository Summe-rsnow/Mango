//! Series Detail view: toolbar, hero metadata & cover, inline edit form, and chapters grid.

mod chapters;
mod edit_form;
mod hero;

use std::path::Path;

use bento::shell::{
    bottom_scroll_clearance, effective_safe_insets, is_mobile_platform, page_horizontal_padding,
    ViewportClass,
};
use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::store;
use crate::ui::{
    action_with_icon, color, empty_state, filter_chip, focus_ring, icon_action_with_tip, icons,
    radius, t, ButtonKind, IconKind,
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
    let (pad_l, pad_r) = page_horizontal_padding();

    view()
        .flex_1()
        .h_full()
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if w > 0.0 && (w - viewport_w.get_untracked()).abs() > 2.0 {
                viewport_w.set(w);
            }
        })
        .child(detail_toolbar(is_mobile, compact))
        .child(
            when(move || store::detail().is_none(), || {
                empty_state(
                    move || SharedString::from(t("LibraryChapterHeader")),
                    || SharedString::from(""),
                )
            })
            .otherwise(move || {
                scroll()
                    .flex_1()
                    .w_full()
                    .on_scroll(move |e: &ScrollEvent| {
                        store::set_mobile_scroll_offset("detail", e.offset.y.0);
                    })
                    .child(
                        view()
                            .w_full()
                            .pt(px(if is_mobile { 14.0 } else { 24.0 }))
                            .pl(px(pad_l))
                            .pr(px(pad_r))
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
    let (pad_l, pad_r) = page_horizontal_padding();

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
        store::toggle_detail_edit_mode,
    );

    let fav_btn = base_button()
        .on_press(|| {
            if let Some(d) = untracked(store::detail) {
                store::toggle_favorite(&d.path);
            }
        })
        .accessibility_label(move || {
            SharedString::from(if is_fav() {
                t("ContextUnfavorite")
            } else {
                t("ContextFavorite")
            })
        })
        .h(px(if is_mobile { 44.0 } else { 30.0 }))
        .px_2p5()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(radius)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .hover(|s| s.bg(move || theme().accent))
        .focus_visible(focus_ring)
        .child(icons::svg_icon(icons::STAR_FILLED, 14.0, move || {
            if is_fav() {
                color("star-active")
            } else {
                theme().muted_foreground.opacity(0.5)
            }
        }))
        .child(
            text(move || t("EditFavoriteLabel"))
                .text_xs()
                .text_color(move || theme().foreground),
        );

    let left_group = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(if is_mobile {
            view().min_h(px(44.0)).justify_center().child(back_btn).into_element()
        } else {
            back_btn.into_element()
        })
        .child(if is_mobile {
            view().min_h(px(44.0)).justify_center().child(edit_btn).into_element()
        } else {
            edit_btn.into_element()
        });

    let right_group = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(fav_btn)
        .child(when(move || !is_mobile, || {
            icon_action_with_tip(
                IconKind::Secondary,
                icons::FOLDER_OPEN,
                move || SharedString::from(t("SettingsOpenDir")),
                move || SharedString::from(t("SettingsOpenDir")),
                || false,
                || {
                    if let Some(d) = untracked(store::detail) {
                        if let Err(err) = bento::shell::reveal_in_file_manager(Path::new(&d.path)) {
                            store::notices().notify_bad(err.to_string());
                        }
                    }
                },
            )
        }));

    view()
        .w_full()
        .pl(px(pad_l))
        .pr(px(pad_r))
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
        .border_color(move || theme().border)
        .bg(move || theme().card)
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
        .child(when(move || compact.get(), || {
            scroll()
                .w_full()
                .horizontal()
                .scrollbar(false)
                .child(status_chips_row())
        }))
}
