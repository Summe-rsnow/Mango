//! Library & Favorites view: Continue Reading banner, desktop filter chips, mobile filter/sort
//! bottom sheet, bottom-anchored mobile BatchBar, and responsive virtualized cover grid (`list`).

mod batch;
mod cards;
mod filters;

use bento::responsive::{CardGridSpec, grid_columns_and_width_for};
use bento::shell::{
    LayoutMetrics, ViewportClass, bottom_scroll_clearance, effective_safe_insets,
    page_horizontal_padding,
};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, SeriesSummary};
use crate::i18n;
use crate::store::{self, Route};
use crate::ui::{
    BorderRole, ButtonKind, MotionToken, RadiusTier, SurfaceRole, TextRole, ValueTone, action,
    action_with_icon, border_color, concentric_radius, empty_state, icons, mobile_filter_trigger,
    radius_tier, search_input_reactive, status_badge, surface_color, t, text_color_role,
    touch_action_with_icon, trigger_layout_animation,
};

use batch::{batch_bar_desktop, batch_bar_mobile};
use cards::series_virtual_grid;
use filters::{filter_and_sort_bar_desktop, is_filter_or_sort_active, mobile_filter_sort_sheet};

/// Library (`is_favorites = false`) or Favorites (`is_favorites = true`) screen.
pub fn library_screen(is_favorites: bool) -> impl IntoElement {
    let series_list = computed(move || store::filtered_series(is_favorites));
    let metrics = LayoutMetrics::current();
    let is_mobile = metrics.is_mobile;
    let viewport_w = signal(if is_mobile { 390.0_f32 } else { 800.0_f32 });
    let scroll_viewport_h = signal(0.0_f32);
    let scroll_y = signal(0.0_f32);
    let compact =
        computed(move || ViewportClass::from_width(viewport_w.get(), is_mobile).is_compact());
    let grid_spec = computed(move || CardGridSpec::media_sized(is_mobile, store::card_size()));
    let cols = computed(move || {
        let (pad_l, pad_r) = page_horizontal_padding();
        let inner_w = (viewport_w.get() - pad_l - pad_r).max(120.0);
        grid_columns_and_width_for(inner_w, grid_spec.get()).0
    });
    let card_w = computed(move || {
        let (pad_l, pad_r) = page_horizontal_padding();
        let inner_w = (viewport_w.get() - pad_l - pad_r).max(120.0);
        grid_columns_and_width_for(inner_w, grid_spec.get()).1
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
        let c = cols.get();
        let cw = card_w.get();
        let vh = scroll_viewport_h.get();
        let sy = scroll_y.get();
        let has_banner = store::last_read_summary(is_favorites).is_some();
        let card_h = (cw * 1.32).round() + 64.0;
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

    let show_batch_bar =
        move || !is_favorites && store::select_mode() && store::selected_count() > 0;

    view()
        .relative()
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
                .pl(move || px(page_horizontal_padding().0))
                .pr(move || px(page_horizontal_padding().1))
                .gap_3()
                .child(header(
                    is_favorites,
                    series_list,
                    is_mobile,
                    compact,
                    search_ref,
                ))
                .child(when(
                    move || !compact.get(),
                    move || filter_and_sort_bar_desktop(is_favorites),
                ))
                .child(when(
                    move || !compact.get() && show_batch_bar(),
                    batch_bar_desktop,
                )),
        )
        .child(
            scroll()
                .flex_1()
                .w_full()
                .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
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
                        .pl(move || px(page_horizontal_padding().0))
                        .pr(move || px(page_horizontal_padding().1))
                        .pb(move || {
                            let base = bottom_scroll_clearance();
                            if compact.get() && show_batch_bar() {
                                px(base.max(effective_safe_insets().bottom + 92.0))
                            } else {
                                px(base)
                            }
                        })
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
        .child(when(
            move || compact.get() && show_batch_bar(),
            batch_bar_mobile,
        ))
        .child(when(
            move || compact.get(),
            move || mobile_filter_sort_sheet(is_favorites),
        ))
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
            if is_mobile || compact.get() {
                touch_action_with_icon(
                    ButtonKind::Secondary,
                    icons::CHECK_SQUARE,
                    move || {
                        SharedString::from(if store::select_mode() {
                            t("BatchExit")
                        } else {
                            t("LibrarySelect")
                        })
                    },
                    || {
                        trigger_layout_animation(MotionToken::Layout);
                        store::toggle_select_mode();
                    },
                )
                .into_element()
            } else {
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
                    || {
                        trigger_layout_animation(MotionToken::Layout);
                        store::toggle_select_mode();
                    },
                )
                .into_element()
            }
        },
    );

    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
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
                    move || compact.get(),
                    move || {
                        mobile_filter_trigger(
                            is_filter_or_sort_active,
                            move || SharedString::from(t("LibraryFilterDrawer")),
                            || store::set_filter_sheet_open(true),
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
                store::series_cover_path(&target_path)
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
                                .overflow_hidden()
                                .gap_0p5()
                                .child(
                                    text(move || {
                                        info_memo
                                            .with(|i| i.as_ref().map(|x| x.series_name.clone()))
                                            .unwrap_or_default()
                                    })
                                    .w_full()
                                    .min_w(px(0.0))
                                    .number_of_lines(1)
                                    .truncate()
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
                                    .w_full()
                                    .min_w(px(0.0))
                                    .number_of_lines(1)
                                    .truncate()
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
                                touch_action_with_icon(
                                    ButtonKind::Primary,
                                    icons::PLAY,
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
