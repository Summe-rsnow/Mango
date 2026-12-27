//! Virtualized series cover grid & mobile Action Sheet builders for Library & Favorites.

use std::path::Path;
use std::sync::Arc;

use bento::shell::LayoutMetrics;
use bento::ui::{ActionSheetItem, ActionSheetTone};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesSummary};
use crate::i18n;
use crate::store;
use crate::ui::{
    BorderRole, ControlRole, MotionToken, RadiusTier, SurfaceRole, TextRole, border_color, color,
    concentric_radius, control_color, cover_image, effective_duration_for, icons,
    media_kind_corner_badge, radius_tier, series_card_button, series_card_touch_action_button,
    shared_element_transition, status_badge_reactive, styled_context_menu, styled_menu_item,
    styled_menu_item_checked, styled_menu_separator, surface_color, t, text_color_role,
};

pub(super) fn cover_box(path: impl Fn() -> Option<String> + Copy + 'static) -> impl IntoElement {
    cover_image(path, ResizeMode::Cover)
}

pub(super) fn open_series_action_sheet(item: SeriesSummary) {
    let path = item.path.clone();
    let title = item.name.clone();
    let ch_count = item.chapter_count;
    let is_novel = item.media_kind == MediaKind::Novel;
    let loc = store::locale();
    let sub = Some(SharedString::from(if is_novel {
        i18n::novel_chapters_count(loc, ch_count)
    } else {
        i18n::chapters_count(loc, ch_count)
    }));

    store::open_action_sheet(title, sub, move || {
        let live = store::all_series()
            .into_iter()
            .find(|s| s.path == path)
            .unwrap_or_else(|| item.clone());
        let is_fav = live.is_favorite;
        let is_completed = live.status == ReadingStatus::Completed;

        let p_open = path.clone();
        let p_fav = path.clone();
        let p_edit = path.clone();
        let p_cover = path.clone();
        let p_status = path.clone();

        vec![
            ActionSheetItem::new(t("ContextOpenDetail"), move || {
                store::open_detail(p_open.clone());
            })
            .with_icon(icons::BOOK_OPEN)
            .with_tone(ActionSheetTone::Primary),
            ActionSheetItem::new(
                if is_fav {
                    t("ContextUnfavorite")
                } else {
                    t("ContextFavorite")
                },
                move || store::toggle_favorite(&p_fav),
            )
            .with_icon(if is_fav {
                icons::STAR_FILLED
            } else {
                icons::STAR
            }),
            ActionSheetItem::new(t("ContextEdit"), move || {
                store::open_quick_edit(&p_edit);
            })
            .with_icon(icons::EDIT),
            ActionSheetItem::new(t("ChangeCover"), move || {
                store::open_cover_picker(&p_cover);
            })
            .with_icon(icons::CAMERA),
            ActionSheetItem::new(
                if is_completed {
                    t("ActionMarkUnread")
                } else {
                    t("ActionMarkRead")
                },
                move || {
                    store::set_series_status(
                        &p_status,
                        if is_completed {
                            ReadingStatus::None
                        } else {
                            ReadingStatus::Completed
                        },
                    );
                },
            )
            .with_icon(icons::CHECK_SQUARE),
        ]
    });
}

pub(super) fn series_virtual_grid(
    series_list: Memo<Vec<SeriesSummary>>,
    cols: usize,
    card_w: Memo<f32>,
    is_favorites: bool,
    is_mobile: bool,
    is_compact: bool,
) -> impl IntoElement {
    let metrics = LayoutMetrics::current();
    let gap = metrics.grid_gap;
    let show_touch_action = is_mobile || is_compact;
    let est_h = (card_w.get_untracked() * 1.32).round() + 64.0;
    let scope = store::collection_scope_name(is_favorites);

    list(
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
            let status_fn =
                move || item.with(|s| s.as_ref().map_or(ReadingStatus::None, |x| x.status));
            let is_lifted = move || {
                item.with(|s| {
                    s.as_ref()
                        .is_some_and(|x| store::is_shared_cover_lifted(scope, &x.path))
                })
            };
            let shared_key = move || -> Option<Arc<str>> {
                let (path, cover_path) = item.with(|s| {
                    s.as_ref()
                        .map(|x| (x.path.clone(), x.cover_path.clone()))
                        .unwrap_or_default()
                });
                if path.is_empty() {
                    return None;
                }
                let dup_count =
                    series_list.with(|list| list.iter().filter(|s| s.path == path).count());
                store::card_shared_element_key(
                    is_favorites,
                    &path,
                    cover_path.as_deref(),
                    dup_count,
                )
            };
            let cover_radius = move || px(concentric_radius(theme().radius.0 * 1.5, 1.0).max(4.0));

            let is_novel =
                move || item.with(|s| s.as_ref().is_some_and(|x| x.media_kind == MediaKind::Novel));
            let cover_area = view()
                .w_full()
                .h(move || px((card_w.get() * 1.32).round()))
                .relative()
                .child(
                    view()
                        .w_full()
                        .h_full()
                        .rounded_t(cover_radius)
                        .overflow_hidden()
                        .bg(move || surface_color(SurfaceRole::Inset))
                        .child(when(
                            move || !is_lifted(),
                            move || {
                                view()
                                    .w_full()
                                    .h_full()
                                    .rounded_t(cover_radius)
                                    .overflow_hidden()
                                    .shared_element(shared_key)
                                    .shared_transition(shared_element_transition)
                                    .child(
                                        series_card_button(
                                            move || {
                                                Some(SharedString::from(item.with(|s| {
                                                    s.as_ref()
                                                        .map(|x| x.name.clone())
                                                        .unwrap_or_default()
                                                })))
                                            },
                                            move || {
                                                if let Some(s) = item.get_untracked() {
                                                    if !is_favorites && store::select_mode() {
                                                        store::toggle_selected(&s.path);
                                                    } else {
                                                        store::open_series_from_grid(
                                                            is_favorites,
                                                            s.path,
                                                            at.index(),
                                                        );
                                                    }
                                                }
                                            },
                                        )
                                        .w_full()
                                        .h_full()
                                        .active(|s| s.opacity(0.92))
                                        .child(
                                            cover_image(
                                                move || {
                                                    item.with(|s| {
                                                        s.as_ref()
                                                            .and_then(|x| x.cover_path.clone())
                                                    })
                                                },
                                                ResizeMode::Cover,
                                            ),
                                        ),
                                    )
                            },
                        )),
                )
                .child(when(
                    move || !is_favorites && store::select_mode(),
                    move || {
                        view()
                            .absolute()
                            .top(px(8.0))
                            .left(px(8.0))
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(move || radius_tier(RadiusTier::Sm))
                            .border_1()
                            .border_color(move || {
                                if is_sel() {
                                    theme().primary
                                } else {
                                    border_color(BorderRole::Subtle)
                                }
                            })
                            .bg(move || {
                                if is_sel() {
                                    theme().primary
                                } else {
                                    surface_color(SurfaceRole::Raised).opacity(0.88)
                                }
                            })
                            .items_center()
                            .justify_center()
                            .pointer_events(PointerEvents::None)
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
                        .bg(move || surface_color(SurfaceRole::Raised).opacity(0.90))
                        .items_center()
                        .justify_center()
                        .pointer_events(PointerEvents::None)
                        .child(icons::svg_icon(icons::STAR_FILLED, 13.0, || {
                            color("star-active")
                        }))
                }))
                .child(media_kind_corner_badge(is_novel))
                .child(when(
                    move || show_touch_action && !(!is_favorites && store::select_mode()),
                    move || {
                        series_card_touch_action_button(
                            move || Some(SharedString::from(t("ActionMore"))),
                            move || {
                                if let Some(s) = item.get_untracked() {
                                    open_series_action_sheet(s);
                                }
                            },
                        )
                    },
                ));

            let footer_area = series_card_button(None::<SharedString>, move || {
                if let Some(s) = item.get_untracked() {
                    if !is_favorites && store::select_mode() {
                        store::toggle_selected(&s.path);
                    } else {
                        store::open_series_from_grid(is_favorites, s.path, at.index());
                    }
                }
            })
            .w_full()
            .min_w(px(0.0))
            .overflow_hidden()
            .flex_1()
            .px_2p5()
            .py_2()
            .rounded_b(cover_radius)
            .justify_between()
            .gap_1()
            .child(
                text(move || item.with(|s| s.as_ref().map(|x| x.name.clone()).unwrap_or_default()))
                    .w_full()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .number_of_lines(1)
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if is_sel() {
                            theme().accent_foreground
                        } else {
                            text_color_role(TextRole::Primary)
                        }
                    }),
            )
            .child(
                view()
                    .w_full()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_1p5()
                    .child(when(
                        move || {
                            let st = status_fn();
                            st != ReadingStatus::None && st != ReadingStatus::Completed
                        },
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
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .text_xs()
                        .tabular_nums()
                        .text_color(move || text_color_role(TextRole::Secondary)),
                    ),
            );

            let card_body = view()
                .w_full()
                .overflow_hidden()
                .h(move || px((card_w.get() * 1.32).round() + 64.0))
                .rounded(move || radius_tier(RadiusTier::Lg))
                .border_1()
                .border_color(move || {
                    if is_sel() {
                        theme().primary
                    } else {
                        border_color(BorderRole::Subtle)
                    }
                })
                .bg(move || {
                    if is_sel() {
                        control_color(ControlRole::Selected)
                    } else {
                        surface_color(SurfaceRole::Raised)
                    }
                })
                .hover(move |s| {
                    s.border_color(move || {
                        if is_sel() {
                            theme().primary
                        } else {
                            border_color(BorderRole::Focus)
                        }
                    })
                    .bg(move || {
                        if is_sel() {
                            control_color(ControlRole::Selected)
                        } else {
                            surface_color(SurfaceRole::Inset)
                        }
                    })
                })
                .transition_colors()
                .duration(move || effective_duration_for(MotionToken::Hover))
                .child(cover_area)
                .child(footer_area);

            if is_mobile {
                card_body.into_element()
            } else {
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
                            if let Some(s) = item.get_untracked()
                                && let Err(err) =
                                    bento::shell::reveal_in_file_manager(Path::new(&s.path))
                            {
                                store::notices().notify_bad(err.to_string());
                            }
                        },
                    ))
                    .into_element()
            }
        },
    )
    .key(format!("series-grid-{cols}"))
    .keys(move || {
        series_list.with(|items| items.iter().map(|s| s.path.clone()).collect::<Vec<_>>())
    })
    .columns(cols as u32)
    .column_gap(px(gap))
    .row_gap(px(gap))
    .estimated_item_size(px(est_h))
    .viewport(ListViewport::Parent)
}
