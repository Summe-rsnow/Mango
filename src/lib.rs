//! Mango: 轻量高性能原生本地漫画与小说阅读器

pub mod db;
pub mod dialogs;
pub mod i18n;
pub mod image_loader;
pub mod novel;
pub mod paths;
pub mod scanner;
pub mod shell;
pub mod store;
pub mod ui;
pub mod views;

use bento::ui::{surface_color, text_color_role, SurfaceRole, TextRole};
use bento::AppMeta;
use nsh_core::prelude::*;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MANGO_THEME_JSON: &str = include_str!("../theme.json");

pub const APP_META: AppMeta = AppMeta {
    name: "Mango",
    version: APP_VERSION,
    tagline: "轻量高性能原生本地漫画与小说阅读器",
    github_repo: "Summe-rsnow/Mango",
    license: "Apache-2.0",
    brand_mark: |size| ui::icons::brand_mark(size).into_element(),
};

/// The app's UI set (`nsh.json` `"rust"`).
#[native_module("mango/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The application's root component (`nsh.json` `"root"`).
#[component]
pub fn App() -> impl IntoElement {
    store::load();

    let root_content = || {
        view()
            .flex_1()
            .bg(move || match store::route() {
                store::Route::Reader { .. } => {
                    AdaptiveColor::from(bento::ui::color("reader-canvas").dark)
                }
                store::Route::NovelReader { .. } => {
                    let preset = store::settings().novel_theme;
                    bento::ui::color(preset.bg_token())
                }
                _ => surface_color(SurfaceRole::Base),
            })
            .text_color(move || text_color_role(TextRole::Primary))
            .child(shell::screen())
    };

    if bento::shell::is_mobile_platform() {
        root_content().into_element()
    } else {
        bento::shell::desktop_window("Mango", 900.0, 600.0, 48.0, root_content).into_element()
    }
}
