//! Desktop shell: 48px hidden title bar, 200px sidebar, system tray,
//! window placement persistence, desktop shortcuts, and frameless reader chrome.

use bento::hotkey::toggle_window_visibility;
use bento::shell::{
    about_icon_button, autostart_tray_item, bind_close_handler, close_behavior_submenu,
    remember_window_placement, restore_and_focus_window, title_bar_brand_clickable,
    title_bar_right_with_theme, title_bar_shell,
};
use bento::updater::UpdateStatus;
use nsh_base::{button as base_button, theme};
use nsh_core::element::desktop::{quit, set_tray, tray, MenuItem, WindowRef};
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::i18n;
use crate::store::{self, Route};
use crate::ui::{
    color, focus_ring, icon_action_spinning_with_tip, icons, radius, sidebar_nav_item_reactive,
    status_badge, t, IconKind, ValueTone, MOTION_FAST_MS,
};

use super::{mobile, workspace};

pub(super) fn install_desktop_hooks(win: WindowRef, close_confirm_open: Signal<bool>) {
    remember_window_placement(win.clone(), 900.0, 600.0);

    // Window close-button interception honoring persisted CloseBehavior.
    bind_close_handler(win.clone(), store::close_behavior_untracked, move || {
        close_confirm_open.set(true);
    });

    // System tray with show/hide toggle, quick navigation, autostart, and close behavior.
    let win_tray = win.clone();
    effect(move || {
        let behavior = store::close_behavior();
        let loc = store::locale();

        let win_click = win_tray.clone();
        let win_toggle = win_tray.clone();
        let win_lib = win_tray.clone();
        let win_fav = win_tray.clone();
        let win_about = win_tray.clone();

        let tooltip = i18n::tf(loc, "TrayTooltip", &[("version", crate::APP_VERSION)]);

        set_tray(
            tray()
                .icon(icons::tray_icon_src())
                .tooltip(tooltip)
                .on_click(move |_| toggle_window_visibility(&win_click))
                .menu([
                    MenuItem::new(i18n::t(loc, "TrayShowHide"))
                        .on_select(move || toggle_window_visibility(&win_toggle)),
                    MenuItem::new(i18n::t(loc, "TrayLibrary")).on_select(move || {
                        restore_and_focus_window(&win_lib);
                        store::navigate(Route::Library);
                    }),
                    MenuItem::new(i18n::t(loc, "TrayFavorites")).on_select(move || {
                        restore_and_focus_window(&win_fav);
                        store::navigate(Route::Favorites);
                    }),
                    MenuItem::new(i18n::t(loc, "TrayRescan")).on_select(store::scan_library),
                    MenuItem::separator(),
                    autostart_tray_item(),
                    close_behavior_submenu(behavior, store::set_close_behavior),
                    MenuItem::separator(),
                    MenuItem::new(i18n::t(loc, "TrayAbout")).on_select(move || {
                        restore_and_focus_window(&win_about);
                        store::set_about_open(true);
                    }),
                    MenuItem::new(i18n::t(loc, "TrayQuit")).on_select(quit),
                ]),
        );
    });
    cleanup(|| set_tray(None));

    // Switch to frameless window chrome while in Reader so OS caption buttons
    // do not remain visible over the comic page when the reader HUD is hidden.
    mochi::hud::bind_frameless_reader_chrome(win, || store::route().is_reader());

    // Desktop-only non-reader global shortcuts (auto-cleaned when entering Reader).
    effect(move || {
        if store::route().is_reader() {
            return;
        }
        on_key_with(
            "mod+,",
            KeyOptions {
                when: When::Always,
                ..Default::default()
            },
            |_| {
                let _ = store::dismiss_top_overlay();
                store::navigate(Route::Settings);
            },
        );
        on_key_with(
            "mod+r",
            KeyOptions {
                when: When::NotEditing,
                ..Default::default()
            },
            |_| {
                store::scan_library();
            },
        );
    });
}

fn title_bar() -> impl IntoElement {
    let left = title_bar_brand_clickable(crate::APP_META, || store::set_about_open(true));

    let center = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            text(move || match store::route() {
                Route::Library => t("LibrarySeriesHeader").to_owned(),
                Route::Favorites => t("NavFavorites").to_owned(),
                Route::Detail(_) => store::detail()
                    .map(|d| d.name)
                    .unwrap_or_else(|| t("LibrarySeriesHeader").to_owned()),
                Route::Settings => t("SettingsTitle").to_owned(),
                Route::Reader { .. } | Route::NovelReader { .. } => String::new(),
            })
            .number_of_lines(1)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().muted_foreground),
        )
        .child(when(store::is_scanning, || {
            status_badge(
                move || SharedString::from(t("LibraryStatusScanning")),
                ValueTone::Info,
            )
        }));

    let right_actions = view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(icon_action_spinning_with_tip(
            IconKind::Secondary,
            icons::REFRESH,
            move || SharedString::from(t("LibraryRefresh")),
            move || SharedString::from(format!("{} (Ctrl+R)", t("LibraryRefresh"))),
            store::is_scanning,
            store::is_scanning,
            store::scan_library,
        ))
        .child(about_icon_button(
            crate::APP_META,
            || match store::update_status() {
                UpdateStatus::Available(info) => Some(info.version),
                _ => None,
            },
            || store::set_about_open(true),
        ));

    let right = title_bar_right_with_theme(right_actions, store::theme_mode, store::set_theme_mode);

    title_bar_shell(48.0, left, center, right).bg(move || theme().sidebar)
}

fn sidebar() -> impl IntoElement {
    let reduced = reduce_motion();
    view()
        .w(px(200.0))
        .flex_shrink_0()
        .h_full()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || color("sidebar-border"))
        .p_3()
        .gap_2()
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(sidebar_nav_item_reactive(
                    || matches!(store::route(), Route::Library),
                    icons::BOOK,
                    move || SharedString::from(t("NavLibrary")),
                    || Some(store::total_series_count()),
                    || store::navigate(Route::Library),
                ))
                .child(sidebar_nav_item_reactive(
                    || matches!(store::route(), Route::Favorites),
                    icons::STAR,
                    move || SharedString::from(t("NavFavorites")),
                    || Some(store::favorites_count()),
                    || store::navigate(Route::Favorites),
                ))
                .child(sidebar_nav_item_reactive(
                    || matches!(store::route(), Route::Settings),
                    icons::SETTINGS,
                    move || SharedString::from(t("NavSettings")),
                    || None,
                    || store::navigate(Route::Settings),
                )),
        )
        .child(
            base_button()
                .on_press(store::toggle_locale)
                .accessibility_label(move || SharedString::from(t("SettingsLang")))
                .w_full()
                .h(px(34.0))
                .px(px(10.0))
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded(radius)
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .hover(|s| s.bg(move || theme().accent))
                .when(!reduced, |b| b.active(|s| s.scale(0.98)))
                .transition_transform()
                .duration(MOTION_FAST_MS)
                .focus_visible(focus_ring)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icons::svg_icon(icons::GLOBE, 14.0, move || {
                            theme().muted_foreground
                        }))
                        .child(
                            text(move || t("SettingsLang"))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        ),
                )
                .child(
                    text(move || i18n::locale_label(store::locale()))
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

pub(super) fn expanded_shell(is_mobile: bool, mobile_search_open: Signal<bool>) -> impl IntoElement {
    view()
        .flex_1()
        .child(when(move || !is_mobile, title_bar))
        .child(when(
            move || is_mobile && !matches!(store::route(), Route::Detail(_)),
            move || mobile::mobile_top_bar(mobile_search_open),
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(sidebar())
                .child(workspace::workspace()),
        )
}
