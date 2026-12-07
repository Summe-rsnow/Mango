//! Series Detail view: toolbar, hero metadata & cover, inline edit form, and chapters grid.

use std::path::Path;

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus};
use crate::i18n;
use crate::store;
use crate::ui::{
    action, action_with_icon, card, color, cover_image, empty_state, filter_chip, focus_ring,
    form_field, icon_action_with_tip, icons, radius, status_badge_reactive, t, tag_input,
    text_field_reactive, textarea_reactive, ButtonKind, IconKind, MOTION_FAST_MS,
};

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
                        .child(icons::svg_icon(
                            icons::STAR_FILLED,
                            14.0,
                            move || {
                                if is_fav() {
                                    color("star-active")
                                } else {
                                    theme().muted_foreground.opacity(0.5)
                                }
                            },
                        ))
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

fn hero_section() -> impl IntoElement {
    let reduced = reduce_motion();

    view()
        .flex_row()
        .items_start()
        .gap_6()
        .child(
            view()
                .w(px(176.0))
                .h(px(248.0))
                .flex_shrink_0()
                .relative()
                .rounded_xl()
                .overflow_hidden()
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .child(cover_image(
                    || store::detail().and_then(|d| d.cover_path),
                    ResizeMode::Cover,
                ))
                .child(when(store::detail_edit_mode, move || {
                    base_button()
                        .on_press(|| {
                            if let Some(d) = untracked(store::detail) {
                                store::open_cover_picker(&d.path);
                            }
                        })
                        .accessibility_label(move || SharedString::from(t("ChangeCover")))
                        .absolute()
                        .inset_0()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .bg(move || color("scrim"))
                        .hover(|s| s.opacity(0.95))
                        .when(!reduced, |b| b.active(|s| s.opacity(0.85)))
                        .focus_visible(focus_ring)
                        .child(icons::svg_icon(icons::CAMERA, 24.0, move || {
                            theme().primary_foreground
                        }))
                        .child(
                            text(move || t("ChangeCover"))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().primary_foreground),
                        )
                })),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            text(move || {
                                store::detail().map(|d| d.name).unwrap_or_default()
                            })
                            .role(AccessibilityRole::Header)
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground),
                        )
                        .child(status_badge_reactive(|| {
                            store::detail()
                                .map(|d| d.status)
                                .unwrap_or(ReadingStatus::None)
                        })),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_x_5()
                        .gap_y_1p5()
                        .child(meta_chip(
                            move || SharedString::from(t("EditAuthorLabel")),
                            || {
                                store::detail()
                                    .and_then(|d| d.author)
                                    .unwrap_or_else(|| "—".to_owned())
                            },
                        ))
                        .child(meta_chip(
                            move || SharedString::from(t("EditLanguageLabel")),
                            || {
                                store::detail()
                                    .and_then(|d| d.language)
                                    .unwrap_or_else(|| "—".to_owned())
                            },
                        ))
                        .child(meta_chip(
                            move || SharedString::from(t("EditTypeLabel")),
                            || {
                                store::detail()
                                    .and_then(|d| d.r#type)
                                    .unwrap_or_else(|| "—".to_owned())
                            },
                        ))
                        .child(meta_chip(
                            move || SharedString::from(t("ReaderChapters")),
                            || {
                                let (count, is_novel) = store::detail().map_or((0, false), |d| {
                                    (d.chapters.len(), d.media_kind == MediaKind::Novel)
                                });
                                if is_novel {
                                    i18n::novel_chapters_count(store::locale(), count)
                                } else {
                                    i18n::chapters_count(store::locale(), count)
                                }
                            },
                        )),
                )
                .child(when(
                    || store::detail().is_some_and(|d| !d.tags.is_empty()),
                    || {
                        view().flex_row().flex_wrap().gap_1p5().child(each(
                            || store::detail().map(|d| d.tags).unwrap_or_default(),
                            |tag| tag.clone(),
                            |tag_sig, _| {
                                view()
                                    .px_2p5()
                                    .h(px(22.0))
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(move || theme().border)
                                    .bg(move || theme().secondary)
                                    .child(
                                        text(move || tag_sig.get())
                                            .text_xs()
                                            .text_color(move || theme().secondary_foreground),
                                    )
                            },
                        ))
                    },
                ))
                .child(when(
                    || {
                        store::detail()
                            .and_then(|d| d.summary)
                            .is_some_and(|s| !s.trim().is_empty())
                    },
                    || {
                        text(move || {
                            store::detail()
                                .and_then(|d| d.summary)
                                .unwrap_or_default()
                        })
                        .text_sm()
                        .text_color(move || theme().muted_foreground)
                    },
                ))
                .child(when(
                    || store::detail_progress().is_some(),
                    || {
                        view().pt_1().flex_row().child(action_with_icon(
                            ButtonKind::Primary,
                            icons::PLAY,
                            || {
                                let Some(prog) = store::detail_progress() else {
                                    return SharedString::from(t("ContinueReading"));
                                };
                                let (is_novel, ch_info) = store::detail().map_or((false, None), |d| {
                                    let novel = d.media_kind == MediaKind::Novel;
                                    let ch = d
                                        .chapters
                                        .into_iter()
                                        .find(|c| c.path == prog.chapter_path);
                                    (novel, ch)
                                });
                                if is_novel {
                                    let label = match ch_info {
                                        Some(ch) => match i18n::novel_progress(
                                            prog.page_index as usize,
                                            ch.image_count as usize,
                                        ) {
                                            Some(pct) => format!(
                                                "{}: {} · {pct}",
                                                t("ContinueReading"),
                                                ch.name
                                            ),
                                            None => {
                                                format!("{}: {}", t("ContinueReading"), ch.name)
                                            }
                                        },
                                        None => t("ContinueReading").to_owned(),
                                    };
                                    return SharedString::from(label);
                                }
                                let page_str = match ch_info {
                                    Some(ch) => format!(
                                        "{} · {}",
                                        ch.name,
                                        i18n::page_progress(
                                            store::locale(),
                                            prog.page_index as usize + 1,
                                            ch.image_count.max(1) as usize,
                                        )
                                    ),
                                    None => i18n::page_progress(
                                        store::locale(),
                                        prog.page_index as usize + 1,
                                        prog.page_index as usize + 1,
                                    ),
                                };
                                SharedString::from(format!(
                                    "{}: {page_str}",
                                    t("ContinueReading")
                                ))
                            },
                            || false,
                            || {
                                if let Some(prog) = untracked(store::detail_progress) {
                                    store::open_reader(prog.series_path, prog.chapter_path);
                                }
                            },
                        ))
                    },
                )),
        )
}

fn meta_chip(
    label: impl IntoReactive<SharedString>,
    value: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            text(label)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(value)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().foreground),
        )
}

fn inline_edit_form() -> impl IntoElement {
    let initial = untracked(store::detail).unwrap_or_else(|| crate::db::models::SeriesDetail {
        path: String::new(),
        name: String::new(),
        author: None,
        language: None,
        r#type: None,
        tags: Vec::new(),
        summary: None,
        cover_path: None,
        status: ReadingStatus::None,
        is_favorite: false,
        chapters: Vec::new(),
        media_kind: crate::db::models::MediaKind::Comic,
    });

    let series_path = initial.path;
    let name_sig = signal(initial.name);
    let author_sig = signal(initial.author.unwrap_or_default());
    let lang_sig = signal(initial.language.unwrap_or_default());
    let type_sig = signal(initial.r#type.unwrap_or_default());
    let tags_sig = signal(initial.tags);
    let summary_sig = signal(initial.summary.unwrap_or_default());

    card()
        .p_4()
        .gap_3()
        .child(
            text(move || t("EditTitle"))
                .role(AccessibilityRole::Header)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .child(
                    view().flex_1().child(form_field(
                        move || SharedString::from(t("EditNameLabel")),
                        text_field_reactive(
                            move || name_sig.get(),
                            move || t("EditNameLabel").to_owned(),
                            move || SharedString::from(t("EditNameLabel")),
                            move |v| name_sig.set(v.to_owned()),
                        ),
                    )),
                )
                .child(
                    view().flex_1().child(form_field(
                        move || SharedString::from(t("EditAuthorLabel")),
                        text_field_reactive(
                            move || author_sig.get(),
                            move || t("EditAuthorLabel").to_owned(),
                            move || SharedString::from(t("EditAuthorLabel")),
                            move |v| author_sig.set(v.to_owned()),
                        ),
                    )),
                ),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .child(
                    view().flex_1().child(form_field(
                        move || SharedString::from(t("EditLanguageLabel")),
                        text_field_reactive(
                            move || lang_sig.get(),
                            move || t("EditLanguageLabel").to_owned(),
                            move || SharedString::from(t("EditLanguageLabel")),
                            move |v| lang_sig.set(v.to_owned()),
                        ),
                    )),
                )
                .child(
                    view().flex_1().child(form_field(
                        move || SharedString::from(t("EditTypeLabel")),
                        text_field_reactive(
                            move || type_sig.get(),
                            move || t("EditTypeLabel").to_owned(),
                            move || SharedString::from(t("EditTypeLabel")),
                            move |v| type_sig.set(v.to_owned()),
                        ),
                    )),
                ),
        )
        .child(form_field(
            move || SharedString::from(t("EditTagsLabel")),
            tag_input(
                move || tags_sig.get(),
                move || t("EditTagsPlaceholder").to_owned(),
                move |next| tags_sig.set(next),
            ),
        ))
        .child(form_field(
            move || SharedString::from(t("EditSummaryLabel")),
            textarea_reactive(
                move || summary_sig.get(),
                move || t("EditSummaryLabel").to_owned(),
                move || SharedString::from(t("EditSummaryLabel")),
                move |v| summary_sig.set(v.to_owned()),
            ),
        ))
        .child(
            view()
                .flex_row()
                .justify_end()
                .gap_2()
                .child(action(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("EditCancel")),
                    || store::set_detail_edit_mode(false),
                ))
                .child(action(
                    ButtonKind::Primary,
                    move || SharedString::from(t("EditSave")),
                    move || {
                        match store::update_series_meta(
                            series_path.clone(),
                            name_sig.get_untracked(),
                            Some(author_sig.get_untracked()),
                            Some(lang_sig.get_untracked()),
                            Some(type_sig.get_untracked()),
                            tags_sig.get_untracked(),
                            Some(summary_sig.get_untracked()),
                        ) {
                            Ok(()) => store::set_detail_edit_mode(false),
                            Err(err) => store::notices().notify_bad(err),
                        }
                    },
                )),
        )
}

fn chapters_section() -> impl IntoElement {
    let chapters = computed(|| store::detail().map(|d| d.chapters).unwrap_or_default());
    let is_novel = computed(|| {
        store::detail().is_some_and(|d| d.media_kind == MediaKind::Novel)
    });
    let reduced = reduce_motion();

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
                novel_chapters_list(chapters, reduced)
            })
            .otherwise(move || comic_chapters_grid(chapters, reduced)),
        )
}

fn novel_chapters_list(
    chapters: Memo<Vec<crate::db::models::ChapterSummary>>,
    reduced: bool,
) -> impl IntoElement {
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
                .h(px(44.0))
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
    .keys(move || {
        chapters.with(|list| list.iter().map(|c| c.path.clone()).collect::<Vec<_>>())
    })
    .columns(2)
    .column_gap(px(10.0))
    .row_gap(px(8.0))
    .estimated_item_size(px(44.0))
    .viewport(ListViewport::Parent)
}

fn comic_chapters_grid(
    chapters: Memo<Vec<crate::db::models::ChapterSummary>>,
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
    .keys(move || {
        chapters.with(|list| list.iter().map(|c| c.path.clone()).collect::<Vec<_>>())
    })
    .columns(4)
    .column_gap(px(12.0))
    .row_gap(px(12.0))
    .estimated_item_size(px(200.0))
    .viewport(ListViewport::Parent)
}
