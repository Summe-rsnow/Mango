//! Settings view: Reading Defaults, Appearance & Language, Library Directories, and Formats.

use std::path::Path;

use nsh_base::theme;
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode, ThemeMode};
use crate::i18n::Locale;
use crate::store;
use crate::ui::{
    accent_color_picker, action_busy, action_with_icon, card, divider, icon_action_with_tip,
    icons, radius, section_title_with_icon, segmented_text_group, segmented_text_item, setting_row,
    t, toggle_switch_reactive, ButtonKind, IconKind,
};

/// Settings screen.
pub fn settings_screen() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .w_full()
            .items_center()
            .child(
                view()
                    .w_full()
                    .max_w(px(760.0))
                    .p_6()
                    .gap_5()
                    .child(
                        text(move || t("SettingsTitle"))
                            .role(AccessibilityRole::Header)
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme().foreground),
                    )
                    .child(reading_defaults_card())
                    .child(appearance_language_card())
                    .child(library_directories_card())
                    .child(formats_about_card()),
            ),
    )
}

fn reading_defaults_card() -> impl IntoElement {
    card()
        .p_4()
        .gap_3()
        .child(section_title_with_icon(
            icons::SLIDERS,
            move || SharedString::from(t("SettingsDisplay")),
        ))
        .child(setting_row(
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
        .child(setting_row(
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
        .child(setting_row(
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

fn appearance_language_card() -> impl IntoElement {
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
        .child(setting_row(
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
        .child(setting_row(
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

fn library_directories_card() -> impl IntoElement {
    card()
        .p_4()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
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
                        .items_center()
                        .gap_2()
                        .child(action_with_icon(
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
                        ))
                        .child(action_busy(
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
                        )),
                ),
        )
        .child(
            when(
                || store::settings().comic_root_dirs.is_empty(),
                || {
                    view()
                        .p_3()
                        .rounded(radius)
                        .border_1()
                        .border_color(move || theme().border)
                        .bg(move || theme().muted)
                        .child(
                            text(move || t("SettingsDirsEmpty"))
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                },
            )
            .otherwise(|| {
                view().gap_2().child(each(
                    || store::settings().comic_root_dirs,
                    |dir| dir.clone(),
                    |dir_sig, _| {
                        view()
                            .px_3()
                            .py_2()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded(radius)
                            .border_1()
                            .border_color(move || theme().border)
                            .bg(move || theme().background)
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
                                    .child(icon_action_with_tip(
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
                                    ))
                                    .child(icon_action_with_tip(
                                        IconKind::Danger,
                                        icons::TRASH,
                                        move || SharedString::from(t("SettingsRemoveDir")),
                                        move || SharedString::from(t("SettingsRemoveDir")),
                                        || false,
                                        move || {
                                            let dir = dir_sig.get_untracked();
                                            store::remove_root_dir(&dir);
                                        },
                                    )),
                            )
                    },
                ))
            }),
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
