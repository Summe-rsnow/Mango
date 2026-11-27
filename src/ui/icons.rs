//! Vector icons re-exported from Bento plus Mango's own brand mark.

pub use bento::ui::icons::*;
use nsh_core::prelude::IntoElement;

/// Embedded Mango brand mark SVG (`assets/logo-mark.svg`).
pub const LOGO_MARK: &str = include_str!("../../assets/logo-mark.svg");

/// Renders Mango's full-color vector brand mark at `size` points.
pub fn brand_mark(size: f32) -> impl IntoElement {
    bento::ui::icons::brand_mark_svg(LOGO_MARK, size)
}
