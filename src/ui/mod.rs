//! Mango UI design system layer built on `bento::ui` and semantic `theme()` tokens.

pub mod icons;

pub use bento::ui::*;
pub use bento::ui::color;

use nsh_base::{switch, theme, Input};
use nsh_core::element::StyleRefinement;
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

/// A one-line text field with reactive bilingual placeholder and accessibility label.
pub fn text_field_reactive(
    value: impl IntoReactive<String>,
    placeholder: impl IntoReactive<String>,
    a11y_label: impl IntoReactive<SharedString>,
    on_change: impl Fn(&str) + 'static,
) -> Input {
    text_field(value, "", on_change)
        .placeholder(placeholder)
        .label(a11y_label)
}

/// A multiline textarea with reactive bilingual placeholder and accessibility label.
pub fn textarea_reactive(
    value: impl IntoReactive<String>,
    placeholder: impl IntoReactive<String>,
    a11y_label: impl IntoReactive<SharedString>,
    on_change: impl Fn(&str) + 'static,
) -> Input {
    textarea(value, "", on_change)
        .placeholder(placeholder)
        .label(a11y_label)
}

/// A themed toggle switch with a reactive bilingual accessibility label.
pub fn toggle_switch_reactive<M>(
    checked: impl Fn() -> bool + Copy + 'static,
    accessibility_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    switch()
        .checked(checked)
        .accessibility_label(accessibility_label)
        .on_change(move |next: &bool| on_change(*next))
        .focus_visible(focus_ring)
        .h_8()
        .flex_row()
        .items_center()
        .gap_2()
        .track_class("w-9 h-5 rounded-full bg-muted border border-border px-0.5 justify-center transition-colors checked:bg-primary checked:border-primary")
        .thumb_class("size-3.5 rounded-full bg-foreground transition-transform checked:translate-x-4 checked:bg-primary-foreground")
}

/// A reactive two-column metadata row.
pub fn meta_row_reactive(
    label: impl IntoReactive<SharedString>,
    value: impl IntoElement,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(label)
                .flex_shrink_0()
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
        .child(value)
}

/// A labeled form field wrapper (`label` above `control`).
pub fn form_field(
    label: impl IntoReactive<SharedString>,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
        .child(control)
}

/// Standard interactive card surface style helper.
pub fn interactive_card_border(s: StyleRefinement, selected: bool) -> StyleRefinement {
    s.border_1()
        .border_color(move || {
            if selected {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || theme().card)
}
