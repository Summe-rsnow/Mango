//! Modal dialog overlays for Mango: About/Updates, Quick Edit, Cover Picker,
//! and Library Directory Removal Confirmation.

use bento::shell::is_mobile_platform;
use bento::ui::{bottom_sheet, confirm_dialog};
use nsh_base::theme;
use nsh_core::file_dialog::FileFilter;
use nsh_core::prelude::*;

use crate::i18n;
use crate::store;
use crate::ui::{
    BorderRole, ButtonKind, IconKind, RadiusTier, SurfaceRole, TextRole, action, action_with_icon,
    border_color, cover_candidate_tile, empty_state, form_field, icon_action_with_tip, icons,
    modal_dialog, radius_tier, surface_color, t, tag_input, text_color_role, text_field_reactive,
    textarea_reactive, touch_action_button,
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

/// Library directory removal confirmation modal overlay (`confirm_dialog`).
pub fn confirm_remove_dir_dialog_overlay() -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    when(
        || store::confirm_remove_dir_target().is_some(),
        move || {
            let desc = move || {
                let target = store::confirm_remove_dir_target().unwrap_or_default();
                SharedString::from(i18n::confirm_remove_dir_desc(store::locale(), &target))
            };
            if is_mobile {
                modal_dialog(
                    420.0,
                    store::cancel_remove_root_dir,
                    view()
                        .gap_4()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2p5()
                                .child(icons::svg_icon(icons::ALERT_TRIANGLE, 18.0, move || {
                                    theme().destructive
                                }))
                                .child(
                                    text(move || t("ConfirmRemoveDirTitle"))
                                        .role(AccessibilityRole::Header)
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().foreground),
                                ),
                        )
                        .child(
                            text(desc)
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(touch_action_button(
                                    ButtonKind::Secondary,
                                    move || SharedString::from(t("EditCancel")),
                                    store::cancel_remove_root_dir,
                                ))
                                .child(touch_action_button(
                                    ButtonKind::Destructive,
                                    move || SharedString::from(t("SettingsRemoveDir")),
                                    store::confirm_remove_root_dir,
                                )),
                        ),
                )
                .into_element()
            } else {
                confirm_dialog(
                    440.0,
                    true,
                    move || SharedString::from(t("ConfirmRemoveDirTitle")),
                    desc,
                    None,
                    move || SharedString::from(t("EditCancel")),
                    move || SharedString::from(t("SettingsRemoveDir")),
                    ButtonKind::Destructive,
                    store::cancel_remove_root_dir,
                    store::confirm_remove_root_dir,
                )
                .into_element()
            }
        },
    )
}

fn quick_edit_fields(single_column: bool) -> impl IntoElement {
    let author_lang = if single_column {
        view()
            .gap_3()
            .child(form_field(
                move || SharedString::from(t("EditAuthorLabel")),
                text_field_reactive(
                    move || store::quick_edit_draft().author,
                    move || t("EditAuthorLabel").to_owned(),
                    move || SharedString::from(t("EditAuthorLabel")),
                    |v| store::set_quick_edit_author(v),
                ),
            ))
            .child(form_field(
                move || SharedString::from(t("EditLanguageLabel")),
                text_field_reactive(
                    move || store::quick_edit_draft().language,
                    move || t("EditLanguageLabel").to_owned(),
                    move || SharedString::from(t("EditLanguageLabel")),
                    |v| store::set_quick_edit_language(v),
                ),
            ))
            .into_element()
    } else {
        view()
            .flex_row()
            .gap_3()
            .child(view().flex_1().min_w(px(0.0)).child(form_field(
                move || SharedString::from(t("EditAuthorLabel")),
                text_field_reactive(
                    move || store::quick_edit_draft().author,
                    move || t("EditAuthorLabel").to_owned(),
                    move || SharedString::from(t("EditAuthorLabel")),
                    |v| store::set_quick_edit_author(v),
                ),
            )))
            .child(view().flex_1().min_w(px(0.0)).child(form_field(
                move || SharedString::from(t("EditLanguageLabel")),
                text_field_reactive(
                    move || store::quick_edit_draft().language,
                    move || t("EditLanguageLabel").to_owned(),
                    move || SharedString::from(t("EditLanguageLabel")),
                    |v| store::set_quick_edit_language(v),
                ),
            )))
            .into_element()
    };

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
        .child(author_lang)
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
        ))
}

/// Quick Edit series metadata modal overlay (bottom sheet on mobile, scrollable modal on desktop).
pub fn quick_edit_dialog_overlay() -> impl IntoElement {
    if is_mobile_platform() {
        bottom_sheet(
            store::quick_edit_open,
            |open| {
                if !open {
                    store::close_quick_edit();
                }
            },
            move || SharedString::from(t("EditTitle")),
            None,
            0.88,
            || {
                view()
                    .w_full()
                    .gap_4()
                    .pb_2()
                    .child(quick_edit_fields(true))
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(touch_action_button(
                                ButtonKind::Secondary,
                                move || SharedString::from(t("EditCancel")),
                                store::close_quick_edit,
                            ))
                            .child(touch_action_button(
                                ButtonKind::Primary,
                                move || SharedString::from(t("EditSave")),
                                store::save_quick_edit,
                            )),
                    )
            },
        )
        .into_element()
    } else {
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
                    .child(scroll().max_h(px(420.0)).child(quick_edit_fields(false)))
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
        .into_element()
    }
}

fn cover_picker_body() -> impl IntoElement {
    view()
        .w_full()
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || t("SelectFromChapters"))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || text_color_role(TextRole::Secondary)),
                )
                .child(action_with_icon(
                    ButtonKind::Secondary,
                    icons::UPLOAD,
                    move || SharedString::from(t("UploadFile")),
                    || false,
                    || {
                        spawn(async move {
                            let dialog = file_dialog().filter(FileFilter::new(
                                t("DialogImageFilter"),
                                ["png", "jpg", "jpeg", "webp", "bmp", "gif"],
                            ));
                            match dialog.open_file().await {
                                Ok(Some(first)) => {
                                    store::pick_cover(&first.to_string_lossy());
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
                        .rounded(move || radius_tier(RadiusTier::Md))
                        .border_1()
                        .border_color(move || border_color(BorderRole::Subtle))
                        .child(empty_state(
                            move || SharedString::from(t("NoCandidates")),
                            || SharedString::from(""),
                        ))
                },
            )
            .otherwise(|| {
                scroll()
                    .h(px(320.0))
                    .rounded(move || radius_tier(RadiusTier::Md))
                    .border_1()
                    .border_color(move || border_color(BorderRole::Subtle))
                    .bg(move || surface_color(SurfaceRole::Inset))
                    .child(view().p_3().flex_row().flex_wrap().gap_3().child(each(
                        store::cover_candidates,
                        |p| p.clone(),
                        |path_sig, idx_sig| {
                            cover_candidate_tile(
                                move || {
                                    SharedString::from(format!(
                                        "{} #{}",
                                        t("ChangeCover"),
                                        idx_sig.get() + 1
                                    ))
                                },
                                move || {
                                    let p = path_sig.get();
                                    store::request_image(&p);
                                    Some(p)
                                },
                                move || {
                                    let p = path_sig.get_untracked();
                                    store::pick_cover(&p);
                                },
                            )
                        },
                    )))
            }),
        )
}

/// Cover Picker modal overlay (bottom sheet on mobile, responsive modal on desktop).
pub fn cover_picker_dialog_overlay() -> impl IntoElement {
    if is_mobile_platform() {
        bottom_sheet(
            store::cover_picker_open,
            |open| {
                if !open {
                    store::close_cover_picker();
                }
            },
            move || SharedString::from(t("ChangeCover")),
            None,
            0.84,
            cover_picker_body,
        )
        .into_element()
    } else {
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
                    .child(cover_picker_body()),
            )
        })
        .into_element()
    }
}
