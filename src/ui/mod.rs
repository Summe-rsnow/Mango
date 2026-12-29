//! Mango UI design system layer built on `bento::ui`, `bento::motion`, and semantic `theme()` tokens.

mod buttons;
mod cards;
pub mod icons;
mod mobile;

pub use bento::motion::{
    MotionToken, NAVIGATION_MS, NAVIGATION_SHIFT_PT, PRESS_ICON_SCALE, PRESS_SCALE,
    effective_duration_for, effective_scale, is_reduced_motion, layout_animation,
    shared_element_transition, trigger_layout_animation,
};
pub use bento::ui::color;
pub use bento::ui::*;
pub use buttons::*;
pub use cards::*;
pub use mobile::*;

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
/// Safe inside `list` cells (uses zero local signals) and reactive to `is_reduced_motion()`.
pub fn cover_image(
    path: impl Fn() -> Option<String> + Copy + 'static,
    fit: ResizeMode,
) -> impl IntoElement {
    view()
        .relative()
        .w_full()
        .h_full()
        .overflow_hidden()
        .bg(move || surface_color(SurfaceRole::Inset))
        .items_center()
        .justify_center()
        .child(icons::svg_icon(icons::IMAGE, 28.0, move || {
            text_color_role(TextRole::Secondary).opacity(0.45)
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
            .fade_duration(move || effective_duration_for(MotionToken::Swap))
            .on_load(move |_: &Size<DevicePixels>| {
                if let Some(p) = path() {
                    store::clear_image_failed(&p);
                }
            })
            .on_error(move |_: &str| {
                if let Some(p) = path()
                    && store::has_cached_image(&p)
                {
                    store::mark_image_failed(&p);
                }
            })
            .absolute()
            .inset_0()
            .w_full()
            .h_full(),
        )
}

/// Minimal bottom-left corner icon badge identifying Manga vs Novel on series covers.
pub fn media_kind_corner_badge(is_novel: impl Fn() -> bool + Copy + 'static) -> impl IntoElement {
    view()
        .absolute()
        .bottom(px(8.0))
        .left(px(8.0))
        .w(px(22.0))
        .h(px(22.0))
        .rounded(move || radius_tier(RadiusTier::Sm))
        .border_1()
        .border_color(move || border_color(BorderRole::Subtle))
        .bg(move || surface_color(SurfaceRole::Raised).opacity(0.88))
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .child(when(is_novel, || {
            icons::svg_icon(icons::BOOK_OPEN, 12.0, move || {
                text_color_role(TextRole::Primary)
            })
        }))
        .child(when(
            move || !is_novel(),
            || {
                icons::svg_icon(icons::IMAGE, 12.0, move || {
                    text_color_role(TextRole::Secondary)
                })
            },
        ))
}
