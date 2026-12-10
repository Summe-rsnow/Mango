//! Virtualized comic chapter grid and novel chapter list inside the Series Detail view.

use bento::shell::{page_horizontal_padding, LayoutMetrics, ViewportClass};
use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use crate::db::models::{ChapterSummary, MediaKind};
use crate::i18n;
use crate::store;
use crate::ui::{cover_image, focus_ring, radius, t, MOTION_FAST_MS};

pub(super) fn chapters_section(is_mobile: bool, viewport_w: Signal<f32>) -> impl IntoElement {
    let chapters = computed(|| store::detail().map(|d| d.chapters).unwrap_or_default());
    let is_novel = computed(|| {
        store::detail().is_some_and(|d| d.media_kind == MediaKind::Novel)
    });
    let reduced = reduce_motion();

    let (pad_l, pad_r) = page_horizontal_padding();
    let metrics = LayoutMetrics::current();
    let comic_cols = computed(move || {
        let inner_w = (viewport_w.get() - pad_l - pad_r).max(120.0);
        let tile_w = metrics.compute_tile_width(inner_w, 12.0);
        (((inner_w + 12.0) / (tile_w + 12.0)).floor() as usize).clamp(2, 4)
    });
    let novel_cols = computed(move || {
        if ViewportClass::from_width(viewport_w.get(), is_mobile).is_compact() {
            1usize
        } else {
            2usize
        }
    });

    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(move || t("ReaderChapters"))
                        .role(AccessibilityRole::Header)
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(move || {
                        let count = chapters.with(Vec::len);
                        if is_novel.get() {
                            i18n::novel_chapters_count(store::locale(), count)
                        } else {
                            i18n::chapters_count(store::locale(), count)
                        }
                    })
                    .text_xs()
                    .tabular_nums()
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            when(move || is_novel.get(), move || {
                dynamic(move || {
                    let cols = novel_cols.get();
                    untracked(move || novel_chapters_list(chapters, cols, is_mobile, reduced))
                })
            })
            .otherwise(move || {
                dynamic(move || {
                    let cols = comic_cols.get();
                    untracked(move || comic_chapters_grid(chapters, cols, reduced))
                })
            }),
        )
}

fn novel_chapters_list(
    chapters: Memo<Vec<ChapterSummary>>,
    cols: usize,
    is_mobile: bool,
    reduced: bool,
) -> impl IntoElement {
    let row_h = if is_mobile { 48.0 } else { 44.0 };
    virtual_list(
        move || chapters.with(Vec::len),
        move |at| {
            let ch = computed(move || chapters.with(|c| c.get(at.index()).cloned()));
            let is_current = computed(move || {
                let Some(prog) = store::detail_progress() else {
                    return false;
                };
                ch.with(|c| c.as_ref().is_some_and(|x| x.path == prog.chapter_path))
            });
            base_button()
                .on_press(move || {
                    if let (Some(d), Some(c)) = (untracked(store::detail), ch.get_untracked()) {
                        store::open_reader(d.path, c.path);
                    }
                })
                .accessibility_label(move || {
                    SharedString::from(
                        ch.with(|c| c.as_ref().map(|x| x.name.clone()).unwrap_or_default()),
                    )
                })
                .w_full()
                .h(px(row_h))
                .px_3()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2p5()
                .rounded(radius)
                .border_1()
                .border_color(move || {
                    if is_current.get() {
                        theme().primary
                    } else {
                        theme().border
                    }
                })
                .bg(move || {
                    if is_current.get() {
                        theme().accent
                    } else {
                        theme().card
                    }
                })
                .hover(|s| s.border_color(move || theme().primary))
                .when(!reduced, |b| b.active(|s| s.opacity(0.92)))
                .focus_visible(focus_ring)
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(
                            text(move || format!("{:02}", at.index() + 1))
                                .w(px(28.0))
                                .flex_shrink_0()
                                .text_xs()
                                .tabular_nums()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || {
                                    if is_current.get() {
                                        theme().primary
                                    } else {
                                        theme().muted_foreground
                                    }
                                }),
                        )
                        .child(
                            text(move || {
                                ch.with(|c| c.as_ref().map(|x| x.name.clone()).unwrap_or_default())
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .number_of_lines(1)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if is_current.get() {
                                    theme().accent_foreground
                                } else {
                                    theme().foreground
                                }
                            }),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_shrink_0()
                        .child(when(move || is_current.get(), || {
                            view()
                                .px_1p5()
                                .h(px(18.0))
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(move || theme().primary)
                                .child(
                                    text(move || t("NovelReading"))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().primary_foreground),
                                )
                        }))
                        .child(
                            text(move || {
                                let count = ch.with(|c| c.as_ref().map_or(0, |x| x.image_count));
                                i18n::novel_char_count(store::locale(), count)
                            })
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                        ),
                )
        },
    )
    .key(format!("novel-ch-list-{cols}"))
    .keys(move || {
        chapters.with(|list| list.iter().map(|c| c.path.clone()).collect::<Vec<_>>())
    })
    .columns(cols as u32)
    .column_gap(px(10.0))
    .row_gap(px(8.0))
    .estimated_item_size(px(row_h))
    .viewport(ListViewport::Parent)
}

fn comic_chapters_grid(
    chapters: Memo<Vec<ChapterSummary>>,
    cols: usize,
    reduced: bool,
) -> impl IntoElement {
    virtual_list(
        move || chapters.with(Vec::len),
        move |at| {
            let ch = computed(move || chapters.with(|c| c.get(at.index()).cloned()));
            base_button()
                .on_press(move || {
                    if let (Some(d), Some(c)) = (untracked(store::detail), ch.get_untracked()) {
                        store::open_reader(d.path, c.path);
                    }
                })
                .accessibility_label(move || {
                    SharedString::from(
                        ch.with(|c| c.as_ref().map(|x| x.name.clone()).unwrap_or_default()),
                    )
                })
                .w_full()
                .h(px(200.0))
                .overflow_hidden()
                .rounded(radius)
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .hover(|s| s.border_color(move || theme().primary))
                .when(!reduced, |b| b.active(|s| s.opacity(0.92)))
                .transition_transform()
                .duration(MOTION_FAST_MS)
                .focus_visible(focus_ring)
                .child(
                    view().w_full().h(px(142.0)).overflow_hidden().child(cover_image(
                        move || {
                            ch.with(|c| c.as_ref().and_then(|x| x.images.first().cloned()))
                        },
                        ResizeMode::Cover,
                    )),
                )
                .child(
                    view()
                        .flex_1()
                        .px_2()
                        .py_1p5()
                        .justify_between()
                        .child(
                            text(move || {
                                ch.with(|c| c.as_ref().map(|x| x.name.clone()).unwrap_or_default())
                            })
                            .w_full()
                            .number_of_lines(1)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                        )
                        .child(
                            text(move || {
                                let count = ch.with(|c| c.as_ref().map_or(0, |x| x.image_count));
                                i18n::pages_count(store::locale(), count)
                            })
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                        ),
                )
        },
    )
    .key(format!("comic-ch-grid-{cols}"))
    .keys(move || {
        chapters.with(|list| list.iter().map(|c| c.path.clone()).collect::<Vec<_>>())
    })
    .columns(cols as u32)
    .column_gap(px(12.0))
    .row_gap(px(12.0))
    .estimated_item_size(px(200.0))
    .viewport(ListViewport::Parent)
}
