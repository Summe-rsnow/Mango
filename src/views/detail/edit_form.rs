//! Inline metadata & tag edit form inside the Series Detail view.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesDetail};
use crate::store;
use crate::ui::{
    ButtonKind, action, card, form_field, t, tag_input, text_field_reactive, textarea_reactive,
};

fn two_or_one_row(
    compact: Memo<bool>,
    left: impl Fn() -> AnyElement + 'static,
    right: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    dynamic(move || {
        if compact.get() {
            view()
                .w_full()
                .gap_3()
                .child(left())
                .child(right())
                .into_element()
        } else {
            view()
                .w_full()
                .flex_row()
                .gap_3()
                .child(view().flex_1().min_w(px(0.0)).child(left()))
                .child(view().flex_1().min_w(px(0.0)).child(right()))
                .into_element()
        }
    })
}

pub(super) fn inline_edit_form(is_mobile: bool, compact: Memo<bool>) -> impl IntoElement {
    let initial = untracked(store::detail).unwrap_or_else(|| SeriesDetail {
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
        media_kind: MediaKind::Comic,
    });

    let series_path = initial.path;
    let name_sig = signal(initial.name);
    let author_sig = signal(initial.author.unwrap_or_default());
    let lang_sig = signal(initial.language.unwrap_or_default());
    let type_sig = signal(initial.r#type.unwrap_or_default());
    let tags_sig = signal(initial.tags);
    let summary_sig = signal(initial.summary.unwrap_or_default());

    let cancel_btn = action(
        ButtonKind::Secondary,
        move || SharedString::from(t("EditCancel")),
        || store::set_detail_edit_mode(false),
    );
    let save_btn = action(
        ButtonKind::Primary,
        move || SharedString::from(t("EditSave")),
        move || match store::update_series_meta(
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
        },
    );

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
        .child(two_or_one_row(
            compact,
            move || {
                form_field(
                    move || SharedString::from(t("EditNameLabel")),
                    text_field_reactive(
                        move || name_sig.get(),
                        move || t("EditNameLabel").to_owned(),
                        move || SharedString::from(t("EditNameLabel")),
                        move |v| name_sig.set(v.to_owned()),
                    ),
                )
                .into_element()
            },
            move || {
                form_field(
                    move || SharedString::from(t("EditAuthorLabel")),
                    text_field_reactive(
                        move || author_sig.get(),
                        move || t("EditAuthorLabel").to_owned(),
                        move || SharedString::from(t("EditAuthorLabel")),
                        move |v| author_sig.set(v.to_owned()),
                    ),
                )
                .into_element()
            },
        ))
        .child(two_or_one_row(
            compact,
            move || {
                form_field(
                    move || SharedString::from(t("EditLanguageLabel")),
                    text_field_reactive(
                        move || lang_sig.get(),
                        move || t("EditLanguageLabel").to_owned(),
                        move || SharedString::from(t("EditLanguageLabel")),
                        move |v| lang_sig.set(v.to_owned()),
                    ),
                )
                .into_element()
            },
            move || {
                form_field(
                    move || SharedString::from(t("EditTypeLabel")),
                    text_field_reactive(
                        move || type_sig.get(),
                        move || t("EditTypeLabel").to_owned(),
                        move || SharedString::from(t("EditTypeLabel")),
                        move |v| type_sig.set(v.to_owned()),
                    ),
                )
                .into_element()
            },
        ))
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
                .child(if is_mobile {
                    view()
                        .min_h(px(44.0))
                        .justify_center()
                        .child(cancel_btn)
                        .into_element()
                } else {
                    cancel_btn.into_element()
                })
                .child(if is_mobile {
                    view()
                        .min_h(px(44.0))
                        .justify_center()
                        .child(save_btn)
                        .into_element()
                } else {
                    save_btn.into_element()
                }),
        )
}
