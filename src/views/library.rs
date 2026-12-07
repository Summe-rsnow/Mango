//! Library & Favorites view: Continue Reading banner, filter chips, sort controls,
//! conditional BatchBar, and responsive virtualized cover grid (`virtual_list`).

use std::path::Path;

use nsh_base::{button as base_button, theme};
use nsh_core::element::desktop::current_window;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesSummary, SortKey};
use crate::i18n;
use crate::store::{self, LibraryFilter, Route};
use crate::ui::{
    action, action_sm, action_with_icon, color, cover_image, empty_state, filter_chip, focus_ring,
    icon_action_spinning_with_tip, icons, radius, search_input_reactive, segmented_text_group,
    segmented_text_item, status_badge, status_badge_reactive, styled_context_menu, styled_menu,
    styled_menu_item, styled_menu_item_checked, styled_menu_separator, t, ButtonKind, IconKind,
    ValueTone,
};

/// Library (`is_favorites = false`) or Favorites (`is_favorites = true`) screen.
pub fn library_screen(is_favorites: bool) -> impl IntoElement {
    let series_list = computed(move || store::filtered_series(is_favorites));
    let initial_grid_w = untracked(|| {
        current_window()
            .state()
            .map(|s| (s.content_bounds.size.width.0 - 240.0).max(368.0))
            .unwrap_or(680.0)
    });
    let grid_w = signal(initial_grid_w);
    let cols = computed(move || (grid_w.get() / 184.0).floor().clamp(2.0, 6.0) as usize);

    view()
        .flex_1()
        .h_full()
        .p_5()
        .gap_3()
        .child(header(is_favorites, series_list))
        .child(continue_reading_banner(is_favorites))
        .child(filter_and_sort_bar(is_favorites))
        .child(when(
            move || !is_favorites && store::select_mode() && store::selected_count() > 0,
            batch_bar,
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .on_layout(move |b: &Bounds<Points>| {
                    let w = b.size.width.0;
                    if w > 0.0 && (w - grid_w.get_untracked()).abs() > 2.0 {
                        grid_w.set(w);
                    }
                })
                .child(
                    when(move || series_list.with(Vec::is_empty), move || {
                        library_empty(is_favorites)
                    })
                    .otherwise(move || {
                        dynamic(move || {
                            let c = cols.get();
                            untracked(move || series_virtual_grid(series_list, c, is_favorites))
                        })
                    }),
                ),
        )
}

fn header(is_favorites: bool, series_list: Memo<Vec<SeriesSummary>>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        if is_favorites {
                            t("NavFavorites")
                        } else {
                            t("LibrarySeriesHeader")
                        }
                    })
                    .role(AccessibilityRole::Header)
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().foreground),
                )
                .child(status_badge(
                    move || {
                        let count = series_list.with(Vec::len);
                        let loc = store::locale();
                        SharedString::from(if is_favorites {
                            i18n::status_favorites(loc, count)
                        } else {
                            i18n::status_series(loc, count)
                        })
                    },
                    ValueTone::Neutral,
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(when(move || !is_favorites, || {
                    view().w(px(240.0)).child(search_input_reactive(
                        store::search_query,
                        move || t("LibrarySearch").to_owned(),
                        move || SharedString::from(t("LibrarySearch")),
                        |q| store::set_search_query(q),
                        || store::set_search_query(""),
                    ))
                }))
                .child(icon_action_spinning_with_tip(
                    IconKind::Secondary,
                    icons::REFRESH,
                    move || SharedString::from(t("LibraryRefresh")),
                    move || SharedString::from(t("LibraryRefresh")),
                    store::is_scanning,
                    store::is_scanning,
                    store::scan_library,
                ))
                .child(when(move || !is_favorites, || {
                    action_with_icon(
                        ButtonKind::Secondary,
                        icons::CHECK_SQUARE,
                        move || {
                            SharedString::from(if store::select_mode() {
                                t("BatchExit")
                            } else {
                                t("LibrarySelect")
                            })
                        },
                        || false,
                        store::toggle_select_mode,
                    )
                })),
        )
}

fn continue_reading_banner(is_favorites: bool) -> impl IntoElement {
    when(
        move || store::last_read_summary(is_favorites).is_some(),
        move || {
            let info_memo = computed(move || store::last_read_summary(is_favorites));
            let cover_memo = computed(move || {
                let target_path = info_memo.with(|i| i.as_ref().map(|x| x.series_path.clone()))?;
                store::all_series()
                    .into_iter()
                    .find(|s| s.path == target_path)
                    .and_then(|s| s.cover_path)
            });

            view()
                .px_3()
                .py_2p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .rounded(radius)
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            view()
                                .w(px(40.0))
                                .h(px(54.0))
                                .flex_shrink_0()
                                .rounded(px(6.0))
                                .overflow_hidden()
                                .border_1()
                                .border_color(move || theme().border)
                                .child(cover_image(move || cover_memo.get(), ResizeMode::Cover)),
                        )
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap_0p5()
                                .child(
                                    text(move || {
                                        let name = info_memo
                                            .with(|i| i.as_ref().map(|x| x.series_name.clone()))
                                            .unwrap_or_default();
                                        format!("{} · {name}", t("ContinueReading"))
                                    })
                                    .number_of_lines(1)
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                                )
                                .child(
                                    text(move || {
                                        info_memo
                                            .with(|i| {
                                                i.as_ref().map(|x| {
                                                    if x.media_kind == MediaKind::Novel {
                                                        match i18n::novel_progress(
                                                            x.page_index as usize,
                                                            x.image_count as usize,
                                                        ) {
                                                            Some(pct) if !x.chapter_name.is_empty() => {
                                                                format!("{} · {pct}", x.chapter_name)
                                                            }
                                                            Some(pct) => pct,
                                                            None => x.chapter_name.clone(),
                                                        }
                                                    } else {
                                                        let progress = i18n::page_progress(
                                                            store::locale(),
                                                            x.page_index as usize + 1,
                                                            x.image_count.max(1) as usize,
                                                        );
                                                        if x.chapter_name.is_empty() {
                                                            progress
                                                        } else {
                                                            format!("{} · {progress}", x.chapter_name)
                                                        }
                                                    }
                                                })
                                            })
                                            .unwrap_or_default()
                                    })
                                    .number_of_lines(1)
                                    .text_xs()
                                    .tabular_nums()
                                    .text_color(move || theme().muted_foreground),
                                ),
                        ),
                )
                .child(action_with_icon(
                    ButtonKind::Primary,
                    icons::PLAY,
                    move || SharedString::from(t("ContinueReading")),
                    || false,
                    move || {
                        if let Some(info) = info_memo.get_untracked() {
                            store::open_reader(info.series_path, info.chapter_path);
                        }
                    },
                ))
        },
    )
}

fn filter_and_sort_bar(is_favorites: bool) -> impl IntoElement {
    let sort_arrow = move |key: SortKey| -> &'static str {
        if store::sort_key() == key {
            if store::sort_asc() { " ↑" } else { " ↓" }
        } else {
            ""
        }
    };

    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            scroll()
                .flex_1()
                .min_w(px(0.0))
                .horizontal()
                .scrollbar(false)
                .child(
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
                        .child(when(move || !is_favorites, || {
                            filter_chip(
                                || store::status_filter() == LibraryFilter::Favorites,
                                move || SharedString::from(t("LibraryFilterFavorites")),
                                || store::set_status_filter(LibraryFilter::Favorites),
                            )
                        })),
                ),
        )
        .child(
            segmented_text_group()
                .child(segmented_text_item(
                    || store::sort_key() == SortKey::Name,
                    move || SharedString::from(format!("{}{}", t("SortName"), sort_arrow(SortKey::Name))),
                    || store::toggle_sort(SortKey::Name),
                ))
                .child(segmented_text_item(
                    || store::sort_key() == SortKey::Status,
                    move || {
                        SharedString::from(format!(
                            "{}{}",
                            t("SortStatus"),
                            sort_arrow(SortKey::Status)
                        ))
                    },
                    || store::toggle_sort(SortKey::Status),
                )),
        )
}

fn batch_bar() -> impl IntoElement {
    view()
        .px_3()
        .py_2()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(radius)
        .border_1()
        .border_color(move || theme().primary)
        .bg(move || theme().accent)
        .child(
            text(move || i18n::batch_selected(store::locale(), store::selected_count()))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(move || theme().accent_foreground),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(action_sm(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("BatchFavorite")),
                    store::batch_toggle_favorite,
                ))
                .child(
                    styled_menu()
                        .trigger(
                            view()
                                .h(px(26.0))
                                .px(px(10.0))
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .rounded(radius)
                                .border_1()
                                .border_color(move || theme().border)
                                .bg(move || theme().background)
                                .hover(|s| s.bg(move || theme().secondary))
                                .child(
                                    text(move || t("BatchSetStatus"))
                                        .text_xs()
                                        .text_color(move || theme().foreground),
                                )
                                .child(icons::svg_icon(icons::CHEVRON_DOWN, 12.0, move || {
                                    theme().muted_foreground
                                })),
                        )
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusWantToRead")),
                            || store::batch_set_status(ReadingStatus::WantToRead),
                        ))
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusCompleted")),
                            || store::batch_set_status(ReadingStatus::Completed),
                        ))
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusOnHold")),
                            || store::batch_set_status(ReadingStatus::OnHold),
                        ))
                        .child(styled_menu_separator())
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusNone")),
                            || store::batch_set_status(ReadingStatus::None),
                        )),
                )
                .child(action_sm(
                    ButtonKind::Ghost,
                    move || SharedString::from(t("BatchExit")),
                    store::exit_select_mode,
                )),
        )
}

fn series_virtual_grid(
    series_list: Memo<Vec<SeriesSummary>>,
    cols: usize,
    is_favorites: bool,
) -> impl IntoElement {
    let reduced = reduce_motion();

    virtual_list(
        move || series_list.with(Vec::len),
        move |at| {
            // Zero per-row local signals: derive everything from `series_list` at `at.index()`.
            let item = computed(move || series_list.with(|list| list.get(at.index()).cloned()));
            let is_fav = move || item.with(|s| s.as_ref().is_some_and(|x| x.is_favorite));
            let is_sel = move || {
                !is_favorites
                    && store::select_mode()
                    && item.with(|s| s.as_ref().is_some_and(|x| store::is_selected(&x.path)))
            };
            let status_fn = move || {
                item.with(|s| s.as_ref().map_or(ReadingStatus::None, |x| x.status))
            };

            let card_body = base_button()
                .on_press(move || {
                    if let Some(s) = item.get_untracked() {
                        if !is_favorites && store::select_mode() {
                            store::toggle_selected(&s.path);
                        } else {
                            store::open_series(s.path);
                        }
                    }
                })
                .accessibility_label(move || {
                    SharedString::from(
                        item.with(|s| s.as_ref().map(|x| x.name.clone()).unwrap_or_default()),
                    )
                })
                .w_full()
                .h(px(284.0))
                .overflow_hidden()
                .rounded_xl()
                .border_1()
                .border_color(move || {
                    if is_sel() {
                        theme().primary
                    } else {
                        theme().border
                    }
                })
                .bg(move || theme().card)
                .hover(|s| s.border_color(move || theme().primary))
                .when(!reduced, |b| b.active(|s| s.opacity(0.92)))
                .focus_visible(focus_ring)
                .child(
                    view()
                        .w_full()
                        .h(px(216.0))
                        .relative()
                        .overflow_hidden()
                        .child(cover_image(
                            move || item.with(|s| s.as_ref().and_then(|x| x.cover_path.clone())),
                            ResizeMode::Cover,
                        ))
                        .child(when(
                            move || !is_favorites && store::select_mode(),
                            move || {
                                view()
                                    .absolute()
                                    .top(px(8.0))
                                    .left(px(8.0))
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(move || {
                                        if is_sel() {
                                            theme().primary
                                        } else {
                                            theme().border
                                        }
                                    })
                                    .bg(move || {
                                        if is_sel() {
                                            theme().primary
                                        } else {
                                            theme().card.opacity(0.85)
                                        }
                                    })
                                    .items_center()
                                    .justify_center()
                                    .child(when(is_sel, || {
                                        icons::svg_icon(icons::CHECK, 13.0, move || {
                                            theme().primary_foreground
                                        })
                                    }))
                            },
                        ))
                        .child(when(is_fav, || {
                            view()
                                .absolute()
                                .top(px(8.0))
                                .right(px(8.0))
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded_full()
                                .bg(move || theme().card.opacity(0.88))
                                .items_center()
                                .justify_center()
                                .child(icons::svg_icon(icons::STAR_FILLED, 13.0, || {
                                    color("star-active")
                                }))
                        })),
                )
                .child(
                    view()
                        .flex_1()
                        .px_2p5()
                        .py_2()
                        .justify_between()
                        .gap_1()
                        .child(
                            text(move || {
                                item.with(|s| s.as_ref().map(|x| x.name.clone()).unwrap_or_default())
                            })
                            .w_full()
                            .number_of_lines(1)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_1p5()
                                .child(when(
                                    move || status_fn() != ReadingStatus::None,
                                    move || status_badge_reactive(status_fn),
                                ))
                                .child(
                                    text(move || {
                                        let (ch, is_novel) = item.with(|s| {
                                            s.as_ref().map_or((0, false), |x| {
                                                (x.chapter_count, x.media_kind == MediaKind::Novel)
                                            })
                                        });
                                        if is_novel {
                                            i18n::novel_chapters_count(store::locale(), ch)
                                        } else {
                                            i18n::chapters_count(store::locale(), ch)
                                        }
                                    })
                                    .text_xs()
                                    .tabular_nums()
                                    .text_color(move || theme().muted_foreground),
                                ),
                        ),
                );

            styled_context_menu()
                .trigger(card_body)
                .child(styled_menu_item(
                    move || {
                        SharedString::from(if is_fav() {
                            t("ContextUnfavorite")
                        } else {
                            t("ContextFavorite")
                        })
                    },
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::toggle_favorite(&s.path);
                        }
                    },
                ))
                .child(styled_menu_separator())
                .child(styled_menu_item_checked(
                    move || status_fn() == ReadingStatus::WantToRead,
                    move || SharedString::from(t("EditStatusWantToRead")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::set_series_status(&s.path, ReadingStatus::WantToRead);
                        }
                    },
                ))
                .child(styled_menu_item_checked(
                    move || status_fn() == ReadingStatus::Completed,
                    move || SharedString::from(t("EditStatusCompleted")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::set_series_status(&s.path, ReadingStatus::Completed);
                        }
                    },
                ))
                .child(styled_menu_item_checked(
                    move || status_fn() == ReadingStatus::OnHold,
                    move || SharedString::from(t("EditStatusOnHold")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::set_series_status(&s.path, ReadingStatus::OnHold);
                        }
                    },
                ))
                .child(styled_menu_item_checked(
                    move || status_fn() == ReadingStatus::None,
                    move || SharedString::from(t("EditStatusNone")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::set_series_status(&s.path, ReadingStatus::None);
                        }
                    },
                ))
                .child(styled_menu_separator())
                .child(styled_menu_item(
                    move || SharedString::from(t("ContextEdit")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            store::open_quick_edit(&s.path);
                        }
                    },
                ))
                .child(styled_menu_item(
                    move || SharedString::from(t("SettingsOpenDir")),
                    move || {
                        if let Some(s) = item.get_untracked() {
                            if let Err(err) = bento::shell::reveal_in_file_manager(Path::new(&s.path))
                            {
                                store::notices().notify_bad(err.to_string());
                            }
                        }
                    },
                ))
        },
    )
    .key(format!("series-grid-{cols}"))
    .keys(move || {
        series_list.with(|items| items.iter().map(|s| s.path.clone()).collect::<Vec<_>>())
    })
    .columns(cols as u32)
    .column_gap(px(12.0))
    .row_gap(px(12.0))
    .estimated_item_size(px(284.0))
    .flex_1()
}

fn library_empty(is_favorites: bool) -> impl IntoElement {
    if is_favorites {
        empty_state(
            move || SharedString::from(t("LibraryFavoritesEmptyTitle")),
            move || SharedString::from(t("LibraryFavoritesEmptyDesc")),
        )
        .into_element()
    } else {
        view()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                when(
                    || store::settings().comic_root_dirs.is_empty(),
                    || {
                        view()
                            .items_center()
                            .gap_3()
                            .child(empty_state(
                                move || SharedString::from(t("LibraryEmptyTitle")),
                                move || SharedString::from(t("LibraryEmptyDesc")),
                            ))
                            .child(action(
                                ButtonKind::Primary,
                                move || SharedString::from(t("NavSettings")),
                                || store::navigate(Route::Settings),
                            ))
                    },
                )
                .otherwise(|| {
                    empty_state(
                        move || SharedString::from(t("LibraryNoResults")),
                        move || SharedString::from(t("LibraryNoResultsDesc")),
                    )
                }),
            )
            .into_element()
    }
}
