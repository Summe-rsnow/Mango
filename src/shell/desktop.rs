//! Desktop shell: 48px hidden title bar, 200px sidebar, system tray,
//! window placement persistence, desktop shortcuts, and frameless reader chrome.

use bento::hotkey::toggle_window_visibility;
use bento::keymap::{actions as keymap_actions, bind_desktop_keymap};
use bento::shell::{
    about_icon_button, autostart_tray_item, bind_close_handler, close_behavior_submenu,
    effective_safe_insets, remember_window_placement, restore_and_focus_window,
    title_bar_brand_clickable, title_bar_right_with_theme, title_bar_shell,
    toggle_window_fullscreen,
};
use bento::updater::UpdateStatus;
use nsh_base::theme;
use nsh_core::element::desktop::{MenuItem, Tray, WindowRef, quit, set_tray, tray};
use nsh_core::prelude::*;

use crate::i18n;
use crate::store::{self, Route};
use crate::ui::{
    IconKind, ValueTone, color, icon_action_spinning_with_tip, icons, locale_pill_button,
    sidebar_nav_item_reactive, status_badge, t,
};

use super::{mobile, workspace};

pub(super) fn install_desktop_hooks(
    win: WindowRef,
    close_confirm_open: Signal<bool>,
    any_modal_open: impl Fn() -> bool + Copy + 'static,
) {
    remember_window_placement(win.clone(), 900.0, 600.0);

    // Window close-button interception honoring persisted CloseBehavior.
    bind_close_handler(win.clone(), store::close_behavior_untracked, move || {
        close_confirm_open.set(true);
    });

    // System tray: rebuild menu dynamically on `on_menu_open`; only react to locale
    // changes for live tooltip text so `CloseBehavior` updates never interrupt open menus.
    let win_tray = win.clone();
    effect(move || {
        let _ = store::locale();
        set_tray(build_mango_tray(win_tray.clone()));
    });
    cleanup(|| set_tray(None));

    // Switch to frameless window chrome while in Reader so OS caption buttons
    // do not remain visible over the comic page when the reader HUD is hidden.
    mochi::hud::bind_frameless_reader_chrome(win.clone(), || store::route().is_reader());

    // Scoped Desktop Keymap (`mango.keymap.v1`, `When::Auto` IME safety, NO `F11`).
    let win_keymap = win;
    bind_desktop_keymap(
        store::desktop_keymap(),
        || {
            if store::route().is_reader() {
                vec!["reader".to_owned()]
            } else {
                vec!["main".to_owned()]
            }
        },
        any_modal_open,
        move |action_id| match action_id {
            keymap_actions::APP_SETTINGS => {
                if !store::route().is_reader() {
                    let _ = store::dismiss_top_overlay();
                    store::navigate(Route::Settings);
                }
            }
            keymap_actions::SEARCH_FOCUS => {
                if !store::route().is_reader() {
                    store::request_search_focus();
                }
            }
            keymap_actions::APP_REFRESH => {
                if !store::route().is_reader() {
                    store::scan_library();
                }
            }
            keymap_actions::NAVIGATION_BACK => match store::route() {
                Route::Reader { .. } | Route::NovelReader { .. } => store::go_back_from_reader(),
                Route::Detail(_) => store::go_back_from_detail(),
                Route::Favorites | Route::Settings => store::navigate(Route::Library),
                Route::Library => {}
            },
            keymap_actions::WINDOW_FULLSCREEN => {
                toggle_window_fullscreen(&win_keymap);
            }
            keymap_actions::READER_NEXT_PAGE => {
                // Note: mochi v2.2.4 NovelReaderHost does not yet expose a page-turn callback.
                if matches!(store::route(), Route::Reader { .. }) {
                    store::reader_next_page();
                }
            }
            keymap_actions::READER_PREVIOUS_PAGE => {
                // Note: mochi v2.2.4 NovelReaderHost does not yet expose a page-turn callback.
                if matches!(store::route(), Route::Reader { .. }) {
                    store::reader_prev_page();
                }
            }
            keymap_actions::READER_TOGGLE_HUD if store::route().is_reader() => {
                store::toggle_reader_hud();
            }
            _ => {}
        },
    );
}

fn build_mango_tray(win_tray: WindowRef) -> Tray {
    let behavior = untracked(store::close_behavior);
    let loc = untracked(store::locale);

    let win_click = win_tray.clone();
    let win_toggle = win_tray.clone();
    let win_lib = win_tray.clone();
    let win_fav = win_tray.clone();
    let win_about = win_tray.clone();
    let win_open = win_tray;

    let tooltip = i18n::tf(loc, "TrayTooltip", &[("version", crate::APP_VERSION)]);

    tray()
        .icon(icons::tray_icon_src())
        .tooltip(tooltip)
        .on_click(move |_| toggle_window_visibility(&win_click))
        .on_menu_open(move || {
            set_tray(build_mango_tray(win_open.clone()));
        })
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
        ])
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
            move || match store::desktop_keymap_label(keymap_actions::APP_REFRESH) {
                Some(sc) => SharedString::from(format!("{} ({sc})", t("LibraryRefresh"))),
                None => SharedString::from(t("LibraryRefresh")),
            },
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

fn sidebar(is_mobile: bool) -> impl IntoElement {
    let is_detail = move || matches!(store::route(), Route::Detail(_));
    view()
        .w(px(200.0))
        .flex_shrink_0()
        .h_full()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || color("sidebar-border"))
        // On mobile/tablet expanded layouts, `mobile_top_bar` hides on Detail; pad the sidebar
        // below the status bar / cutout (and keep bottom & left safe-area clearance).
        .pt(move || {
            if is_mobile && is_detail() {
                px(effective_safe_insets().top + 12.0)
            } else {
                px(12.0)
            }
        })
        .pr_3()
        .pb(move || {
            if is_mobile {
                px(effective_safe_insets().bottom.max(12.0))
            } else {
                px(12.0)
            }
        })
        .pl(move || {
            if is_mobile {
                px(effective_safe_insets().horizontal_safe_margin(12.0).0)
            } else {
                px(12.0)
            }
        })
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
        .child(locale_pill_button(
            move || SharedString::from(t("SettingsLang")),
            move || SharedString::from(i18n::locale_label(store::locale())),
            store::toggle_locale,
        ))
}

pub(super) fn expanded_shell(
    is_mobile: bool,
    mobile_search_open: Signal<bool>,
) -> impl IntoElement {
    let is_detail = move || matches!(store::route(), Route::Detail(_));
    view()
        .flex_1()
        .child(when(move || !is_mobile, title_bar))
        .child(when(
            move || is_mobile && !is_detail(),
            move || mobile::mobile_top_bar(mobile_search_open),
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_row()
                .child(sidebar(is_mobile))
                .child(workspace::workspace()),
        )
}
