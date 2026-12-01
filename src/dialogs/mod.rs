//! Modal dialog overlays for Mango: About/Updates, Quick Edit, and Cover Picker.

use nsh_base::{button as base_button, theme};
use nsh_core::file_dialog::{FileFilter, OpenDialog};
use nsh_core::prelude::*;

use crate::store;
use crate::ui::{
    action, action_with_icon, cover_image, empty_state, focus_ring, form_field,
    icon_action_with_tip, icons, modal_dialog, radius, t, tag_input, text_field_reactive,
    textarea_reactive, ButtonKind, IconKind, MOTION_FAST_MS,
};

/// About & GitHub Releases update-check modal overlay.
pub fn about_dialog_overlay() -> impl IntoElement {
    when(store::about_open, || {
        bento::updater::about_dialog_with_tagline(
            crate::APP_META,
            move || SharedString::from(t("AppTagline")),
            store::update_status,
            || store::check_for_updates(crate::APP_META),
            || store::set_about_open(false),
        )
    })
}

/// Quick Edit series metadata modal overlay.
pub fn quick_edit_dialog_overlay() -> impl IntoElement {
    when(store::quick_edit_open, || {
        modal_dialog(
            500.0,
            store::close_quick_edit,
            view()
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || t("EditTitle"))
                                .role(AccessibilityRole::Header)
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(icon_action_with_tip(
                            IconKind::Subtle,
                            icons::CLOSE,
                            move || SharedString::from(t("EditCancel")),
                            move || SharedString::from(t("EditCancel")),
                            || false,
                            store::close_quick_edit,
                        )),
                )
                .child(
                    view()
                        .gap_3()
                        .child(form_field(
                            move || SharedString::from(t("EditNameLabel")),
                            text_field_reactive(
                                move || store::quick_edit_draft().name,
                                move || t("EditNameLabel").to_owned(),
                                move || SharedString::from(t("EditNameLabel")),
                                |v| store::set_quick_edit_name(v),
                            ),
                        ))
                        .child(
                            view()
                                .flex_row()
                                .gap_3()
                                .child(
                                    view().flex_1().child(form_field(
                                        move || SharedString::from(t("EditAuthorLabel")),
                                        text_field_reactive(
                                            move || store::quick_edit_draft().author,
                                            move || t("EditAuthorLabel").to_owned(),
                                            move || SharedString::from(t("EditAuthorLabel")),
                                            |v| store::set_quick_edit_author(v),
                                        ),
                                    )),
                                )
                                .child(
                                    view().flex_1().child(form_field(
                                        move || SharedString::from(t("EditLanguageLabel")),
                                        text_field_reactive(
                                            move || store::quick_edit_draft().language,
                                            move || t("EditLanguageLabel").to_owned(),
                                            move || SharedString::from(t("EditLanguageLabel")),
                                            |v| store::set_quick_edit_language(v),
                                        ),
                                    )),
                                ),
                        )
                        .child(form_field(
                            move || SharedString::from(t("EditTypeLabel")),
                            text_field_reactive(
                                move || store::quick_edit_draft().r#type,
                                move || t("EditTypeLabel").to_owned(),
                                move || SharedString::from(t("EditTypeLabel")),
                                |v| store::set_quick_edit_type(v),
                            ),
                        ))
                        .child(form_field(
                            move || SharedString::from(t("EditTagsLabel")),
                            tag_input(
                                move || store::quick_edit_draft().tags,
                                move || t("EditTagsPlaceholder").to_owned(),
                                store::set_quick_edit_tags,
                            ),
                        ))
                        .child(form_field(
                            move || SharedString::from(t("EditSummaryLabel")),
                            textarea_reactive(
                                move || store::quick_edit_draft().summary,
                                move || t("EditSummaryLabel").to_owned(),
                                move || SharedString::from(t("EditSummaryLabel")),
                                |v| store::set_quick_edit_summary(v),
                            ),
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .justify_end()
                        .gap_2()
                        .child(action(
                            ButtonKind::Secondary,
                            move || SharedString::from(t("EditCancel")),
                            store::close_quick_edit,
                        ))
                        .child(action(
                            ButtonKind::Primary,
                            move || SharedString::from(t("EditSave")),
                            store::save_quick_edit,
                        )),
                ),
        )
    })
}

/// Cover Picker modal overlay (upload local image or pick from chapter pages).
pub fn cover_picker_dialog_overlay() -> impl IntoElement {
    when(store::cover_picker_open, || {
        modal_dialog(
            580.0,
            store::close_cover_picker,
            view()
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || t("ChangeCover"))
                                .role(AccessibilityRole::Header)
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(icon_action_with_tip(
                            IconKind::Subtle,
                            icons::CLOSE,
                            move || SharedString::from(t("EditCancel")),
                            move || SharedString::from(t("EditCancel")),
                            || false,
                            store::close_cover_picker,
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(move || t("SelectFromChapters"))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(action_with_icon(
                            ButtonKind::Secondary,
                            icons::UPLOAD,
                            move || SharedString::from(t("UploadFile")),
                            || false,
                            || {
                                spawn(async move {
                                    let dialog = OpenDialog::files().filter(FileFilter::new(
                                        t("DialogImageFilter"),
                                        ["png", "jpg", "jpeg", "webp", "bmp", "gif"],
                                    ));
                                    match pick_paths(dialog).await {
                                        Ok(Some(paths)) => {
                                            if let Some(first) = paths.into_iter().next() {
                                                store::pick_cover(&first.to_string_lossy());
                                            }
                                        }
                                        Ok(None) => {}
                                        Err(err) => store::notices().notify_bad(err),
                                    }
                                });
                            },
                        )),
                )
                .child(
                    when(
                        move || store::cover_candidates().is_empty(),
                        || {
                            view()
                                .h(px(180.0))
                                .rounded(radius)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(empty_state(
                                    move || SharedString::from(t("NoCandidates")),
                                    || SharedString::from(""),
                                ))
                        },
                    )
                    .otherwise(|| {
                        scroll()
                            .h(px(320.0))
                            .rounded(radius)
                            .border_1()
                            .border_color(move || theme().border)
                            .bg(move || theme().muted)
                            .child(
                                view()
                                    .p_3()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_3()
                                    .child(each(
                                        store::cover_candidates,
                                        |p| p.clone(),
                                        |path_sig, idx_sig| {
                                            let reduced = reduce_motion();
                                            base_button()
                                                .on_press(move || {
                                                    let p = path_sig.get_untracked();
                                                    store::pick_cover(&p);
                                                })
                                                .accessibility_label(move || {
                                                    SharedString::from(format!(
                                                        "{} #{}",
                                                        t("ChangeCover"),
                                                        idx_sig.get() + 1
                                                    ))
                                                })
                                                .w(px(112.0))
                                                .h(px(156.0))
                                                .overflow_hidden()
                                                .rounded(radius)
                                                .border_1()
                                                .border_color(move || theme().border)
                                                .bg(move || theme().card)
                                                .hover(|s| s.border_color(move || theme().primary))
                                                .when(!reduced, |b| b.active(|s| s.scale(0.97)))
                                                .transition_transform()
                                                .duration(MOTION_FAST_MS)
                                                .focus_visible(focus_ring)
                                                .child(cover_image(
                                                    move || {
                                                        let p = path_sig.get();
                                                        store::request_image(&p);
                                                        Some(p)
                                                    },
                                                    ResizeMode::Cover,
                                                ))
                                        },
                                    )),
                            )
                    }),
                )
                .child(
                    view().flex_row().justify_end().child(action(
                        ButtonKind::Ghost,
                        move || SharedString::from(t("EditCancel")),
                        store::close_cover_picker,
                    )),
                ),
        )
    })
}
