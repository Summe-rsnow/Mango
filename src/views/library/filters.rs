//! Desktop filter/sort bar and mobile filter/sort bottom sheet for Library & Favorites.

use bento::shell::horizontal_fading_scroll;
use bento::ui::bottom_sheet;
use nsh_core::prelude::*;

use crate::db::models::SortKey;
use crate::store::{self, LibraryFilter};
use crate::ui::{
    BorderRole, ButtonKind, TextRole, border_color, filter_chip, icons, segmented_text_group,
    sheet_option_button, sort_chip_button, t, text_color_role, touch_action_button,
};

pub(super) fn is_filter_or_sort_active() -> bool {
    store::status_filter() != LibraryFilter::All
        || store::sort_key() != SortKey::Name
        || !store::sort_asc()
}

fn filter_chips_row(is_favorites: bool) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::All,
            move || SharedString::from(t("LibraryFilterAll")),
            || store::set_status_filter(LibraryFilter::All),
        ))
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::Comics,
            move || SharedString::from(t("LibraryFilterComics")),
            || store::set_status_filter(LibraryFilter::Comics),
        ))
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::Novels,
            move || SharedString::from(t("LibraryFilterNovels")),
            || store::set_status_filter(LibraryFilter::Novels),
        ))
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::WantToRead,
            move || SharedString::from(t("LibraryFilterWantToRead")),
            || store::set_status_filter(LibraryFilter::WantToRead),
        ))
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::Completed,
            move || SharedString::from(t("LibraryFilterCompleted")),
            || store::set_status_filter(LibraryFilter::Completed),
        ))
        .child(filter_chip(
            || store::status_filter() == LibraryFilter::OnHold,
            move || SharedString::from(t("LibraryFilterOnHold")),
            || store::set_status_filter(LibraryFilter::OnHold),
        ))
        .child(when(
            move || !is_favorites,
            || {
                filter_chip(
                    || store::status_filter() == LibraryFilter::Favorites,
                    move || SharedString::from(t("LibraryFilterFavorites")),
                    || store::set_status_filter(LibraryFilter::Favorites),
                )
            },
        ))
}

fn sort_segmented() -> impl IntoElement {
    segmented_text_group()
        .child(sort_chip_button(
            || store::sort_key() == SortKey::Name,
            store::sort_asc,
            move || SharedString::from(t("SortName")),
            || store::toggle_sort(SortKey::Name),
        ))
        .child(sort_chip_button(
            || store::sort_key() == SortKey::Status,
            store::sort_asc,
            move || SharedString::from(t("SortStatus")),
            || store::toggle_sort(SortKey::Status),
        ))
}

pub(super) fn mobile_filter_sort_sheet(is_favorites: bool) -> impl IntoElement {
    bottom_sheet(
        store::filter_sheet_open,
        store::set_filter_sheet_open,
        move || SharedString::from(t("LibraryFilterSheetTitle")),
        None,
        0.72,
        move || {
            let filter_items: Vec<(LibraryFilter, &'static str)> = if is_favorites {
                vec![
                    (LibraryFilter::All, "LibraryFilterAll"),
                    (LibraryFilter::Comics, "LibraryFilterComics"),
                    (LibraryFilter::Novels, "LibraryFilterNovels"),
                    (LibraryFilter::WantToRead, "LibraryFilterWantToRead"),
                    (LibraryFilter::Completed, "LibraryFilterCompleted"),
                    (LibraryFilter::OnHold, "LibraryFilterOnHold"),
                ]
            } else {
                vec![
                    (LibraryFilter::All, "LibraryFilterAll"),
                    (LibraryFilter::Comics, "LibraryFilterComics"),
                    (LibraryFilter::Novels, "LibraryFilterNovels"),
                    (LibraryFilter::WantToRead, "LibraryFilterWantToRead"),
                    (LibraryFilter::Completed, "LibraryFilterCompleted"),
                    (LibraryFilter::OnHold, "LibraryFilterOnHold"),
                    (LibraryFilter::Favorites, "LibraryFilterFavorites"),
                ]
            };

            view()
                .w_full()
                .gap_4()
                .pb_2()
                .child(
                    view()
                        .w_full()
                        .gap_2()
                        .child(
                            text(move || t("FilterSectionStatus"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        )
                        .child(view().flex_row().flex_wrap().gap_2().children(
                            filter_items.into_iter().map(|(filter, key)| {
                                sheet_option_button(
                                    move || store::status_filter() == filter,
                                    Some(icons::CHECK),
                                    None,
                                    move || SharedString::from(t(key)),
                                    move || {
                                        store::set_status_filter(filter);
                                        store::set_filter_sheet_open(false);
                                    },
                                )
                            }),
                        )),
                )
                .child(
                    view()
                        .w_full()
                        .gap_2()
                        .child(
                            text(move || t("FilterSectionSort"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        )
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .child(dynamic(|| {
                                    let active = store::sort_key() == SortKey::Name;
                                    let arrow = if active {
                                        Some(if store::sort_asc() {
                                            icons::ARROW_UP
                                        } else {
                                            icons::ARROW_DOWN
                                        })
                                    } else {
                                        None
                                    };
                                    sheet_option_button(
                                        move || store::sort_key() == SortKey::Name,
                                        arrow,
                                        None,
                                        move || SharedString::from(t("SortName")),
                                        || store::toggle_sort(SortKey::Name),
                                    )
                                }))
                                .child(dynamic(|| {
                                    let active = store::sort_key() == SortKey::Status;
                                    let arrow = if active {
                                        Some(if store::sort_asc() {
                                            icons::ARROW_UP
                                        } else {
                                            icons::ARROW_DOWN
                                        })
                                    } else {
                                        None
                                    };
                                    sheet_option_button(
                                        move || store::sort_key() == SortKey::Status,
                                        arrow,
                                        None,
                                        move || SharedString::from(t("SortStatus")),
                                        || store::toggle_sort(SortKey::Status),
                                    )
                                })),
                        ),
                )
                .child(
                    view()
                        .w_full()
                        .pt_1()
                        .border_t_1()
                        .border_color(move || border_color(BorderRole::Subtle))
                        .child(touch_action_button(
                            ButtonKind::Secondary,
                            move || SharedString::from(t("FilterReset")),
                            || {
                                store::set_status_filter(LibraryFilter::All);
                                if store::sort_key() != SortKey::Name || !store::sort_asc() {
                                    store::toggle_sort(SortKey::Name);
                                }
                                store::set_filter_sheet_open(false);
                            },
                        )),
                )
        },
    )
}

pub(super) fn filter_and_sort_bar_desktop(is_favorites: bool) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            horizontal_fading_scroll(20.0)
                .flex_1()
                .min_w(px(0.0))
                .child(filter_chips_row(is_favorites)),
        )
        .child(view().flex_shrink_0().child(sort_segmented()))
}
