//! Reader HUD, popover, page-jump, zoom, pan, and display-mode state & actions.

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode};

use super::super::state::*;
use super::loader::reader_is_double_untracked;
use super::{
    clamp_zoom, compute_display_page, compute_total_pages, reader_image_count, reader_set_page,
    resolve_jump_page_index,
};

pub fn reader_page() -> usize {
    reader_page_sig().get().0
}

pub fn reader_total_pages() -> usize {
    compute_total_pages(reader_image_count(), reader_is_double())
}

pub fn reader_display_page() -> usize {
    compute_display_page(reader_page(), reader_image_count(), reader_is_double())
}

pub fn reader_image_src(index: usize) -> Option<ImageSrc> {
    let path = reader_images_sig().with(|imgs| imgs.0.get(index).cloned())?;
    image_src_for(&path)
}

pub fn reader_zoom() -> f32 {
    reader_zoom_sig().get().0
}

pub fn reader_pan() -> (f32, f32) {
    reader_pan_sig().get().0
}

pub fn reader_hud_visible() -> bool {
    reader_hud_sig().get().0
        || reader_qs_sig().get().0
        || reader_cp_sig().get().0
        || reader_pj_sig().get().0
}

pub fn set_reader_hud_visible(visible: bool) {
    reader_hud_sig().set(ReaderHudVisibleState(visible));
}

pub fn toggle_reader_hud() {
    if reader_qs_sig().get_untracked().0
        || reader_cp_sig().get_untracked().0
        || reader_pj_sig().get_untracked().0
    {
        close_reader_popovers();
        return;
    }
    let next = !reader_hud_sig().get_untracked().0;
    reader_hud_sig().set(ReaderHudVisibleState(next));
}

pub fn reader_quick_settings_open() -> bool {
    reader_qs_sig().get().0
}

pub fn set_reader_quick_settings_open(open: bool) {
    batch(|| {
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_qs_sig().set(ReaderQuickSettingsState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
        }
    });
}

pub fn toggle_reader_quick_settings() {
    let next = !reader_qs_sig().get_untracked().0;
    set_reader_quick_settings_open(next);
}

pub fn reader_chapter_picker_open() -> bool {
    reader_cp_sig().get().0
}

pub fn set_reader_chapter_picker_open(open: bool) {
    batch(|| {
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_cp_sig().set(ReaderChapterPickerState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
        }
    });
}

pub fn toggle_reader_chapter_picker() {
    let next = !reader_cp_sig().get_untracked().0;
    set_reader_chapter_picker_open(next);
}

pub fn reader_page_jump_open() -> bool {
    reader_pj_sig().get().0
}

pub fn reader_page_jump_draft() -> String {
    reader_pj_draft_sig().get().0
}

pub fn set_reader_page_jump_draft(draft: impl Into<String>) {
    reader_pj_draft_sig().set(ReaderPageJumpDraftState(draft.into()));
}

pub fn set_reader_page_jump_open(open: bool) {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let cur = reader_page_sig().get_untracked().0;
    batch(|| {
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
            let initial = if total == 0 {
                String::new()
            } else {
                (cur + 1).min(total).to_string()
            };
            reader_pj_draft_sig().set(ReaderPageJumpDraftState(initial));
        }
    });
}

pub fn reader_jump_to_page_str(raw: &str) -> Option<usize> {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let target = resolve_jump_page_index(raw, total, reader_is_double_untracked());
    reader_pj_sig().set(ReaderPageJumpOpenState(false));
    if let Some(idx) = target {
        reader_set_page(idx);
    }
    target
}

pub fn close_reader_popovers() -> bool {
    let qs = reader_qs_sig().get_untracked().0;
    let cp = reader_cp_sig().get_untracked().0;
    let pj = reader_pj_sig().get_untracked().0;
    if qs || cp || pj {
        batch(|| {
            reader_qs_sig().set(ReaderQuickSettingsState(false));
            reader_cp_sig().set(ReaderChapterPickerState(false));
            reader_pj_sig().set(ReaderPageJumpOpenState(false));
        });
        true
    } else {
        false
    }
}

pub fn reader_mode() -> ReadingMode {
    settings_sig().get().0.reading_mode
}

pub fn reader_layout() -> PageLayout {
    settings_sig().get().0.layout
}

pub fn reader_fit_mode() -> FitMode {
    settings_sig().get().0.fit_mode
}

pub fn reader_rtl() -> bool {
    settings_sig().get().0.rtl
}

pub fn reader_is_scroll() -> bool {
    settings_sig().get().0.reading_mode == ReadingMode::Scroll
}

pub fn reader_is_double() -> bool {
    let st = settings_sig().get().0;
    st.reading_mode == ReadingMode::PageFlip && st.layout == PageLayout::Double
}

pub fn reader_set_zoom(scale: f32) {
    reader_zoom_sig().set(ReaderZoomState(clamp_zoom(scale)));
}

pub fn reader_zoom_by(delta: f32) {
    let cur = reader_zoom_sig().get_untracked().0;
    reader_set_zoom(cur + delta);
}

pub fn reader_reset_zoom() {
    batch(|| {
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
    });
}

pub fn reader_set_pan(x: f32, y: f32) {
    reader_pan_sig().set(ReaderPanState((x, y)));
}

pub fn reader_pan_by(dx: f32, dy: f32) {
    let (x, y) = reader_pan_sig().get_untracked().0;
    reader_pan_sig().set(ReaderPanState((x + dx, y + dy)));
}
