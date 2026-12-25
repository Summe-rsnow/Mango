//! Reading Defaults settings card.

use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode};
use crate::store;
use crate::ui::{
    card, divider, icons, section_title_with_icon, segmented_text_group, segmented_text_item,
    setting_row, t, toggle_switch_reactive,
};

use super::responsive_setting_row;

pub(super) fn reading_defaults_card(is_mobile: bool) -> impl IntoElement {
    card()
        .test_id("settings-reading-card")
        .p_4()
        .gap_3()
        .child(section_title_with_icon(icons::SLIDERS, move || {
            SharedString::from(t("SettingsDisplay"))
        }))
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
