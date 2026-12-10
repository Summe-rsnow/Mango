//! Mobile / Android adaptive shell:
//! - Edge-to-Edge compact top bar (`bento::shell::mobile_top_bar_with_below`) extending cleanly
//!   behind the status bar & display cutout, with collapsible search input
//! - Floating 3-tab capsule dock (`Library / Favorites / Settings`) with live counts,
//!   display R-corner / gesture-bar clearance, and scroll auto-hide

use bento::shell::{
    floating_dock, floating_dock_item, mobile_top_bar_with_below, mobile_touch_icon,
};
use bento::updater::UpdateStatus;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::store::{self, Route};
use crate::ui::{icons, search_input_reactive, status_badge, t, ValueTone};

use super::workspace;

fn mobile_header_title() -> &'static str {
    match store::route() {
        Route::Library => t("NavLibrary"),
        Route::Favorites => t("NavFavorites"),
        Route::Settings => t("SettingsTitle"),
        Route::Detail(_) | Route::Reader { .. } | Route::NovelReader { .. } => "Mango",
    }
}

/// Edge-to-Edge compact top bar with brand + title on left, quick actions on right,
/// and collapsible search input below.
pub(super) fn mobile_top_bar(search_open: Signal<bool>) -> impl IntoElement {
    let left = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(icons::brand_mark(20.0))
        .child(
            text(mobile_header_title)
                .role(AccessibilityRole::Header)
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(when(store::is_scanning, || {
            status_badge(
                move || SharedString::from(t("LibraryStatusScanning")),
                ValueTone::Info,
            )
        }));

    let has_update = move || matches!(store::update_status(), UpdateStatus::Available(_));

    let right = vec![
        mobile_touch_icon(
            icons::REFRESH,
            move || {
                Some(SharedString::from(if store::is_scanning() {
                    t("LibraryStatusScanning")
                } else {
                    t("LibraryRefresh")
                }))
            },
            store::is_scanning,
            store::scan_library,
        )
        .into_element(),
        mobile_touch_icon(
            icons::SEARCH,
            move || Some(SharedString::from(t("MobileSearchToggle"))),
            move || search_open.get(),
            move || {
                let next = !search_open.get_untracked();
                search_open.set(next);
                if next && matches!(untracked(store::route), Route::Settings) {
                    store::navigate(Route::Library);
                }
            },
        )
        .into_element(),
        mobile_touch_icon(
            icons::GLOBE,
            move || Some(SharedString::from(t("SettingsLang"))),
            || false,
            store::toggle_locale,
        )
        .into_element(),
        view()
            .relative()
            .child(mobile_touch_icon(
                icons::INFO,
                move || Some(SharedString::from(t("NavAbout"))),
                store::about_open,
                || store::set_about_open(true),
            ))
            .child(when(has_update, || {
                view()
                    .absolute()
                    .top(px(6.0))
                    .right(px(6.0))
                    .w(px(8.0))
                    .h(px(8.0))
                    .rounded_full()
                    .bg(move || theme().primary)
            }))
            .into_element(),
    ];

    let below = when(
        move || search_open.get(),
        move || {
            view().w_full().pb_1().child(search_input_reactive(
                store::search_query,
                move || t("LibrarySearch").to_owned(),
                move || SharedString::from(t("LibrarySearch")),
                |q| store::set_search_query(q),
                || store::set_search_query(""),
            ))
        },
    );

    mobile_top_bar_with_below(left, right, below)
}

fn mobile_bottom_bar() -> impl IntoElement {
    floating_dock(
        store::mobile_bottom_bar_visible,
        vec![
            floating_dock_item(
                || matches!(store::route(), Route::Library),
                icons::BOOK,
                move || SharedString::from(t("NavLibrary")),
                || {
                    let count = store::total_series_count();
                    if count > 0 { Some(count) } else { None }
                },
                || store::navigate(Route::Library),
            )
            .into_element(),
            floating_dock_item(
                || matches!(store::route(), Route::Favorites),
                icons::STAR,
                move || SharedString::from(t("NavFavorites")),
                || {
                    let count = store::favorites_count();
                    if count > 0 { Some(count) } else { None }
                },
                || store::navigate(Route::Favorites),
            )
            .into_element(),
            floating_dock_item(
                || matches!(store::route(), Route::Settings),
                icons::SETTINGS,
                move || SharedString::from(t("NavSettings")),
                || None,
                || store::navigate(Route::Settings),
            )
            .into_element(),
        ],
    )
}

pub(super) fn compact_shell(mobile_search_open: Signal<bool>) -> impl IntoElement {
    let show_top_bar = move || !matches!(store::route(), Route::Detail(_));
    let show_bottom_bar = move || !matches!(store::route(), Route::Detail(_));

    view()
        .flex_1()
        .relative()
        .child(when(show_top_bar, move || mobile_top_bar(mobile_search_open)))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .child(workspace::workspace()),
        )
        .child(when(show_bottom_bar, mobile_bottom_bar))
}
