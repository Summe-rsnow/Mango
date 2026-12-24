//! Workspace container routing primary tabs and native NavStack Detail transition.

use bento::motion::{shared_screen_animation, slide_screen_animation};
use bento::shell::{bind_aux_navigation, is_mobile_platform};
use nsh_base::{nav_page, nav_stack};
use nsh_core::prelude::*;

use crate::store::{self, DetailTransitionKind, Route};
use crate::ui::{SurfaceRole, surface_color};
use crate::views;

pub(super) fn workspace() -> impl IntoElement {
    let is_detail = move || matches!(store::route(), Route::Detail(_));
    let tabs_root = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .relative()
        .bg(move || surface_color(SurfaceRole::Base))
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
        ));

    let stack = nav_stack()
        .flex_1()
        .w_full()
        .h_full()
        .min_w(px(0.0))
        .child(
            nav_page()
                .key("workspace-root")
                .header_visible(false)
                .child(tabs_root),
        )
        .child(when(is_detail, || {
            nav_page()
                .key("detail")
                .header_visible(false)
                .animation(move || match store::detail_transition_kind() {
                    DetailTransitionKind::Instant => ScreenAnimation::None,
                    DetailTransitionKind::SharedElement => shared_screen_animation(),
                    DetailTransitionKind::Navigation => slide_screen_animation(),
                })
                .on_dismiss(|| {
                    if matches!(untracked(store::route), Route::Detail(_)) {
                        store::go_back_from_detail();
                    }
                })
                .child(
                    view()
                        .flex_1()
                        .w_full()
                        .h_full()
                        .bg(move || surface_color(SurfaceRole::Base))
                        .child(views::detail_screen()),
                )
        }));

    if is_mobile_platform() {
        stack.into_element()
    } else {
        bind_aux_navigation(
            view().flex_1().min_w(px(0.0)).h_full().child(stack),
            || {
                if matches!(untracked(store::route), Route::Detail(_)) {
                    store::go_back_from_detail();
                }
            },
            || {},
        )
        .into_element()
    }
}
