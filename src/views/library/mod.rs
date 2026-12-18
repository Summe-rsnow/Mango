//! Library & Favorites view: Continue Reading banner, filter chips, sort controls,
//! conditional BatchBar, and responsive virtualized cover grid (`list`).

mod cards;

use bento::responsive::{CardGridSpec, grid_columns_and_width_for};
use bento::shell::{
    LayoutMetrics, ViewportClass, bottom_scroll_clearance, horizontal_fading_scroll,
    page_horizontal_padding,
};
use bento::ui::{ActionSheetItem, ActionSheetTone};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesSummary, SortKey};
use crate::i18n;
use crate::store::{self, LibraryFilter, Route};
use crate::ui::{
    BorderRole, ButtonKind, ControlRole, IconKind, MotionToken, RadiusTier, SurfaceRole, TextRole,
    ValueTone, action, action_sm, action_with_icon, batch_menu_trigger, border_color,
    concentric_radius, control_color, empty_state, filter_chip, icon_action_spinning_with_tip,
    icons, radius_tier, search_input_reactive, segmented_text_group, segmented_text_item,
    status_badge, styled_menu, styled_menu_item, styled_menu_separator, surface_color, t,
    text_color_role, trigger_layout_animation,
};

use cards::series_virtual_grid;

/// Library (`is_favorites = false`) or Favorites (`is_favorites = true`) screen.
pub fn library_screen(is_favorites: bool) -> impl IntoElement {
    let series_list = computed(move || store::filtered_series(is_favorites));
    let metrics = LayoutMetrics::current();
    let is_mobile = metrics.is_mobile;
    let (pad_l, pad_r) = page_horizontal_padding();
    let viewport_w = signal(if is_mobile { 390.0_f32 } else { 800.0_f32 });
    let scroll_viewport_h = signal(0.0_f32);
    let scroll_y = signal(0.0_f32);
    let compact =
        computed(move || ViewportClass::from_width(viewport_w.get(), is_mobile).is_compact());
    let grid_spec = CardGridSpec::media(is_mobile);
    let cols = computed(move || {
        if is_mobile {
            store::library_mobile_cols()
        } else {
            let inner_w = (viewport_w.get() - pad_l - pad_r).max(120.0);
            grid_columns_and_width_for(inner_w, grid_spec).0
        }
    });
    let card_w = computed(move || {
        let inner_w = (viewport_w.get() - pad_l - pad_r).max(120.0);
        if is_mobile {
            let c = store::library_mobile_cols() as f32;
            ((inner_w - metrics.grid_gap * (c - 1.0) - 4.0) / c).clamp(80.0, 240.0)
        } else {
            grid_columns_and_width_for(inner_w, grid_spec).1
        }
    });
    let scroll_key = if is_favorites { "favorites" } else { "library" };
    let search_ref = element_ref();

    effect(move || {
        if store::search_focus_seq() > 0 && !is_favorites && !compact.get_untracked() {
            let sr = search_ref;
            spawn(async move {
                sr.focus();
            });
        }
    });

    effect(move || {
        let is_cmp = compact.get();
        let c = cols.get();
        let cw = card_w.get();
        let vh = scroll_viewport_h.get();
        let sy = scroll_y.get();
        let has_banner = store::last_read_summary(is_favorites).is_some();
        let show_touch = is_mobile || is_cmp;
        let card_h = if show_touch {
            (cw * 1.32).round() + 64.0
        } else {
            284.0
        };
        let banner_offset = if has_banner { 86.0 } else { 0.0 };
        store::set_grid_viewport_metrics(
            is_favorites,
            sy,
            vh,
            c,
            card_h,
            metrics.grid_gap,
            banner_offset,
        );
    });

    view()
        .flex_1()
        .h_full()
        .pt(px(if is_mobile {
            10.0
        } else {
            metrics.page_padding
        }))
        .gap_3()
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if w > 0.0 && (w - viewport_w.get_untracked()).abs() > 2.0 {
                viewport_w.set(w);
            }
        })
        .child(
            view()
                .pl(px(pad_l))
                .pr(px(pad_r))
                .gap_3()
                .child(header(
                    is_favorites,
                    series_list,
                    is_mobile,
                    compact,
                    search_ref,
                ))
                .child(filter_and_sort_bar(is_favorites, is_mobile, compact))
                .child(when(
                    move || !is_favorites && store::select_mode() && store::selected_count() > 0,
                    batch_bar,
                )),
        )
        .child(
            scroll()
                .flex_1()
                .w_full()
                .on_layout(move |b: &Bounds<Points>| {
                    let h = b.size.height.0;
                    if h > 0.0 && (h - scroll_viewport_h.get_untracked()).abs() > 2.0 {
                        scroll_viewport_h.set(h);
                    }
                })
                .on_scroll(move |e: &ScrollEvent| {
                    let y = e.offset.y.0.max(0.0);
                    scroll_y.set(y);
                    store::set_mobile_scroll_offset(scroll_key, y);
                })
                .child(
                    view()
                        .w_full()
                        .pl(px(pad_l))
                        .pr(px(pad_r))
                        .pb(move || px(bottom_scroll_clearance()))
                        .gap_3()
                        .child(continue_reading_banner(is_favorites, compact))
                        .child(
                            when(
                                move || series_list.with(Vec::is_empty),
                                move || library_empty(is_favorites),
                            )
                            .otherwise(move || {
                                dynamic(move || {
                                    let c = cols.get();
                                    let is_cmp = compact.get();
                                    untracked(move || {
                                        series_virtual_grid(
                                            series_list,
                                            c,
                                            card_w,
                                            is_favorites,
                                            is_mobile,
                                            is_cmp,
                                        )
                                    })
                                })
                            }),
                        ),
                ),
        )
}

fn header(
    is_favorites: bool,
    series_list: Memo<Vec<SeriesSummary>>,
    is_mobile: bool,
    compact: Memo<bool>,
    search_ref: ElementRef,
) -> impl IntoElement {
    let badge = status_badge(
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
    );

    let select_btn = when(
        move || !is_favorites,
        move || {
            let btn = action_with_icon(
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
                || {
                    trigger_layout_animation(MotionToken::Layout);
                    store::toggle_select_mode();
                },
            );
            if is_mobile {
                view()
                    .min_h(px(44.0))
                    .justify_center()
                    .child(btn)
                    .into_element()
            } else {
                btn.into_element()
            }
        },
    );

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
                .child(when(
                    move || !compact.get(),
                    move || {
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
                        .text_color(move || text_color_role(TextRole::Primary))
                    },
                ))
                .child(badge),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(when(
                    move || !compact.get() && !is_favorites,
                    move || {
                        let sr = search_ref;
                        view().w(px(240.0)).child(
                            search_input_reactive(
                                store::search_query,
                                move || t("LibrarySearch").to_owned(),
                                move || SharedString::from(t("LibrarySearch")),
                                |q| store::set_search_query(q),
                                || store::set_search_query(""),
                            )
                            .element_ref(&sr),
                        )
                    },
                ))
                .child(when(
                    move || !compact.get(),
                    || {
                        icon_action_spinning_with_tip(
                            IconKind::Secondary,
                            icons::REFRESH,
                            move || SharedString::from(t("LibraryRefresh")),
                            move || SharedString::from(t("LibraryRefresh")),
                            store::is_scanning,
                            store::is_scanning,
                            store::scan_library,
                        )
                    },
                ))
                .child(select_btn),
        )
}

fn continue_reading_banner(is_favorites: bool, compact: Memo<bool>) -> impl IntoElement {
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
                .rounded(move || radius_tier(RadiusTier::Lg))
                .border_1()
                .border_color(move || border_color(BorderRole::Subtle))
                .bg(move || surface_color(SurfaceRole::Raised))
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
                                .rounded(move || {
                                    px(concentric_radius(theme().radius.0 * 1.5, 4.0).max(4.0))
                                })
                                .overflow_hidden()
                                .border_1()
                                .border_color(move || border_color(BorderRole::Subtle))
                                .child(cards::cover_box(move || cover_memo.get())),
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
                                                            Some(pct)
                                                                if !x.chapter_name.is_empty() =>
                                                            {
                                                                format!(
                                                                    "{} · {pct}",
                                                                    x.chapter_name
                                                                )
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
                                                            format!(
                                                                "{} · {progress}",
                                                                x.chapter_name
                                                            )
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
                .child(
                    view().flex_shrink_0().child(
                        when(
                            move || compact.get(),
                            move || {
                                action_sm(
                                    ButtonKind::Primary,
                                    move || SharedString::from(t("ContinueReading")),
                                    move || {
                                        if let Some(info) = info_memo.get_untracked() {
                                            store::open_reader(info.series_path, info.chapter_path);
                                        }
                                    },
                                )
                            },
                        )
                        .otherwise(move || {
                            action_with_icon(
                                ButtonKind::Primary,
                                icons::PLAY,
                                move || SharedString::from(t("ContinueReading")),
                                || false,
                                move || {
                                    if let Some(info) = info_memo.get_untracked() {
                                        store::open_reader(info.series_path, info.chapter_path);
                                    }
                                },
                            )
                        }),
                    ),
                )
        },
    )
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
    let sort_arrow = move |key: SortKey| -> &'static str {
        if store::sort_key() == key {
            if store::sort_asc() { " ↑" } else { " ↓" }
        } else {
            ""
        }
    };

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
        ))
}

fn open_mobile_filter_sheet(is_favorites: bool) {
    let title = t("LibraryFilterSheetTitle").to_owned();
    store::open_action_sheet(title, None, move || {
        let cur = store::status_filter();
        let cur_sort = store::sort_key();
        let asc = store::sort_asc();
        let mut items = vec![
            (LibraryFilter::All, "LibraryFilterAll"),
            (LibraryFilter::Comics, "LibraryFilterComics"),
            (LibraryFilter::Novels, "LibraryFilterNovels"),
            (LibraryFilter::WantToRead, "LibraryFilterWantToRead"),
            (LibraryFilter::Completed, "LibraryFilterCompleted"),
            (LibraryFilter::OnHold, "LibraryFilterOnHold"),
        ]
        .into_iter()
        .map(|(filter, key)| {
            let item = ActionSheetItem::new(t(key), move || store::set_status_filter(filter));
            if cur == filter {
                item.with_icon(icons::CHECK)
                    .with_tone(ActionSheetTone::Primary)
            } else {
                item
            }
        })
        .collect::<Vec<_>>();

        if !is_favorites {
            let item = ActionSheetItem::new(t("LibraryFilterFavorites"), || {
                store::set_status_filter(LibraryFilter::Favorites);
            });
            items.push(if cur == LibraryFilter::Favorites {
                item.with_icon(icons::CHECK)
                    .with_tone(ActionSheetTone::Primary)
            } else {
                item
            });
        }

        let name_arrow = if cur_sort == SortKey::Name {
            if asc { " ↑" } else { " ↓" }
        } else {
            ""
        };
        let status_arrow = if cur_sort == SortKey::Status {
            if asc { " ↑" } else { " ↓" }
        } else {
            ""
        };
        items.push(
            ActionSheetItem::new(format!("{}{name_arrow}", t("SortName")), || {
                store::toggle_sort(SortKey::Name);
            })
            .with_tone(if cur_sort == SortKey::Name {
                ActionSheetTone::Primary
            } else {
                ActionSheetTone::Normal
            }),
        );
        items.push(
            ActionSheetItem::new(format!("{}{status_arrow}", t("SortStatus")), || {
                store::toggle_sort(SortKey::Status);
            })
            .with_tone(if cur_sort == SortKey::Status {
                ActionSheetTone::Primary
            } else {
                ActionSheetTone::Normal
            }),
        );
        items
    });
}

fn filter_and_sort_bar(
    is_favorites: bool,
    is_mobile: bool,
    compact: Memo<bool>,
) -> impl IntoElement {
    let mobile_cols_chip = move || {
        when(
            move || is_mobile,
            || {
                filter_chip(
                    || store::library_mobile_cols() == 2,
                    move || {
                        SharedString::from(if store::library_mobile_cols() == 2 {
                            t("LibraryCols2")
                        } else {
                            t("LibraryCols3")
                        })
                    },
                    || {
                        let next = if store::library_mobile_cols() == 2 {
                            3
                        } else {
                            2
                        };
                        store::set_library_mobile_cols(next);
                    },
                )
            },
        )
    };

    when(
        move || compact.get(),
        move || {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().test_id("library-filter-drawer-btn").child(action_sm(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("LibraryFilterDrawer")),
                    move || open_mobile_filter_sheet(is_favorites),
                )))
                .child(
                    horizontal_fading_scroll(20.0)
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(filter_chips_row(is_favorites))
                                .child(sort_segmented())
                                .child(mobile_cols_chip()),
                        ),
                )
        },
    )
    .otherwise(move || {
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
    })
}

fn batch_bar() -> impl IntoElement {
    view()
        .test_id("library-batch-bar")
        .px_3()
        .py_2()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || theme().primary)
        .bg(move || control_color(ControlRole::Selected))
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
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(action_sm(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("BatchFavorite")),
                    store::batch_toggle_favorite,
                ))
                .child(
                    styled_menu()
                        .trigger(batch_menu_trigger(move || {
                            SharedString::from(t("BatchSetStatus"))
                        }))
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
                    || {
                        trigger_layout_animation(MotionToken::Layout);
                        store::exit_select_mode();
                    },
                )),
        )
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
            .py_12()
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
