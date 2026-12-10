//! Series Detail view: toolbar, hero metadata & cover, inline edit form, and chapters grid.

mod chapters;
mod edit_form;
mod hero;

use std::path::Path;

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
    view()
        .flex_1()
        .h_full()
        .child(detail_toolbar())
        .child(
            when(move || store::detail().is_none(), || {
                empty_state(
                    move || SharedString::from(t("LibraryChapterHeader")),
                    || SharedString::from(""),
                )
            })
            .otherwise(|| {
                scroll().flex_1().child(
                    view()
                        .p_6()
                        .gap_5()
                        .child(hero_section())
                        .child(when(store::detail_edit_mode, inline_edit_form))
                        .child(chapters_section()),
                )
            }),
        )
}

fn detail_toolbar() -> impl IntoElement {
    let status_fn = move || {
        store::detail()
            .map(|d| d.status)
            .unwrap_or(ReadingStatus::None)
    };
    let is_fav = move || store::detail().is_some_and(|d| d.is_favorite);

    view()
        .px_6()
        .py_3()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(action_with_icon(
                    ButtonKind::Ghost,
                    icons::ARROW_LEFT,
                    move || SharedString::from(t("ReaderBack")),
                    || false,
                    store::go_back_from_detail,
                ))
                .child(action_with_icon(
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
                )),
        )
        .child(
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
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    base_button()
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
                        .h(px(30.0))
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
                        ),
                )
                .child(icon_action_with_tip(
                    IconKind::Secondary,
                    icons::FOLDER_OPEN,
                    move || SharedString::from(t("SettingsOpenDir")),
                    move || SharedString::from(t("SettingsOpenDir")),
                    || false,
                    || {
                        if let Some(d) = untracked(store::detail) {
                            if let Err(err) = bento::shell::reveal_in_file_manager(Path::new(&d.path))
                            {
                                store::notices().notify_bad(err.to_string());
                            }
                        }
                    },
                )),
        )
}
