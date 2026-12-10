//! Hero section of the Series Detail view (cover art, metadata chips, tags, summary, and Continue Reading CTA).

use nsh_base::{button as base_button, theme};
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus};
use crate::i18n;
use crate::store;
use crate::ui::{
    action_with_icon, color, cover_image, focus_ring, icons, status_badge_reactive, t, ButtonKind,
};

pub(super) fn hero_section() -> impl IntoElement {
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
                                let (is_novel, ch_info) =
                                    store::detail().map_or((false, None), |d| {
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
