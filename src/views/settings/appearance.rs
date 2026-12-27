//! Appearance & Language settings card.

use bento::responsive::CardSize;
use bento::ui::motion_preference_picker;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::ThemeMode;
use crate::i18n::Locale;
use crate::store;
use crate::ui::{
    accent_color_picker, card, divider, icons, section_title_with_icon, segmented_text_group,
    segmented_text_item, setting_row, t, toggle_switch_reactive,
};

use super::responsive_setting_row;

pub(super) fn appearance_language_card(is_mobile: bool) -> impl IntoElement {
    let default_primary = nsh_base::tokens_of(Some(crate::MANGO_THEME_JSON))
        .ok()
        .and_then(|tok| tok.color("primary"))
        .unwrap_or_else(|| theme().primary);

    card()
        .p_4()
        .gap_3()
        .child(section_title_with_icon(icons::SUN, move || {
            SharedString::from(t("SettingsAppearance"))
        }))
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
        .child(divider())
        .child(responsive_setting_row(
            is_mobile,
            move || SharedString::from(t("SettingsCardSize")),
            move || SharedString::from(t("SettingsCardSizeDesc")),
            segmented_text_group()
                .child(segmented_text_item(
                    || store::card_size() == CardSize::Small,
                    move || SharedString::from(t("SettingsCardSizeSmall")),
                    || store::set_card_size(CardSize::Small),
                ))
                .child(segmented_text_item(
                    || store::card_size() == CardSize::Large,
                    move || SharedString::from(t("SettingsCardSizeLarge")),
                    || store::set_card_size(CardSize::Large),
                )),
        ))
        .child(divider())
        .child(setting_row(
            move || SharedString::from(t("SettingsMotionPref")),
            move || SharedString::from(t("SettingsMotionPrefDesc")),
            motion_preference_picker(store::motion_preference, store::set_motion_preference),
        ))
        .child(when(
            move || is_mobile,
            || {
                view().gap_3().child(divider()).child(setting_row(
                    move || SharedString::from(t("SettingsHaptics")),
                    move || SharedString::from(t("SettingsHapticsDesc")),
                    toggle_switch_reactive(
                        store::haptics_enabled,
                        move || SharedString::from(t("SettingsHaptics")),
                        store::set_haptics_enabled,
                    ),
                ))
            },
        ))
}
