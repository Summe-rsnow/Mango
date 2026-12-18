//! Workspace container routing primary tabs and full-screen Detail overlay.

use nsh_core::prelude::*;

use crate::store::{self, Route};
use crate::ui::{SurfaceRole, surface_color};
use crate::views;

pub(super) fn workspace() -> impl IntoElement {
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
                .bg(move || surface_color(SurfaceRole::Base))
                .child(views::detail_screen())
        }))
}
