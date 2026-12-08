//! Settings view: Reading Defaults, Appearance & Language, Library Directories, and Formats.

use std::path::Path;

use nsh_base::{button as base_button, theme};
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode, ThemeMode};
use crate::i18n::Locale;
use crate::store;
use crate::ui::{
    action_busy, action_sm, action_with_icon, card, divider, focus_ring, icon_action_with_tip,
    icons, radius, section_header, segmented_text_group, segmented_text_item, t, text_field,
    toggle_switch_reactive, ButtonKind, IconKind, MOTION_FAST_MS,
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

fn setting_row(
    title: impl IntoReactive<SharedString>,
    description: impl IntoReactive<SharedString>,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .py_1()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_0p5()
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
        .child(view().flex_shrink_0().child(control))
}

fn reading_defaults_card() -> impl IntoElement {
    card()
        .p_4()
        .gap_3()
        .child(section_header(move || SharedString::from(t("SettingsDisplay"))))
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

fn accent_chip(
    active: impl Fn() -> bool + Copy + 'static,
    dot_color: impl IntoReactive<AdaptiveColor>,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let a11y_label = label.clone().map(Some);
    let reduced = reduce_motion();
    base_button()
        .on_press(on_press)
        .selected(active)
        .accessibility_label(a11y_label)
        .h(px(30.0))
        .px_2p5()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded_full()
        .border_1()
        .border_color(move || {
            if active() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if active() {
                theme().accent
            } else {
                theme().muted
            }
        })
        .hover(move |s| {
            s.bg(move || {
                if active() {
                    theme().accent
                } else {
                    theme().secondary
                }
            })
        })
        .when(!reduced, |b| b.active(|s| s.scale(0.97)))
        .transition_transform()
        .duration(MOTION_FAST_MS)
        .focus_visible(focus_ring)
        .child(view().w(px(12.0)).h(px(12.0)).rounded_full().bg(dot_color))
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().accent_foreground
                    } else {
                        theme().foreground
                    }
                }),
        )
}

fn appearance_language_card() -> impl IntoElement {
    let initial_custom = untracked(|| {
        let cur = store::accent_color();
        if cur.starts_with('#') {
            cur
        } else {
            String::new()
        }
    });
    let custom_hex = signal(initial_custom);
    let default_primary = nsh_base::tokens_of(Some(crate::MANGO_THEME_JSON))
        .ok()
        .and_then(|tok| tok.color("primary"))
        .unwrap_or_else(|| theme().primary);

    card()
        .p_4()
        .gap_3()
        .child(section_header(move || SharedString::from(t("SettingsTheme"))))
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
                .child({
                    let mut row = view().flex_row().flex_wrap().items_center().gap_1p5();
                    row = row.child(accent_chip(
                        || {
                            let cur = store::accent_color();
                            cur.is_empty() || cur.eq_ignore_ascii_case("default")
                        },
                        default_primary,
                        move || SharedString::from(t("SettingsAccentDefault")),
                        move || {
                            custom_hex.set(String::new());
                            store::set_accent_color("default".to_owned());
                        },
                    ));
                    for preset in bento::theme_accent::ACCENT_PRESETS {
                        let pid = preset.id;
                        let dot_color = AdaptiveColor::from(
                            nsh_core::color::Hsla::parse_hex(preset.hex).unwrap_or_default(),
                        );
                        row = row.child(accent_chip(
                            move || store::accent_color().eq_ignore_ascii_case(pid),
                            dot_color,
                            move || {
                                SharedString::from(if store::locale() == Locale::ZhCn {
                                    preset.name_zh
                                } else {
                                    preset.name_en
                                })
                            },
                            move || {
                                custom_hex.set(String::new());
                                store::set_accent_color(pid.to_owned());
                            },
                        ));
                    }
                    row
                })
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(view().flex_1().min_w(px(0.0)).child(text_field(
                            move || custom_hex.get(),
                            move || t("SettingsAccentCustomHint").to_owned(),
                            move |v: &str| custom_hex.set(v.to_owned()),
                        )))
                        .child(action_sm(
                            ButtonKind::Primary,
                            move || SharedString::from(t("SettingsAccentApply")),
                            move || {
                                let raw = custom_hex.get_untracked();
                                if let Some(norm) = bento::theme_accent::normalize_hex(&raw) {
                                    custom_hex.set(norm.clone());
                                    store::set_accent_color(norm);
                                } else {
                                    store::notices().notify_bad(t("SettingsAccentInvalid"));
                                }
                            },
                        )),
                ),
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
                        .child(section_header(move || SharedString::from(t("SettingsDirs"))))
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
        .child(section_header(move || SharedString::from(t("SettingsFormats"))))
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
