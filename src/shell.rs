//! Main desktop window shell for Mango:
//! - Full-bleed immersive reader mode when `Route::Reader` is active
//! - 48px hidden title bar (`title_bar_shell`) + 200px sidebar + workspace otherwise
//! - Direct-exit close handler (`CloseBehavior::Exit`), window placement persistence,
//!   global non-reader shortcuts, floating notices, and modal overlays

use bento::hotkey::toggle_window_visibility;
use bento::shell::{
    about_icon_button, autostart_tray_item, bind_close_handler, close_behavior_submenu,
    confirm_close_dialog, remember_window_placement, restore_and_focus_window,
    title_bar_brand_clickable, title_bar_right_with_theme, title_bar_shell,
};
use bento::updater::UpdateStatus;
use nsh_base::{button as base_button, theme};
use nsh_core::element::desktop::{quit, set_tray, tray, MenuItem};
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::dialogs;
use crate::i18n;
use crate::store::{self, Route};
use crate::ui::{
    color, focus_ring, icon_action_spinning_with_tip, icons, radius, sidebar_nav_item_reactive,
    status_badge, t, IconKind, ValueTone, MOTION_FAST_MS,
};
use crate::views;

/// Root desktop screen of Mango.
pub fn screen() -> impl IntoElement {
    let win = nsh_core::element::desktop::current_window();
    remember_window_placement(win.clone(), 900.0, 600.0);
    store::notices().install_auto_dismiss();
    let close_confirm_open = signal(false);

    // Window close-button interception honoring persisted CloseBehavior.
    bind_close_handler(win.clone(), store::close_behavior_untracked, move || {
        close_confirm_open.set(true);
    });

    // System tray with show/hide toggle, quick navigation, autostart, and close behavior.
    {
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
    }

    // Switch to frameless window chrome while in Reader so OS caption buttons
    // do not remain visible over the comic page when the reader HUD is hidden.
    mochi::hud::bind_frameless_reader_chrome(win.clone(), || {
        matches!(
            store::route(),
            Route::Reader { .. } | Route::NovelReader { .. }
        )
    });

    // Non-reader global shortcuts (auto-cleaned when entering Reader).
    effect(move || {
        if matches!(
            store::route(),
            Route::Reader { .. } | Route::NovelReader { .. }
        ) {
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
        on_key_with(
            "escape",
            KeyOptions {
                when: When::Always,
                ..Default::default()
            },
            move |_| {
                if close_confirm_open.get_untracked() {
                    close_confirm_open.set(false);
                    return;
                }
                if !store::dismiss_top_overlay() {
                    if matches!(store::route(), Route::Detail(_)) {
                        store::go_back_from_detail();
                    } else if store::select_mode() {
                        store::exit_select_mode();
                    }
                }
            },
        );
    });

    let any_modal_open = move || {
        close_confirm_open.get()
            || store::about_open()
            || store::quick_edit_open()
            || store::cover_picker_open()
    };
    let is_reader = move || {
        matches!(
            store::route(),
            Route::Reader { .. } | Route::NovelReader { .. }
        )
    };
    let is_novel_reader = move || matches!(store::route(), Route::NovelReader { .. });
    let win_reader = win.clone();
    let win_close_dlg = win;

    view()
        .flex_1()
        .relative()
        .bg(move || {
            if is_novel_reader() {
                color(store::settings().novel_theme.bg_token())
            } else if is_reader() {
                AdaptiveColor::from(color("reader-canvas").dark)
            } else {
                theme().background
            }
        })
        .text_color(move || theme().foreground)
        .child(
            when(is_reader, move || {
                let win_r = win_reader.clone();
                when(is_novel_reader, move || {
                    views::novel_reader_screen(win_r.clone())
                })
                .otherwise({
                    let win_c = win_reader.clone();
                    move || views::reader_screen(win_c.clone())
                })
            })
            .otherwise(|| {
                view()
                    .flex_1()
                    .child(title_bar())
                    .child(
                        view()
                            .flex_1()
                            .min_h(px(0.0))
                            .flex_row()
                            .child(sidebar())
                            .child(workspace()),
                    )
            }),
        )
        .child(store::notices().overlay(move || !any_modal_open() && !is_reader()))
        .child(dialogs::about_dialog_overlay())
        .child(dialogs::quick_edit_dialog_overlay())
        .child(dialogs::cover_picker_dialog_overlay())
        .child(when(
            move || close_confirm_open.get(),
            move || {
                confirm_close_dialog(
                    close_confirm_open,
                    win_close_dlg.clone(),
                    crate::APP_META.name,
                    store::set_close_behavior,
                )
            },
        ))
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

fn workspace() -> impl IntoElement {
    let is_detail = move || matches!(store::route(), Route::Detail(_));
    view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .relative()
        .child(when(
            || matches!(store::active_tab_route(), Route::Library),
            || views::library_screen(false),
        ))
        .child(when(
            || matches!(store::active_tab_route(), Route::Favorites),
            || views::library_screen(true),
        ))
        .child(when(
            || matches!(store::active_tab_route(), Route::Settings),
            views::settings_screen,
        ))
        .child(when(is_detail, || {
            view()
                .absolute()
                .inset_0()
                .z_index(10)
                .bg(move || theme().background)
                .child(views::detail_screen())
        }))
}
