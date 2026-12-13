//! Async image cache, comic reader session state, pagination, progress flush, and page export.

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mochi::image_cache::{
    save_page_bytes_dialog, save_page_bytes_to_dirs, suggested_page_filename, SavePageError,
    SavePageOutcome,
};
use mochi::ReaderImageHooks;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::db::models::{
    ChapterSummary, FitMode, MediaKind, PageLayout, ReadingMode, ReadingProgress,
};
use crate::db::operations;
use crate::i18n;
use crate::image_loader;
use crate::scanner;

use super::novel::open_novel_reader;
use super::settings::{set_fit_mode, set_page_layout, set_reading_mode, set_rtl};
use super::state::*;
use super::{navigate, notices};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChapterStartPos {
    Saved,
    First,
    End,
}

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
pub fn resolve_jump_page_index(
    raw: &str,
    total_images: usize,
    is_double: bool,
) -> Option<usize> {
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

// ── Reader ──────────────────────────────────────────────────────────────────

pub fn open_reader(series_path: String, chapter_path: String) {
    super::mobile::close_action_sheet();
    let is_novel = current_db()
        .and_then(|db_arc| operations::get_series(&db_arc.lock(), &series_path))
        .is_some_and(|r| r.media_kind == MediaKind::Novel)
        || scanner::novel::is_novel_file(&series_path)
        || chapter_path.contains("::epub::")
        || chapter_path.contains("::txt::")
        || scanner::novel::is_txt(&chapter_path);

    if is_novel {
        open_novel_reader(series_path, chapter_path);
        return;
    }

    if matches!(
        route_sig().get_untracked().0,
        Route::Reader { .. } | Route::NovelReader { .. }
    ) {
        reader_flush_progress();
    }
    CHAPTER_GATE.advance();
    READER_VISIBLE_PATHS.lock().clear();
    READER_PREFETCH_PAUSED.store(false, Ordering::Release);
    batch(|| {
        reader_series_sig().set(ReaderSeriesState(series_path.clone()));
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        reader_loading_sig().set(ReaderLoadingState(true));
        reader_images_sig().set(ReaderImagesState(Vec::new()));
        reader_page_sig().set(ReaderPageState(0));
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
        reader_hud_sig().set(ReaderHudVisibleState(true));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_pj_draft_sig().set(ReaderPageJumpDraftState(String::new()));
    });
    navigate(Route::Reader {
        series_path: series_path.clone(),
        chapter_path: chapter_path.clone(),
    });
    load_reader_chapter(series_path, chapter_path, ChapterStartPos::Saved);
}

fn load_reader_chapter(series_path: String, chapter_path: String, start_pos: ChapterStartPos) {
    let Some(db_arc) = current_db() else {
        reader_loading_sig().set(ReaderLoadingState(false));
        return;
    };

    reader_loading_sig().set(ReaderLoadingState(true));
    let sr_clone = series_path.clone();
    let ch_clone = chapter_path.clone();
    let is_double = reader_is_double_untracked();

    spawn_root(async move {
        let data = blocking(move || {
            let db_guard = db_arc.lock();
            let rec = operations::get_series(&db_guard, &sr_clone);
            let mut chapters: Vec<ChapterSummary> = rec
                .as_ref()
                .map(|r| {
                    r.chapters
                        .iter()
                        .map(|c| ChapterSummary {
                            name: c.name.clone(),
                            path: c.path.clone(),
                            images: c.images.clone(),
                            image_count: c.image_count,
                        })
                        .collect()
                })
                .unwrap_or_default();

            if chapters.is_empty() && !sr_clone.is_empty() {
                chapters = scanner::scan_series(&sr_clone);
            }

            let mut images = chapters
                .iter()
                .find(|c| c.path == ch_clone)
                .map(|c| c.images.clone())
                .unwrap_or_default();

            if images.is_empty() {
                images = scanner::scan_series(&ch_clone)
                    .into_iter()
                    .flat_map(|c| c.images)
                    .collect();
            }

            let start_page = match start_pos {
                ChapterStartPos::First => 0,
                ChapterStartPos::End => last_page_index(images.len(), is_double),
                ChapterStartPos::Saved if !sr_clone.is_empty() => {
                    operations::get_reading_progress(&db_guard, &sr_clone)
                        .ok()
                        .flatten()
                        .filter(|p| p.chapter_path == ch_clone)
                        .map(|p| (p.page_index as usize).min(images.len().saturating_sub(1)))
                        .unwrap_or(0)
                }
                ChapterStartPos::Saved => 0,
            };

            (chapters, images, start_page)
        })
        .await;

        if reader_chapter_sig().get_untracked().0 != chapter_path {
            return;
        }

        if let Ok((chapters, images, start_page)) = data {
            let ch_idx = chapters
                .iter()
                .position(|c| c.path == chapter_path)
                .unwrap_or(0);
            batch(|| {
                reader_chapters_sig().set(ReaderChaptersState(chapters));
                reader_chapter_idx_sig().set(ReaderChapterIdxState(ch_idx));
                reader_images_sig().set(ReaderImagesState(images));
                reader_page_sig().set(ReaderPageState(start_page));
                reader_loading_sig().set(ReaderLoadingState(false));
            });
            preload_reader_window(start_page);
        } else {
            reader_loading_sig().set(ReaderLoadingState(false));
        }
    });
}

fn preload_reader_window(start_page: usize) {
    let images = reader_images_sig().get_untracked().0;
    if images.is_empty() {
        return;
    }
    let is_double = reader_is_double_untracked();
    let start = start_page.saturating_sub(2);
    let end = (start_page + if is_double { 6 } else { 5 }).min(images.len());
    {
        let mut vis = READER_VISIBLE_PATHS.lock();
        if let Some(p) = images.get(start_page) {
            vis.insert(p.clone());
        }
        if is_double && let Some(p) = images.get(start_page + 1) {
            vis.insert(p.clone());
        }
    }
    for img in images.iter().take(end).skip(start) {
        request_reader_image(img);
    }
}

fn reader_is_double_untracked() -> bool {
    let st = settings_sig().get_untracked().0;
    st.reading_mode == ReadingMode::PageFlip && st.layout == PageLayout::Double
}

pub(super) fn schedule_debounced_progress_save() {
    let next_seq = reader_save_seq_sig().get_untracked().0.wrapping_add(1);
    reader_save_seq_sig().set(ReaderSaveSeqState(next_seq));
    set_timeout_root(Duration::from_millis(500), move || {
        if reader_save_seq_sig().get_untracked().0 == next_seq {
            reader_flush_progress();
        }
    });
}

pub fn reader_flush_progress() {
    let series_path = reader_series_sig().get_untracked().0;
    let chapter_path = reader_chapter_sig().get_untracked().0;
    if series_path.is_empty() || chapter_path.is_empty() {
        return;
    }
    let page = reader_page_sig().get_untracked().0 as u32;
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    let is_fav = operations::get_series(&db_guard, &series_path)
        .map(|s| s.is_favorite)
        .unwrap_or(false);
    let prog = ReadingProgress {
        series_path: series_path.clone(),
        chapter_path,
        page_index: page,
        updated_at: chrono::Utc::now().to_rfc3339(),
    };
    if let Err(err) = operations::save_reading_progress(&db_guard, &prog, is_fav) {
        log::warn!("Failed to save reading progress: {err}");
    } else {
        let lib_last = operations::get_last_read_series(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        let fav_last = operations::get_last_read_favorite(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        batch(|| {
            last_read_lib_sig().set(LastReadLibraryState(lib_last));
            last_read_fav_sig().set(LastReadFavoriteState(fav_last));
        });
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
    reader_chapters_sig().with(|chs| {
        chs.0
            .get(idx)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    })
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
    let step = if reader_is_double_untracked() { 2 } else { 1 };
    if cur > 0 {
        reader_set_page(cur.saturating_sub(step));
    } else if reader_chapter_idx_sig().get_untracked().0 > 0 {
        reader_prev_chapter_at_end();
    }
}

fn reader_next_page_raw() {
    let cur = reader_page_sig().get_untracked().0;
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let is_double = reader_is_double_untracked();
    let step = if is_double { 2 } else { 1 };
    let at_last = if is_double {
        cur + 2 >= total
    } else {
        cur + 1 >= total
    };
    if at_last {
        let idx = reader_chapter_idx_sig().get_untracked().0;
        let len = reader_chapters_sig().with_untracked(|c| c.0.len());
        if idx + 1 < len {
            reader_next_chapter();
        }
    } else if cur + step < total {
        reader_set_page(cur + step);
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

fn go_to_chapter_at(index: usize, ch: ChapterSummary, start_pos: ChapterStartPos) {
    reader_flush_progress();
    CHAPTER_GATE.advance();
    READER_VISIBLE_PATHS.lock().clear();
    let series_path = reader_series_sig().get_untracked().0;
    batch(|| {
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_pj_draft_sig().set(ReaderPageJumpDraftState(String::new()));
        reader_chapter_sig().set(ReaderChapterState(ch.path.clone()));
        reader_chapter_idx_sig().set(ReaderChapterIdxState(index));
        reader_images_sig().set(ReaderImagesState(Vec::new()));
        reader_page_sig().set(ReaderPageState(0));
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
        route_sig().set(ActiveRoute(Route::Reader {
            series_path: series_path.clone(),
            chapter_path: ch.path.clone(),
        }));
    });
    load_reader_chapter(series_path, ch.path, start_pos);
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

pub fn reader_set_mode(mode: ReadingMode) {
    set_reading_mode(mode);
}

pub fn reader_set_layout(layout: PageLayout) {
    set_page_layout(layout);
    let page = reader_page_sig().get_untracked().0;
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

            match save_page_bytes_to_dirs(&filename, &bytes, &candidates) {
                Ok(dest) => {
                    let path_s = dest.display().to_string();
                    notices().notify_ok(i18n::tf(loc, "NoticeSavedTo", &[("path", &path_s)]));
                }
                Err(e) => {
                    notices().notify_bad(i18n::tf(loc, "NoticeSaveFailed", &[("err", &e)]));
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
    ReaderImageHooks {
        on_chapter_change: Some(Rc::new(|_chapter_idx| {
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
            let keep_covers: HashSet<String> = all_series_sig()
                .with_untracked(|s| s.0.iter().filter_map(|x| x.cover_path.clone()).collect());
            let keep_visible: HashSet<String> = READER_VISIBLE_PATHS.lock().clone();
            image_cache_sig().update(|cache| {
                if cache.0.len() > 24 {
                    cache
                        .0
                        .retain(|k, _| keep_covers.contains(k) || keep_visible.contains(k));
                }
            });
        })),
    }
}
