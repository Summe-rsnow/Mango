//! Settings screen: Reading Defaults, Appearance & Language, Desktop Keymap, Library Directories, and Formats.

mod appearance;
mod keymap;
mod reader;

use std::path::Path;

use bento::shell::is_mobile_platform;
use bento::ui::page_scroll_body_adaptive_padded;
use bento::updater::about_panel_with_tagline;
use nsh_base::theme;
use nsh_core::file_dialog::FileFilter;
use nsh_core::prelude::*;

use crate::i18n;
use crate::store;
use crate::ui::{
    BorderRole, ButtonKind, IconKind, RadiusTier, SurfaceRole, TextRole, action, action_with_icon,
    border_color, card, icon_action_with_tip, icons, radius_tier, section_title_with_icon,
    setting_row, surface_color, t, text_color_role, text_field_reactive, touch_action_button,
    touch_action_with_icon,
};

use appearance::appearance_language_card;
use keymap::desktop_keymap_card;
use reader::reading_defaults_card;

pub(super) fn responsive_setting_row(
    is_mobile: bool,
    title: impl Fn() -> SharedString + Copy + 'static,
    description: impl Fn() -> SharedString + Copy + 'static,
    control: impl IntoElement,
) -> impl IntoElement {
    if is_mobile {
        view()
            .w_full()
            .py_1()
            .gap_2()
            .child(
                view()
                    .w_full()
                    .gap(px(2.0))
                    .child(
                        text(title)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(description)
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(44.0))
                    .items_start()
                    .justify_center()
                    .child(control),
            )
            .into_element()
    } else {
        setting_row(title, description, control).into_element()
    }
}

fn touch_wrap(is_mobile: bool, el: AnyElement) -> AnyElement {
    if is_mobile {
        view()
            .min_h(px(44.0))
            .justify_center()
            .child(el)
            .into_element()
    } else {
        el
    }
}

/// Settings screen using adaptive form max-width (`ISSUE-011`).
pub fn settings_screen() -> impl IntoElement {
    let is_mobile = is_mobile_platform();

    page_scroll_body_adaptive_padded(
        view()
            .gap_5()
            .child(when(
                move || !is_mobile,
                || {
                    text(move || t("SettingsTitle"))
                        .role(AccessibilityRole::Header)
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground)
                },
            ))
            .child(reading_defaults_card(is_mobile))
            .child(appearance_language_card(is_mobile))
            .child(when(move || !is_mobile, desktop_keymap_card))
            .child(library_directories_card(is_mobile))
            .child(formats_about_card()),
    )
    .on_scroll(|e: &ScrollEvent| {
        store::set_mobile_scroll_offset("settings", e.offset.y.0);
    })
}

fn library_directories_card(is_mobile: bool) -> impl IntoElement {
    let manual_dir = signal(String::new());
    let manual_open = signal(false);

    let open_import = || {
        spawn(async move {
            let dialog = file_dialog().filter(FileFilter::new(
                t("DialogBookFilter"),
                ["cbz", "zip", "epub", "txt"],
            ));
            match dialog.open_files().await {
                Ok(paths) if !paths.is_empty() => store::import_book_files(paths),
                Ok(_) => {}
                Err(err) => store::notices().notify_bad(err),
            }
        });
    };

    let open_add_dir = || {
        spawn(async move {
            match file_dialog().open_folder().await {
                Ok(Some(path)) => store::import_picked_dirs(vec![path]),
                Ok(None) => {}
                Err(err) => {
                    let msg = i18n::tf(store::locale(), "NoticeDirPickFailed", &[("err", &err)]);
                    store::notices().notify_bad(msg);
                }
            }
        });
    };

    let import_btn = if is_mobile {
        touch_action_with_icon(
            ButtonKind::Secondary,
            icons::UPLOAD,
            move || SharedString::from(t("SettingsImportFiles")),
            open_import,
        )
        .into_element()
    } else {
        action_with_icon(
            ButtonKind::Secondary,
            icons::UPLOAD,
            move || SharedString::from(t("SettingsImportFiles")),
            || false,
            open_import,
        )
        .into_element()
    };

    let add_dir_btn = if is_mobile {
        touch_action_with_icon(
            ButtonKind::Primary,
            icons::PLUS,
            move || SharedString::from(t("SettingsAddDir")),
            open_add_dir,
        )
        .into_element()
    } else {
        action_with_icon(
            ButtonKind::Primary,
            icons::PLUS,
            move || SharedString::from(t("SettingsAddDir")),
            || false,
            open_add_dir,
        )
        .into_element()
    };

    let manual_toggle_btn = if is_mobile {
        touch_action_with_icon(
            ButtonKind::Ghost,
            icons::EDIT,
            move || SharedString::from(t("SettingsManualDirToggle")),
            move || manual_open.update(|v| *v = !*v),
        )
        .into_element()
    } else {
        action_with_icon(
            ButtonKind::Ghost,
            icons::EDIT,
            move || SharedString::from(t("SettingsManualDirToggle")),
            || false,
            move || manual_open.update(|v| *v = !*v),
        )
        .into_element()
    };

    card()
        .p_4()
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(180.0))
                        .gap_0p5()
                        .child(section_title_with_icon(icons::FOLDER, move || {
                            SharedString::from(t("SettingsDirs"))
                        }))
                        .child(
                            text(move || t("SettingsDirsDesc"))
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(import_btn)
                        .child(add_dir_btn),
                ),
        )
        .child(view().flex_row().items_center().child(manual_toggle_btn))
        .child(when(
            move || manual_open.get(),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        view().flex_1().min_w(px(0.0)).child(
                            text_field_reactive(
                                move || manual_dir.get(),
                                move || t("SettingsManualDirPlaceholder").to_owned(),
                                move || SharedString::from(t("SettingsManualDirPlaceholder")),
                                move |v| manual_dir.set(v.to_owned()),
                            )
                            .auto_correct(false)
                            .test_id("settings-manual-dir-input"),
                        ),
                    )
                    .child(if is_mobile {
                        touch_action_button(
                            ButtonKind::Secondary,
                            move || SharedString::from(t("SettingsManualDirAdd")),
                            move || {
                                let raw = manual_dir.get_untracked();
                                let trimmed = raw.trim();
                                if !trimmed.is_empty() {
                                    store::add_root_dir(trimmed.to_owned());
                                    manual_dir.set(String::new());
                                    manual_open.set(false);
                                }
                            },
                        )
                        .into_element()
                    } else {
                        action(
                            ButtonKind::Secondary,
                            move || SharedString::from(t("SettingsManualDirAdd")),
                            move || {
                                let raw = manual_dir.get_untracked();
                                let trimmed = raw.trim();
                                if !trimmed.is_empty() {
                                    store::add_root_dir(trimmed.to_owned());
                                    manual_dir.set(String::new());
                                    manual_open.set(false);
                                }
                            },
                        )
                        .into_element()
                    })
            },
        ))
        .child(
            when(
                || store::settings().comic_root_dirs.is_empty(),
                || {
                    view()
                        .p_3()
                        .rounded(move || radius_tier(RadiusTier::Md))
                        .border_1()
                        .border_color(move || border_color(BorderRole::Subtle))
                        .bg(move || surface_color(SurfaceRole::Inset))
                        .child(
                            text(move || t("SettingsDirsEmpty"))
                                .text_xs()
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        )
                },
            )
            .otherwise(move || {
                view().gap_2().child(each(
                    || store::settings().comic_root_dirs,
                    |dir| dir.clone(),
                    move |dir_sig, _| {
                        view()
                            .px_3()
                            .py_2()
                            .min_h(px(if is_mobile { 44.0 } else { 36.0 }))
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded(move || radius_tier(RadiusTier::Md))
                            .border_1()
                            .border_color(move || border_color(BorderRole::Subtle))
                            .bg(move || surface_color(SurfaceRole::Base))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(icons::svg_icon(icons::FOLDER, 14.0, move || {
                                        theme().muted_foreground
                                    }))
                                    .child(
                                        text(move || dir_sig.get())
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .number_of_lines(1)
                                            .text_xs()
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .child(when(
                                        move || !is_mobile,
                                        move || {
                                            icon_action_with_tip(
                                                IconKind::Subtle,
                                                icons::FOLDER_OPEN,
                                                move || SharedString::from(t("SettingsOpenDir")),
                                                move || SharedString::from(t("SettingsOpenDir")),
                                                || false,
                                                move || {
                                                    let dir = dir_sig.get_untracked();
                                                    if let Err(err) = bento::shell::open_directory(
                                                        Path::new(&dir),
                                                    ) {
                                                        store::notices()
                                                            .notify_bad(err.to_string());
                                                    }
                                                },
                                            )
                                        },
                                    ))
                                    .child(touch_wrap(
                                        is_mobile,
                                        icon_action_with_tip(
                                            IconKind::Danger,
                                            icons::TRASH,
                                            move || SharedString::from(t("SettingsRemoveDir")),
                                            move || SharedString::from(t("SettingsRemoveDir")),
                                            || false,
                                            move || {
                                                let dir = dir_sig.get_untracked();
                                                store::request_remove_root_dir(dir);
                                            },
                                        )
                                        .into_element(),
                                    )),
                            )
                    },
                ))
            }),
        )
}

fn formats_about_card() -> impl IntoElement {
    view()
        .gap_4()
        .child(
            card()
                .p_4()
                .gap_3()
                .child(section_title_with_icon(icons::INFO, move || {
                    SharedString::from(t("SettingsFormats"))
                }))
                .child(
                    text(move || t("SettingsFormatsDesc"))
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(about_panel_with_tagline(
            crate::APP_META,
            move || SharedString::from(t("AppTagline")),
            store::update_status,
            || store::check_for_updates(crate::APP_META),
        ))
}
