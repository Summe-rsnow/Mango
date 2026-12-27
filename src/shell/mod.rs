//! Dual-platform adaptive root shell for Mango:
//! - [`desktop`]: 48px hidden title bar, 200px sidebar, system tray & frameless reader chrome
//! - [`mobile`]: Edge-to-Edge notch-aware top bar, collapsible search input, floating capsule
//!   3-tab dock (`Library / Favorites / Settings`) with scroll auto-hide & hardware back stack
//! - [`workspace`]: Library / Favorites / Settings views and full-screen Detail overlay

mod desktop;
mod mobile;
mod workspace;

use bento::shell::{
    NoticePosition, ViewportClass, confirm_close_dialog, is_mobile_platform,
    mobile_aware_notice_overlay_at,
};
use bento::ui::action_sheet;
use nsh_base::theme;
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::dialogs;
use crate::store::{self, Route};
use crate::ui::color;
use crate::views;

/// Adaptive dual-platform root screen of Mango.
pub fn screen() -> impl IntoElement {
    let is_mobile = is_mobile_platform();
    let win = nsh_core::element::desktop::current_window();
    let viewport_w = signal(if is_mobile { 400.0_f32 } else { 1040.0_f32 });
    let compact_nav = move || ViewportClass::from_width(viewport_w.get(), is_mobile).is_compact();
    let mobile_search_open = signal(false);
    let close_confirm_open = signal(false);

    let any_modal_open = move || {
        close_confirm_open.get()
            || store::confirm_remove_dir_target().is_some()
            || store::filter_sheet_open()
            || store::detail_menu_sheet_open()
            || store::about_open()
            || store::quick_edit_open()
            || store::cover_picker_open()
            || store::active_action_sheet().is_some()
    };

    store::notices().install_auto_dismiss();

    if is_mobile {
        on_back_press(move || {
            if mobile_search_open.get_untracked() {
                mobile_search_open.set(false);
                return true;
            }
            store::handle_mobile_back()
        });
    } else {
        desktop::install_desktop_hooks(win.clone(), close_confirm_open, any_modal_open);
    }

    // Non-reader Escape shortcut (recording isolation first, auto-cleaned when entering Reader/NovelReader).
    effect(move || {
        if store::route().is_reader() {
            return;
        }
        on_key_with(
            "escape",
            KeyOptions {
                when: When::Always,
                ..Default::default()
            },
            move |_| {
                if store::is_keymap_recording() {
                    store::set_keymap_recording(false);
                    return;
                }
                if close_confirm_open.get_untracked() {
                    close_confirm_open.set(false);
                    return;
                }
                if store::close_action_sheet() {
                    return;
                }
                if mobile_search_open.get_untracked() {
                    mobile_search_open.set(false);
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
    let is_reader = move || store::route().is_reader();
    let is_novel_reader = move || matches!(store::route(), Route::NovelReader { .. });
    let win_reader = win.clone();
    let win_close_dlg = win;

    view()
        .flex_1()
        .relative()
        .on_layout(move |bounds: &Bounds<Points>| {
            if bounds.size.width.0 > 0.0 {
                viewport_w.set(bounds.size.width.0);
            }
        })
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
        // Immersive full-bleed reader or adaptive main shell
        .child(
            when(is_reader, move || {
                let win_r = win_reader.clone();
                let win_c = win_reader.clone();
                view()
                    .flex_1()
                    .w_full()
                    .h_full()
                    .bg(move || {
                        if is_novel_reader() {
                            color(store::settings().novel_theme.bg_token())
                        } else {
                            AdaptiveColor::from(color("reader-canvas").dark)
                        }
                    })
                    .child(dynamic(move || {
                        let lock = store::reader_orientation_lock();
                        nsh_base::nav_page()
                            .key(lock.as_key())
                            .hidden()
                            .supported_orientations(lock.supported_orientations())
                            .status_bar(move || {
                                let light_fg =
                                    !is_novel_reader() || store::settings().novel_theme.is_dark();
                                mochi::reader_immersive_status_bar(
                                    store::reader_hud_visible(),
                                    light_fg,
                                    bento::motion::is_reduced_motion(),
                                )
                            })
                    }))
                    .child(
                        when(is_novel_reader, move || {
                            views::novel_reader_screen(win_r.clone())
                        })
                        .otherwise(move || views::reader_screen(win_c.clone())),
                    )
            })
            .otherwise(move || {
                when(compact_nav, move || {
                    mobile::compact_shell(mobile_search_open)
                })
                .otherwise(move || desktop::expanded_shell(is_mobile, mobile_search_open))
            }),
        )
        // Global mobile action sheet layer
        .child(dynamic(move || {
            if let Some(sheet) = store::active_action_sheet() {
                let items = (sheet.items)();
                action_sheet(sheet.title, sheet.subtitle, items, || {
                    store::close_action_sheet();
                })
                .into_element()
            } else {
                view().into_element()
            }
        }))
        // Floating notices overlay (bottom above floating dock on mobile so top bar stays unobstructed)
        .child(mobile_aware_notice_overlay_at(
            &store::notices(),
            if is_mobile {
                NoticePosition::Bottom
            } else {
                NoticePosition::Top
            },
            move || !any_modal_open() && !is_reader(),
        ))
        .child(dialogs::about_dialog_overlay())
        .child(dialogs::quick_edit_dialog_overlay())
        .child(dialogs::cover_picker_dialog_overlay())
        .child(dialogs::confirm_remove_dir_dialog_overlay())
        .child(when(
            move || !is_mobile && close_confirm_open.get(),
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
