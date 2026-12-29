//! Comic reader session state, pagination math, progress flush, and page export.

mod loader;
mod state;

use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use mochi::ReaderImageHooks;
use mochi::image_cache::{
    SavePageError, SavePageOutcome, save_page_bytes_dialog, save_page_bytes_to_dirs,
    suggested_page_filename,
};
use nsh_core::prelude::*;

use crate::db::models::{ChapterSummary, FitMode, PageLayout, ReadingMode};
use crate::i18n;
use crate::image_loader;

use super::notices;
use super::settings::{set_fit_mode, set_page_layout, set_reading_mode, set_rtl};
use super::state::*;

use loader::{
    ChapterStartPos, go_to_chapter_at, preload_reader_window, reader_is_double_untracked,
};

pub(crate) use loader::{cancel_debounced_progress_save, schedule_debounced_progress_save};
pub use loader::{open_reader, reader_flush_progress};
pub use state::{
    close_reader_popovers, reader_chapter_picker_open, reader_display_page, reader_fit_mode,
    reader_hud_visible, reader_image_src, reader_is_double, reader_is_scroll,
    reader_jump_to_page_str, reader_layout, reader_mode, reader_page, reader_page_jump_draft,
    reader_page_jump_open, reader_pan, reader_pan_by, reader_quick_settings_open,
    reader_reset_zoom, reader_rtl, reader_set_pan, reader_set_zoom, reader_total_pages,
    reader_zoom, reader_zoom_by, set_reader_chapter_picker_open, set_reader_hud_visible,
    set_reader_page_jump_draft, set_reader_page_jump_open, set_reader_quick_settings_open,
    toggle_reader_chapter_picker, toggle_reader_hud, toggle_reader_quick_settings,
};

/// Pure zoom clamping helper (`0.25..=5.0`).
pub fn clamp_zoom(scale: f32) -> f32 {
    if !scale.is_finite() {
        return 1.0;
    }
    scale.clamp(0.25, 5.0)
}

/// Pure total-page helper for Single vs Double page layout.
pub fn compute_total_pages(image_count: usize, is_double: bool) -> usize {
    if image_count == 0 {
        0
    } else if is_double {
        image_count.div_ceil(2)
    } else {
        image_count
    }
}

/// Pure 1-based page number display helper for Single vs Double page layout.
pub fn compute_display_page(page_index: usize, image_count: usize, is_double: bool) -> usize {
    if image_count == 0 {
        0
    } else if is_double {
        (page_index / 2) + 1
    } else {
        page_index + 1
    }
}

/// Resolves a 1-based page jump input string into a clamped 0-based page index,
/// aligning to spread start (`even` index) when `is_double` is active.
pub fn resolve_jump_page_index(raw: &str, total_images: usize, is_double: bool) -> Option<usize> {
    if total_images == 0 {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = match trimmed.parse::<usize>() {
        Ok(n) => n,
        Err(e) if *e.kind() == std::num::IntErrorKind::PosOverflow => total_images,
        Err(_) => return None,
    };
    let page_1based = parsed.clamp(1, total_images);
    let idx = page_1based - 1;
    Some(if is_double { idx & !1 } else { idx })
}

/// Computes the 0-based last page index for `image_count`, aligning to spread start when `is_double`.
pub(crate) fn last_page_index(image_count: usize, is_double: bool) -> usize {
    let last = image_count.saturating_sub(1);
    if is_double && last > 0 {
        last & !1
    } else {
        last
    }
}

pub fn reader_series_path() -> String {
    reader_series_sig().get().0
}

pub fn reader_chapter_path() -> String {
    reader_chapter_sig().get().0
}

pub fn reader_chapters() -> Vec<ChapterSummary> {
    reader_chapters_sig().get().0
}

pub fn reader_chapter_index() -> usize {
    reader_chapter_idx_sig().get().0
}

pub fn reader_current_chapter_name() -> String {
    let idx = reader_chapter_idx_sig().get().0;
    reader_chapters_sig().with(|chs| chs.0.get(idx).map(|c| c.name.clone()).unwrap_or_default())
}

pub fn reader_has_prev_chapter() -> bool {
    reader_chapter_idx_sig().get().0 > 0
}

pub fn reader_has_next_chapter() -> bool {
    let idx = reader_chapter_idx_sig().get().0;
    let len = reader_chapters_sig().with(|c| c.0.len());
    idx + 1 < len
}

pub fn reader_images() -> Vec<String> {
    reader_images_sig().get().0
}

pub fn reader_image_count() -> usize {
    reader_images_sig().with(|imgs| imgs.0.len())
}

pub fn reader_loading() -> bool {
    reader_loading_sig().get().0
}

pub fn reader_set_page(page: usize) {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    if total == 0 {
        return;
    }
    let clamped = page.min(total - 1);
    reader_page_sig().set(ReaderPageState(clamped));
    preload_reader_window(clamped);
    schedule_debounced_progress_save();
}

fn reader_prev_page_raw() {
    let cur = reader_page_sig().get_untracked().0;
    let is_double = reader_is_double_untracked();
    let step = if is_double { 2 } else { 1 };
    let base = if is_double { cur & !1 } else { cur };
    if base > 0 {
        reader_set_page(base.saturating_sub(step));
    } else if reader_chapter_idx_sig().get_untracked().0 > 0 {
        reader_prev_chapter_at_end();
    }
}

fn reader_next_page_raw() {
    let cur = reader_page_sig().get_untracked().0;
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let is_double = reader_is_double_untracked();
    let step = if is_double { 2 } else { 1 };
    let base = if is_double { cur & !1 } else { cur };
    let at_last = base + step >= total;
    if at_last {
        let idx = reader_chapter_idx_sig().get_untracked().0;
        let len = reader_chapters_sig().with_untracked(|c| c.0.len());
        if idx + 1 < len {
            reader_next_chapter();
        }
    } else {
        reader_set_page(base + step);
    }
}

pub fn reader_prev_page() {
    if settings_sig().get_untracked().0.rtl {
        reader_next_page_raw();
    } else {
        reader_prev_page_raw();
    }
}

pub fn reader_next_page() {
    if settings_sig().get_untracked().0.rtl {
        reader_prev_page_raw();
    } else {
        reader_next_page_raw();
    }
}

pub fn reader_go_to_chapter(index: usize) {
    let chapters = reader_chapters_sig().get_untracked().0;
    let Some(ch) = chapters.get(index).cloned() else {
        return;
    };
    go_to_chapter_at(index, ch, ChapterStartPos::First);
}

pub fn reader_prev_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx > 0 {
        reader_go_to_chapter(idx - 1);
    }
}

/// Switches to the previous comic chapter and opens directly at its last page/spread.
pub fn reader_prev_chapter_at_end() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx == 0 {
        return;
    }
    let chapters = reader_chapters_sig().get_untracked().0;
    if let Some(ch) = chapters.get(idx - 1).cloned() {
        go_to_chapter_at(idx - 1, ch, ChapterStartPos::End);
    }
}

pub fn reader_next_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    let len = reader_chapters_sig().with_untracked(|c| c.0.len());
    if idx + 1 < len {
        reader_go_to_chapter(idx + 1);
    }
}

pub fn reader_set_mode(mode: ReadingMode) {
    set_reading_mode(mode);
}

pub fn reader_set_layout(layout: PageLayout) {
    set_page_layout(layout);
    let mut page = reader_page_sig().get_untracked().0;
    if layout == PageLayout::Double
        && settings_sig().get_untracked().0.reading_mode == ReadingMode::PageFlip
    {
        let aligned = page & !1;
        if aligned != page {
            page = aligned;
            reader_page_sig().set(ReaderPageState(page));
        }
    }
    preload_reader_window(page);
}

pub fn reader_set_fit_mode(fit: FitMode) {
    set_fit_mode(fit);
}

pub fn reader_toggle_rtl() {
    let next = !settings_sig().get_untracked().0.rtl;
    set_rtl(next);
}

/// Saves the comic page at `page_idx` (disk file or CBZ/ZIP archive entry) via a Save dialog.
pub fn save_reader_page_image(page_idx: usize) {
    let Some(img_path) = reader_images_sig().with_untracked(|imgs| imgs.0.get(page_idx).cloned())
    else {
        return;
    };
    let series_name = detail_sig()
        .with_untracked(|d| d.0.as_ref().map(|s| s.name.clone()))
        .unwrap_or_else(|| {
            let sp = reader_series_sig().get_untracked().0;
            std::path::Path::new(&sp)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "mango".to_owned())
        });
    let ch_name = reader_current_chapter_name();
    let loc = locale_sig().get_untracked().0;

    spawn_root(async move {
        let path_bg = img_path.clone();
        let bytes_res = blocking(move || image_loader::read_image_bytes(&path_bg)).await;
        let bytes = match bytes_res {
            Ok(Ok(b)) if !b.is_empty() => b,
            Ok(Err(e)) => {
                notices().notify_bad(i18n::tf(loc, "NoticeReadImageFailed", &[("err", &e)]));
                return;
            }
            _ => {
                notices().notify_bad(i18n::t(loc, "NoticeImageNotLoaded"));
                return;
            }
        };

        if bento::shell::is_mobile_platform() {
            let filename = suggested_page_filename(&series_name, &ch_name, page_idx, &bytes);
            let mut candidates: Vec<PathBuf> = Vec::new();
            #[cfg(target_os = "android")]
            {
                candidates.push(PathBuf::from("/storage/emulated/0/Pictures/Mango"));
                candidates.push(PathBuf::from("/sdcard/Pictures/Mango"));
            }
            if let Some(pic) = dirs::picture_dir() {
                candidates.push(pic.join("Mango"));
            }
            candidates.push(crate::paths::saved_pages_dir());

            match blocking(move || save_page_bytes_to_dirs(&filename, &bytes, &candidates)).await {
                Ok(Ok(dest)) => {
                    let path_s = dest.display().to_string();
                    notices().notify_ok(i18n::tf(loc, "NoticeSavedTo", &[("path", &path_s)]));
                }
                Ok(Err(e)) => {
                    notices().notify_bad(i18n::tf(loc, "NoticeSaveFailed", &[("err", &e)]));
                }
                Err(e) => {
                    let err_s = e.to_string();
                    notices().notify_bad(i18n::tf(loc, "NoticeSaveFailed", &[("err", &err_s)]));
                }
            }
        } else {
            match save_page_bytes_dialog(&series_name, &ch_name, page_idx, &bytes).await {
                Ok(SavePageOutcome::Saved(dest)) => {
                    let path_s = dest.display().to_string();
                    notices().notify_ok(i18n::tf(loc, "NoticeSavedTo", &[("path", &path_s)]));
                }
                Ok(SavePageOutcome::Cancelled) => {}
                Err(SavePageError::WriteFailed(e)) => {
                    notices().notify_bad(i18n::tf(loc, "NoticeSaveFailed", &[("err", &e)]));
                }
                Err(SavePageError::DialogFailed(e)) => {
                    notices().notify_bad(i18n::tf(loc, "NoticeSaveDialogFailed", &[("err", &e)]));
                }
            }
        }
    });
}

/// Snapshot of §06 [`ReaderImageHooks`] activity for diagnostics and tests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReaderHookStats {
    pub chapter_change_count: u64,
    pub chapter_gate_epoch: u64,
    pub stale_cancels: u64,
    pub prioritize_calls: u64,
    pub last_prioritized_indices: Vec<usize>,
    pub prefetch_paused: bool,
    pub prefetch_pause_events: u64,
    pub background_trims: u64,
}

/// Returns a snapshot of Mango's wired [`ReaderImageHooks`] lifecycle & image-budget state.
pub fn reader_hook_stats() -> ReaderHookStats {
    ReaderHookStats {
        chapter_change_count: HOOK_CHAPTER_CHANGES.load(Ordering::Acquire),
        chapter_gate_epoch: CHAPTER_GATE.current(),
        stale_cancels: HOOK_STALE_CANCELS.load(Ordering::Acquire),
        prioritize_calls: HOOK_PRIORITIZE_CALLS.load(Ordering::Acquire),
        last_prioritized_indices: HOOK_LAST_PRIORITIZED.lock().clone(),
        prefetch_paused: READER_PREFETCH_PAUSED.load(Ordering::Acquire),
        prefetch_pause_events: HOOK_PREFETCH_PAUSE_EVENTS.load(Ordering::Acquire),
        background_trims: HOOK_BACKGROUND_TRIMS.load(Ordering::Acquire),
    }
}

/// Builds Mango's [`mochi::ReaderImageHooks`] connecting chapter-switch cancellation,
/// visible-first request priority, and `Lifecycle::Background` prefetch pause & cache trim.
pub fn reader_image_hooks() -> ReaderImageHooks {
    let last_chapter_seen: Rc<Cell<Option<(String, usize)>>> = Rc::new(Cell::new(None));
    ReaderImageHooks {
        on_chapter_change: Some(Rc::new(move |chapter_idx| {
            let cur_series = reader_series_sig().get_untracked().0;
            let cur_chapter = reader_chapter_sig().get_untracked().0;
            let prev = last_chapter_seen.take();
            let same = prev
                .as_ref()
                .is_some_and(|(p, i)| *p == cur_chapter && *i == chapter_idx);
            last_chapter_seen.set(Some((cur_chapter.clone(), chapter_idx)));
            // Ignore initial mount callback and redundant unmount/duplicate callbacks from Mochi.
            if prev.is_none() || same {
                return;
            }
            let already_gated = {
                let mut gate_key = LAST_GATE_CHAPTER.lock();
                if gate_key.0 == cur_series && gate_key.1 == cur_chapter {
                    true
                } else {
                    *gate_key = (cur_series, cur_chapter);
                    false
                }
            };
            if already_gated {
                return;
            }
            CHAPTER_GATE.advance();
            READER_VISIBLE_PATHS.lock().clear();
            HOOK_CHAPTER_CHANGES.fetch_add(1, Ordering::AcqRel);
        })),
        prioritize_visible: Some(Rc::new(|visible| {
            HOOK_PRIORITIZE_CALLS.fetch_add(1, Ordering::AcqRel);
            *HOOK_LAST_PRIORITIZED.lock() = visible.to_vec();
            let imgs = reader_images_sig().get_untracked().0;
            let mut vis_paths = READER_VISIBLE_PATHS.lock();
            vis_paths.clear();
            for &idx in visible {
                if let Some(p) = imgs.get(idx) {
                    vis_paths.insert(p.clone());
                }
            }
            let prioritized: Vec<String> = visible
                .iter()
                .filter_map(|&idx| imgs.get(idx).cloned())
                .collect();
            drop(vis_paths);
            for path in prioritized {
                request_reader_image(&path);
            }
        })),
        on_prefetch_paused: Some(Rc::new(|paused| {
            let prev = READER_PREFETCH_PAUSED.swap(paused, Ordering::AcqRel);
            if prev != paused {
                HOOK_PREFETCH_PAUSE_EVENTS.fetch_add(1, Ordering::AcqRel);
            }
        })),
        on_background_trim: Some(Rc::new(|| {
            HOOK_BACKGROUND_TRIMS.fetch_add(1, Ordering::AcqRel);
            crate::image_loader::trim_on_background();
            let keep_visible: HashSet<String> = READER_VISIBLE_PATHS.lock().clone();
            IMAGE_LRU.lock().trim_for_background(
                &keep_visible,
                IMAGE_LRU_MAX_BYTES / 3,
                IMAGE_TRIM_MAX_NON_VISIBLE,
            );
        })),
        orientation_lock: Some(Rc::new(super::settings::reader_orientation_lock)),
        on_orientation_lock_change: Some(Rc::new(super::settings::set_reader_orientation_lock)),
    }
}
