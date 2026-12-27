//! Hero section of the Series Detail view (cover art with §06 Shared Element `X` target,
//! metadata chips, tags, summary, and Continue Reading CTA).

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus};
use crate::i18n;
use crate::store;
use crate::ui::{
    BorderRole, ButtonKind, MotionToken, RadiusTier, SurfaceRole, TextRole, action_sm,
    action_with_icon, border_color, cover_edit_scrim_button, cover_image, icons, radius_tier,
    shared_element_transition, status_badge_reactive, surface_color, t, text_color_role,
    touch_action_with_icon, trigger_layout_animation,
};

fn cover_card(is_mobile: bool, compact: bool) -> impl IntoElement {
    let w = if compact { 148.0 } else { 176.0 };
    let h = if compact { 208.0 } else { 248.0 };

    view()
        .test_id("detail-hero-cover")
        .shared_element(store::detail_shared_element_key)
        .shared_transition(shared_element_transition)
        .w(px(w))
        .h(px(h))
        .flex_shrink_0()
        .relative()
        .rounded(move || radius_tier(RadiusTier::Lg))
        .overflow_hidden()
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised))
        .child(cover_image(
            || store::detail().and_then(|d| d.cover_path),
            ResizeMode::Cover,
        ))
        .child(when(store::detail_edit_mode, move || {
            cover_edit_scrim_button(
                is_mobile,
                move || SharedString::from(t("ChangeCover")),
                || {
                    if let Some(d) = untracked(store::detail) {
                        store::open_cover_picker(&d.path);
                    }
                },
            )
        }))
}

fn metadata_column(is_mobile: bool) -> impl IntoElement {
    let brief_expanded = signal(false);

    view()
        .w_full()
        .min_w(px(0.0))
        .gap_3()
        .child(
            view()
                .w_full()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || store::detail().map(|d| d.name).unwrap_or_default())
                        .role(AccessibilityRole::Header)
                        .min_w(px(0.0))
                        .flex_1()
                        .overflow_hidden()
                        .number_of_lines(1)
                        .truncate()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(when(
                    || store::detail().is_some_and(|d| d.status != ReadingStatus::None),
                    || {
                        status_badge_reactive(|| {
                            store::detail()
                                .map(|d| d.status)
                                .unwrap_or(ReadingStatus::None)
                        })
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_x_5()
                .gap_y_1p5()
                .child(when(
                    || {
                        store::detail()
                            .and_then(|d| d.author)
                            .is_some_and(|s| !s.trim().is_empty())
                    },
                    || {
                        meta_chip(
                            move || SharedString::from(t("EditAuthorLabel")),
                            || store::detail().and_then(|d| d.author).unwrap_or_default(),
                        )
                    },
                ))
                .child(when(
                    || {
                        store::detail()
                            .and_then(|d| d.language)
                            .is_some_and(|s| !s.trim().is_empty())
                    },
                    || {
                        meta_chip(
                            move || SharedString::from(t("EditLanguageLabel")),
                            || store::detail().and_then(|d| d.language).unwrap_or_default(),
                        )
                    },
                ))
                .child(when(
                    || {
                        store::detail()
                            .and_then(|d| d.r#type)
                            .is_some_and(|s| !s.trim().is_empty())
                    },
                    || {
                        meta_chip(
                            move || SharedString::from(t("EditTypeLabel")),
                            || store::detail().and_then(|d| d.r#type).unwrap_or_default(),
                        )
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
            move || {
                let has_long_summary = move || {
                    store::detail().and_then(|d| d.summary).is_some_and(|s| {
                        let tr = s.trim();
                        tr.chars().count() > 72 || tr.contains('\n')
                    })
                };
                view()
                    .w_full()
                    .min_w(px(0.0))
                    .gap_1()
                    .child(dynamic(move || {
                        let body = text(move || {
                            store::detail().and_then(|d| d.summary).unwrap_or_default()
                        })
                        .w_full()
                        .min_w(px(0.0))
                        .text_sm()
                        .text_color(move || theme().muted_foreground);
                        if brief_expanded.get() {
                            body.into_element()
                        } else {
                            body.number_of_lines(3).into_element()
                        }
                    }))
                    .child(when(has_long_summary, move || {
                        view()
                            .test_id("detail-brief-toggle")
                            .flex_row()
                            .justify_end()
                            .child(action_sm(
                                ButtonKind::Ghost,
                                move || {
                                    SharedString::from(if brief_expanded.get() {
                                        t("DetailBriefCollapse")
                                    } else {
                                        t("DetailBriefExpand")
                                    })
                                },
                                move || {
                                    trigger_layout_animation(MotionToken::Layout);
                                    brief_expanded.update(|v| *v = !*v);
                                },
                            ))
                    }))
            },
        ))
        .child(when(
            || {
                store::detail_progress().is_some()
                    || store::detail().is_some_and(|d| !d.chapters.is_empty())
            },
            move || {
                let has_progress = move || store::detail_progress().is_some();
                let open_cta = || {
                    if let Some(prog) = untracked(store::detail_progress) {
                        store::open_reader(prog.series_path, prog.chapter_path);
                    } else if let Some(d) = untracked(store::detail)
                        && let Some(first) = d.chapters.first()
                    {
                        store::open_reader(d.path, first.path.clone());
                    }
                };
                let cta_label = move || {
                    SharedString::from(if has_progress() {
                        t("ContinueReading")
                    } else {
                        t("StartReading")
                    })
                };
                let progress_subtitle = move || -> String {
                    let Some(prog) = store::detail_progress() else {
                        return String::new();
                    };
                    let (is_novel, ch_info) = store::detail().map_or((false, None), |d| {
                        let novel = d.media_kind == MediaKind::Novel;
                        let ch = d.chapters.into_iter().find(|c| c.path == prog.chapter_path);
                        (novel, ch)
                    });
                    if is_novel {
                        match ch_info {
                            Some(ch) => match i18n::novel_progress(
                                prog.page_index as usize,
                                ch.image_count as usize,
                            ) {
                                Some(pct) => format!("{} · {pct}", ch.name),
                                None => ch.name,
                            },
                            None => String::new(),
                        }
                    } else {
                        match ch_info {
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
                        }
                    }
                };

                let cta_btn = if is_mobile {
                    touch_action_with_icon(ButtonKind::Primary, icons::PLAY, cta_label, open_cta)
                        .into_element()
                } else {
                    action_with_icon(
                        ButtonKind::Primary,
                        icons::PLAY,
                        cta_label,
                        || false,
                        open_cta,
                    )
                    .into_element()
                };

                view()
                    .pt_1()
                    .w_full()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(view().flex_shrink_0().child(cta_btn))
                    .child(when(
                        move || !progress_subtitle().is_empty(),
                        move || {
                            text(progress_subtitle)
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .number_of_lines(1)
                                .truncate()
                                .text_xs()
                                .tabular_nums()
                                .text_color(move || text_color_role(TextRole::Secondary))
                        },
                    ))
            },
        ))
}

pub(super) fn hero_section(is_mobile: bool, compact: Memo<bool>) -> impl IntoElement {
    dynamic(move || {
        let is_cmp = compact.get();
        if is_cmp {
            view()
                .w_full()
                .items_center()
                .gap_4()
                .child(cover_card(is_mobile, true))
                .child(metadata_column(is_mobile))
                .into_element()
        } else {
            view()
                .w_full()
                .flex_row()
                .items_start()
                .gap_6()
                .child(cover_card(is_mobile, false))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(metadata_column(is_mobile)),
                )
                .into_element()
        }
    })
}

fn meta_chip(
    label: impl IntoReactive<SharedString>,
    value: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            text(label)
                .flex_shrink_0()
                .text_xs()
                .text_color(move || text_color_role(TextRole::Secondary)),
        )
        .child(
            text(":")
                .flex_shrink_0()
                .text_xs()
                .text_color(move || text_color_role(TextRole::Secondary)),
        )
        .child(
            text(value)
                .min_w(px(0.0))
                .number_of_lines(2)
                .text_xs()
                .tabular_nums()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || text_color_role(TextRole::Primary)),
        )
}
