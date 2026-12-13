//! Settings view: Reading Defaults, Appearance & Language, Library Directories, and Formats.

use std::path::Path;

use bento::keymap::{KeymapRebindError, KeymapScope};
use bento::shell::{bottom_scroll_clearance, is_mobile_platform, page_horizontal_padding};
use nsh_base::theme;
use nsh_core::file_dialog::{FileFilter, OpenDialog};
use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode, ThemeMode};
use crate::i18n::{self, Locale};
use crate::store;
use crate::ui::{
    accent_color_picker, action, action_busy, action_sm, action_with_icon, border_color, card,
    divider, hotkey_badge, icon_action_with_tip, icons, mono_font, radius_tier,
    section_title_with_icon, segmented_text_group, segmented_text_item, setting_row,
    surface_color, t, text_color_role, text_field_reactive, toggle_switch_reactive, BorderRole,
    ButtonKind, IconKind, RadiusTier, SurfaceRole, TextRole, ValueTone,
};

fn responsive_setting_row(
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
            .child(view().w_full().min_h(px(44.0)).justify_center().child(control))
            .into_element()
    } else {
        setting_row(title, description, control).into_element()
    }
}

/// Settings screen.
pub fn settings_screen() -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    let (pad_l, pad_r) = page_horizontal_padding();

    scroll()
        .flex_1()
        .w_full()
        .on_scroll(|e: &ScrollEvent| {
            store::set_mobile_scroll_offset("settings", e.offset.y.0);
        })
        .child(
            view()
                .w_full()
                .items_center()
                .child(
                    view()
                        .w_full()
                        .max_w(px(760.0))
                        .pt(px(if is_mobile { 12.0 } else { 24.0 }))
                        .pl(px(pad_l))
                        .pr(px(pad_r))
                        .pb(move || px(bottom_scroll_clearance()))
                        .gap_5()
                        .child(when(move || !is_mobile, || {
                            text(move || t("SettingsTitle"))
                                .role(AccessibilityRole::Header)
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme().foreground)
                        }))
                        .child(reading_defaults_card(is_mobile))
                        .child(appearance_language_card(is_mobile))
                        .child(when(move || !is_mobile, desktop_keymap_card))
                        .child(library_directories_card(is_mobile))
                        .child(formats_about_card()),
                ),
        )
}

fn reading_defaults_card(is_mobile: bool) -> impl IntoElement {
    card()
        .p_4()
        .gap_3()
        .child(section_title_with_icon(
            icons::SLIDERS,
            move || SharedString::from(t("SettingsDisplay")),
        ))
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsReadingMode")),
            move || SharedString::from(t("SettingsReadingModeDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::settings().reading_mode == ReadingMode::Scroll,
                    move || SharedString::from(t("SettingsModeScroll")),
                    || store::set_reading_mode(ReadingMode::Scroll),
                ))
                .child(segmented_text_item(
                    || store::settings().reading_mode == ReadingMode::PageFlip,
                    move || SharedString::from(t("SettingsModePageFlip")),
                    || store::set_reading_mode(ReadingMode::PageFlip),
                )),
        ))
        .child(divider())
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsLayout")),
            move || SharedString::from(t("SettingsLayoutDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::settings().layout == PageLayout::Single,
                    move || SharedString::from(t("SettingsLayoutSingle")),
                    || store::set_page_layout(PageLayout::Single),
                ))
                .child(segmented_text_item(
                    || store::settings().layout == PageLayout::Double,
                    move || SharedString::from(t("SettingsLayoutDouble")),
                    || store::set_page_layout(PageLayout::Double),
                )),
        ))
        .child(divider())
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsFitWidth")),
            move || SharedString::from(t("SettingsFitDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::settings().fit_mode == FitMode::Width,
                    move || SharedString::from(t("FitModeWidth")),
                    || store::set_fit_mode(FitMode::Width),
                ))
                .child(segmented_text_item(
                    || store::settings().fit_mode == FitMode::Height,
                    move || SharedString::from(t("FitModeHeight")),
                    || store::set_fit_mode(FitMode::Height),
                ))
                .child(segmented_text_item(
                    || store::settings().fit_mode == FitMode::Best,
                    move || SharedString::from(t("FitModeBest")),
                    || store::set_fit_mode(FitMode::Best),
                ))
                .child(segmented_text_item(
                    || store::settings().fit_mode == FitMode::Actual,
                    move || SharedString::from(t("FitModeActual")),
                    || store::set_fit_mode(FitMode::Actual),
                )),
        ))
        .child(divider())
        .child(setting_row(
            move || SharedString::from(t("SettingsRtl")),
            move || SharedString::from(t("SettingsRtlDesc")),
            toggle_switch_reactive(
                || store::settings().rtl,
                move || SharedString::from(t("SettingsRtl")),
                store::set_rtl,
            ),
        ))
        .child(divider())
        .child(setting_row(
            move || SharedString::from(t("SettingsAutoRead")),
            move || SharedString::from(t("SettingsAutoReadDesc")),
            toggle_switch_reactive(
                || store::settings().auto_read_single,
                move || SharedString::from(t("SettingsAutoRead")),
                store::set_auto_read_single,
            ),
        ))
        .child(divider())
        .child(setting_row(
            move || SharedString::from(t("ReaderStatusBarSetting")),
            move || SharedString::from(t("ReaderStatusBarSettingDesc")),
            toggle_switch_reactive(
                store::reader_show_status_bar,
                move || SharedString::from(t("ReaderStatusBarSetting")),
                store::set_reader_show_status_bar,
            ),
        ))
}

fn appearance_language_card(is_mobile: bool) -> impl IntoElement {
    let default_primary = nsh_base::tokens_of(Some(crate::MANGO_THEME_JSON))
        .ok()
        .and_then(|tok| tok.color("primary"))
        .unwrap_or_else(|| theme().primary);

    card()
        .p_4()
        .gap_3()
        .child(section_title_with_icon(
            icons::SUN,
            move || SharedString::from(t("SettingsTheme")),
        ))
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsLang")),
            move || SharedString::from(t("SettingsLangDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::locale() == Locale::ZhCn,
                    "简体中文",
                    || store::set_locale(Locale::ZhCn),
                ))
                .child(segmented_text_item(
                    || store::locale() == Locale::EnUs,
                    "English",
                    || store::set_locale(Locale::EnUs),
                )),
        ))
        .child(divider())
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsTheme")),
            move || SharedString::from(t("SettingsThemeDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::theme_mode() == ThemeMode::System,
                    move || SharedString::from(t("SettingsThemeSystem")),
                    || store::set_theme_mode(ThemeMode::System),
                ))
                .child(segmented_text_item(
                    || store::theme_mode() == ThemeMode::Light,
                    move || SharedString::from(t("SettingsThemeLight")),
                    || store::set_theme_mode(ThemeMode::Light),
                ))
                .child(segmented_text_item(
                    || store::theme_mode() == ThemeMode::Dark,
                    move || SharedString::from(t("SettingsThemeDark")),
                    || store::set_theme_mode(ThemeMode::Dark),
                )),
        ))
        .child(divider())
        .child(
            view()
                .py_1()
                .gap_2p5()
                .child(
                    view()
                        .gap_0p5()
                        .child(
                            text(move || t("SettingsAccentColor"))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(move || t("SettingsAccentColorDesc"))
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(accent_color_picker(
                    store::accent_color,
                    Some(default_primary),
                    store::set_accent_color,
                )),
        )
}

fn touch_wrap(is_mobile: bool, el: AnyElement) -> AnyElement {
    if is_mobile {
        view().min_h(px(44.0)).justify_center().child(el).into_element()
    } else {
        el
    }
}

fn library_directories_card(is_mobile: bool) -> impl IntoElement {
    let manual_dir = signal(String::new());

    let import_btn = action_with_icon(
        ButtonKind::Secondary,
        icons::UPLOAD,
        move || SharedString::from(t("SettingsImportFiles")),
        || false,
        || {
            spawn(async move {
                let dialog = OpenDialog::files().filter(FileFilter::new(
                    t("DialogBookFilter"),
                    ["cbz", "zip", "epub", "txt"],
                ));
                match pick_paths(dialog).await {
                    Ok(Some(paths)) => store::import_book_files(paths),
                    Ok(None) => {}
                    Err(err) => store::notices().notify_bad(err),
                }
            });
        },
    );

    let add_dir_btn = action_with_icon(
        ButtonKind::Secondary,
        icons::PLUS,
        move || SharedString::from(t("SettingsAddDir")),
        || false,
        || {
            spawn(async move {
                match pick_paths(OpenDialog::folders()).await {
                    Ok(Some(paths)) => {
                        for p in paths {
                            store::add_root_dir(p.to_string_lossy().into_owned());
                        }
                    }
                    Ok(None) => {}
                    Err(err) => store::notices().notify_bad(err),
                }
            });
        },
    );

    let scan_btn = action_busy(
        ButtonKind::Primary,
        move || {
            SharedString::from(if store::is_scanning() {
                t("LibraryStatusScanning")
            } else {
                t("LibraryRefresh")
            })
        },
        store::is_scanning,
        store::scan_library,
    );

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
                        .child(section_title_with_icon(
                            icons::FOLDER,
                            move || SharedString::from(t("SettingsDirs")),
                        ))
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
                        .child(touch_wrap(is_mobile, import_btn.into_element()))
                        .child(touch_wrap(is_mobile, add_dir_btn.into_element()))
                        .child(touch_wrap(is_mobile, scan_btn.into_element())),
                ),
        )
        .child(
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
                        .test_id("settings-manual-dir-input"),
                    ),
                )
                .child(touch_wrap(
                    is_mobile,
                    action(
                        ButtonKind::Secondary,
                        move || SharedString::from(t("SettingsManualDirAdd")),
                        move || {
                            let raw = manual_dir.get_untracked();
                            let trimmed = raw.trim();
                            if !trimmed.is_empty() {
                                store::add_root_dir(trimmed.to_owned());
                                manual_dir.set(String::new());
                            }
                        },
                    )
                    .into_element(),
                )),
        )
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
                                    .child(when(move || !is_mobile, move || {
                                        icon_action_with_tip(
                                            IconKind::Subtle,
                                            icons::FOLDER_OPEN,
                                            move || SharedString::from(t("SettingsOpenDir")),
                                            move || SharedString::from(t("SettingsOpenDir")),
                                            || false,
                                            move || {
                                                let dir = dir_sig.get_untracked();
                                                if let Err(err) =
                                                    bento::shell::open_directory(Path::new(&dir))
                                                {
                                                    store::notices().notify_bad(err.to_string());
                                                }
                                            },
                                        )
                                    }))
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
                                                store::remove_root_dir(&dir);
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

#[derive(Clone, PartialEq, Eq)]
enum KeymapErrorState {
    Conflict {
        shortcut: String,
        existing_zh: String,
        existing_en: String,
    },
    Invalid(String),
}

fn desktop_keymap_card() -> impl IntoElement {
    cleanup(|| store::set_keymap_recording(false));

    let editing_action: Signal<Option<String>> = signal(None);
    let draft: Signal<String> = signal(String::new());
    let error_state: Signal<Option<KeymapErrorState>> = signal(None);
    let conflict_shortcut: Signal<Option<String>> = signal(None);
    let rebind_input_ref = element_ref();

    effect(move || {
        if !store::is_keymap_recording() && editing_action.get_untracked().is_some() {
            editing_action.set(None);
            error_state.set(None);
            conflict_shortcut.set(None);
        }
    });

    let actions_meta: Vec<(String, String, String, &'static str)> = store::desktop_keymap().read(|reg| {
        reg.actions()
            .iter()
            .map(|a| {
                let scope_key = match &a.scope {
                    KeymapScope::Global => "KeymapScopeGlobal",
                    KeymapScope::Page(p) if p == "reader" => "KeymapScopeReader",
                    KeymapScope::Page(_) | KeymapScope::Modal => "KeymapScopeLibrary",
                };
                (
                    a.id.clone(),
                    a.title_zh.clone(),
                    a.title_en.clone(),
                    scope_key,
                )
            })
            .collect()
    });

    let apply_rebind = move || {
        let Some(action_id) = editing_action.get_untracked() else {
            return;
        };
        let raw = draft.get_untracked();
        match store::rebind_desktop_shortcut(&action_id, &raw) {
            Ok(()) => {
                editing_action.set(None);
                error_state.set(None);
                conflict_shortcut.set(None);
                store::set_keymap_recording(false);
            }
            Err(KeymapRebindError::Conflict {
                existing_title_zh,
                existing_title_en,
                normalized_shortcut,
                ..
            }) => {
                conflict_shortcut.set(Some(normalized_shortcut.clone()));
                error_state.set(Some(KeymapErrorState::Conflict {
                    shortcut: normalized_shortcut,
                    existing_zh: existing_title_zh,
                    existing_en: existing_title_en,
                }));
            }
            Err(KeymapRebindError::Validation(err)) => {
                conflict_shortcut.set(None);
                error_state.set(Some(KeymapErrorState::Invalid(err.to_string())));
            }
            Err(err) => {
                conflict_shortcut.set(None);
                error_state.set(Some(KeymapErrorState::Invalid(err.to_string())));
            }
        }
    };

    let replace_conflict = move || {
        let Some(action_id) = editing_action.get_untracked() else {
            return;
        };
        let Some(norm) = conflict_shortcut.get_untracked() else {
            return;
        };
        if store::replace_desktop_shortcut_conflicts(&action_id, &norm).is_ok() {
            editing_action.set(None);
            error_state.set(None);
            conflict_shortcut.set(None);
            store::set_keymap_recording(false);
            store::notices().notify_info(t("NoticeKeymapConflictReplaced"));
        }
    };

    let cancel_edit = move || {
        editing_action.set(None);
        error_state.set(None);
        conflict_shortcut.set(None);
        store::set_keymap_recording(false);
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
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(180.0))
                        .gap_0p5()
                        .child(section_title_with_icon(icons::KEYBOARD, move || {
                            SharedString::from(t("SettingsKeymap"))
                        }))
                        .child(
                            text(move || t("SettingsKeymapDesc"))
                                .text_xs()
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        ),
                )
                .child(action_sm(
                    ButtonKind::Ghost,
                    move || SharedString::from(t("KeymapResetAll")),
                    move || {
                        cancel_edit();
                        store::reset_all_desktop_shortcuts();
                    },
                )),
        )
        .child(
            view()
                .gap_1p5()
                .children(actions_meta.into_iter().map(
                    move |(action_id, title_zh, title_en, scope_key)| {
                        let id_badge = action_id.clone();
                        let id_start = action_id.clone();
                        let id_reset = action_id.clone();
                        let id_is_editing = action_id.clone();
                        let id_is_editing_err = action_id.clone();
                        let title_zh_row = title_zh.clone();
                        let title_en_row = title_en.clone();
                        let title_zh_a11y = title_zh;
                        let title_en_a11y = title_en;
                        let input_ref_focus = rebind_input_ref;

                        view()
                            .test_id(&format!("keymap-row-{action_id}"))
                            .px_3()
                            .py_2()
                            .gap_2()
                            .rounded(move || radius_tier(RadiusTier::Md))
                            .border_1()
                            .border_color(move || border_color(BorderRole::Subtle))
                            .bg(move || surface_color(SurfaceRole::Base))
                            .child(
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
                                            .child(
                                                text(move || {
                                                    if store::locale() == Locale::ZhCn {
                                                        title_zh_row.clone()
                                                    } else {
                                                        title_en_row.clone()
                                                    }
                                                })
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || text_color_role(TextRole::Primary)),
                                            )
                                            .child(
                                                text(move || t(scope_key))
                                                    .text_xs()
                                                    .text_color(move || {
                                                        text_color_role(TextRole::Secondary)
                                                    }),
                                            ),
                                    )
                                    .child(
                                        view()
                                            .flex_shrink_0()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(hotkey_badge(move || {
                                                store::desktop_keymap_label(&id_badge)
                                                    .unwrap_or_else(|| t("KeymapUnbound").to_owned())
                                            }))
                                            .child(action_sm(
                                                ButtonKind::Secondary,
                                                move || SharedString::from(t("KeymapRebind")),
                                                move || {
                                                    let current_raw =
                                                        store::desktop_keymap().read(|reg| {
                                                            reg.effective_shortcut(&id_start)
                                                                .unwrap_or_default()
                                                                .to_owned()
                                                        });
                                                    editing_action.set(Some(id_start.clone()));
                                                    draft.set(current_raw);
                                                    error_state.set(None);
                                                    conflict_shortcut.set(None);
                                                    store::set_keymap_recording(true);
                                                    input_ref_focus.focus();
                                                },
                                            ))
                                            .child(action_sm(
                                                ButtonKind::Ghost,
                                                move || SharedString::from(t("KeymapReset")),
                                                move || {
                                                    if editing_action
                                                        .get_untracked()
                                                        .as_deref()
                                                        == Some(id_reset.as_str())
                                                    {
                                                        cancel_edit();
                                                    }
                                                    let _ = store::reset_desktop_shortcut(&id_reset);
                                                },
                                            )),
                                    ),
                            )
                            .child(when(
                                move || {
                                    editing_action.get().as_deref()
                                        == Some(id_is_editing.as_str())
                                },
                                move || {
                                    let tz = title_zh_a11y.clone();
                                    let te = title_en_a11y.clone();
                                    let apply_submit = apply_rebind;
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            text_field_reactive(
                                                move || draft.get(),
                                                move || t("KeymapPlaceholder").to_owned(),
                                                move || {
                                                    let label = if store::locale() == Locale::ZhCn {
                                                        &tz
                                                    } else {
                                                        &te
                                                    };
                                                    SharedString::from(format!(
                                                        "{} {label}",
                                                        t("KeymapRebind")
                                                    ))
                                                },
                                                move |val| {
                                                    draft.set(val.to_owned());
                                                    error_state.set(None);
                                                    conflict_shortcut.set(None);
                                                },
                                            )
                                            .element_ref(&rebind_input_ref)
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .font_family(mono_font)
                                            .on_key_down(move |ev: &KeyEvent| {
                                                if ev.key == "Escape" {
                                                    cancel_edit();
                                                }
                                            })
                                            .on_submit(move |_: &str| apply_submit()),
                                        )
                                        .child(action_sm(
                                            ButtonKind::Primary,
                                            move || SharedString::from(t("KeymapApply")),
                                            apply_rebind,
                                        ))
                                        .child(action_sm(
                                            ButtonKind::Ghost,
                                            move || SharedString::from(t("KeymapCancel")),
                                            cancel_edit,
                                        ))
                                },
                            ))
                            .child(when(
                                move || {
                                    editing_action.get().as_deref()
                                        == Some(id_is_editing_err.as_str())
                                        && error_state.get().is_some()
                                },
                                move || {
                                    view()
                                        .px_2p5()
                                        .py_1p5()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .rounded(move || radius_tier(RadiusTier::Sm))
                                        .border_1()
                                        .border_color(move || ValueTone::Warn.color().opacity(0.45))
                                        .bg(move || ValueTone::Warn.surface_color())
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex_row()
                                                .items_center()
                                                .gap_1p5()
                                                .child(icons::svg_icon(
                                                    icons::ALERT_TRIANGLE,
                                                    13.0,
                                                    move || ValueTone::Warn.foreground_color(),
                                                ))
                                                .child(
                                                    text(move || {
                                                        let loc = store::locale();
                                                        match error_state.get() {
                                                            Some(KeymapErrorState::Conflict {
                                                                shortcut,
                                                                existing_zh,
                                                                existing_en,
                                                            }) => {
                                                                let existing = if loc == Locale::ZhCn
                                                                {
                                                                    existing_zh
                                                                } else {
                                                                    existing_en
                                                                };
                                                                i18n::tf(
                                                                    loc,
                                                                    "KeymapConflictMsg",
                                                                    &[
                                                                        ("shortcut", &shortcut),
                                                                        ("existing", &existing),
                                                                    ],
                                                                )
                                                            }
                                                            Some(KeymapErrorState::Invalid(
                                                                err,
                                                            )) => i18n::tf(
                                                                loc,
                                                                "KeymapInvalidMsg",
                                                                &[("err", &err)],
                                                            ),
                                                            None => String::new(),
                                                        }
                                                    })
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .text_xs()
                                                    .text_color(move || {
                                                        ValueTone::Warn.foreground_color()
                                                    }),
                                                ),
                                        )
                                        .child(when(
                                            move || conflict_shortcut.get().is_some(),
                                            move || {
                                                action_sm(
                                                    ButtonKind::Secondary,
                                                    move || {
                                                        SharedString::from(t(
                                                            "KeymapReplaceConflict",
                                                        ))
                                                    },
                                                    replace_conflict,
                                                )
                                            },
                                        ))
                                },
                            ))
                    },
                )),
        )
}

fn formats_about_card() -> impl IntoElement {
    card()
        .p_4()
        .gap_3()
        .child(section_title_with_icon(
            icons::INFO,
            move || SharedString::from(t("SettingsFormats")),
        ))
        .child(
            text(move || t("SettingsFormatsDesc"))
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
        .child(divider())
        .child(setting_row(
            move || SharedString::from(t("SettingsAbout")),
            move || SharedString::from(t("SettingsAboutDesc")),
            action_with_icon(
                ButtonKind::Secondary,
                icons::INFO,
                move || SharedString::from(t("NavAbout")),
                || false,
                || store::set_about_open(true),
            ),
        ))
}
