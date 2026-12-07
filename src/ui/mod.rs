//! Mango UI design system layer built on `bento::ui` and semantic `theme()` tokens.

pub mod icons;

pub use bento::ui::color;
pub use bento::ui::*;

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::store;

/// Reactive bilingual lookup for UI copy key `key`.
pub fn t(key: &'static str) -> &'static str {
    crate::i18n::t(store::locale(), key)
}

/// Maps a [`ReadingStatus`] to its localized text label.
pub fn status_label(status: ReadingStatus) -> &'static str {
    match status {
        ReadingStatus::None => t("EditStatusNone"),
        ReadingStatus::WantToRead => t("EditStatusWantToRead"),
        ReadingStatus::Completed => t("EditStatusCompleted"),
        ReadingStatus::OnHold => t("EditStatusOnHold"),
    }
}

/// Maps a [`ReadingStatus`] to its semantic [`ValueTone`].
pub fn status_tone(status: ReadingStatus) -> ValueTone {
    match status {
        ReadingStatus::WantToRead => ValueTone::Info,
        ReadingStatus::Completed => ValueTone::Ok,
        ReadingStatus::OnHold => ValueTone::Warn,
        ReadingStatus::None => ValueTone::Neutral,
    }
}

/// Renders a localized status badge combining text and semantic tone.
pub fn status_badge_for(status: ReadingStatus) -> impl IntoElement {
    status_badge(move || status_label(status), move || status_tone(status))
}

/// Renders a reactive localized status badge for recycled cells (zero per-row signals).
pub fn status_badge_reactive(
    status: impl Fn() -> ReadingStatus + Copy + 'static,
) -> impl IntoElement {
    status_badge(
        move || status_label(status()),
        move || status_tone(status()),
    )
}

/// Renders a cover or candidate thumbnail image resolved asynchronously via `store`.
/// Safe inside `virtual_list` cells (uses zero local signals).
pub fn cover_image(
    path: impl Fn() -> Option<String> + Copy + 'static,
    fit: ResizeMode,
) -> impl IntoElement {
    let fade_ms = if reduce_motion() { 0.0 } else { 150.0 };
    view()
        .relative()
        .w_full()
        .h_full()
        .overflow_hidden()
        .bg(move || theme().muted)
        .items_center()
        .justify_center()
        .child(icons::svg_icon(icons::IMAGE, 28.0, move || {
            theme().muted_foreground.opacity(0.45)
        }))
        .child(
            image(move || {
                if let Some(p) = path() {
                    if let Some(src) = store::image_src_for(&p) {
                        return src;
                    }
                    store::request_image(&p);
                }
                nsh_core::element::ImageSrc::from("")
            })
            .object_fit(fit)
            .fade_duration(fade_ms)
            .absolute()
            .inset_0()
            .w_full()
            .h_full(),
        )
}
