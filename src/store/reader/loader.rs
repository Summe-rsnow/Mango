//! Chapter loading, image-window preloading, and debounced reading-progress persistence.

use std::sync::atomic::Ordering;
use std::time::Duration;

use nsh_core::prelude::*;

use crate::db::models::{ChapterSummary, MediaKind, PageLayout, ReadingMode, ReadingProgress};
use crate::db::operations;
use crate::scanner;

use super::super::navigate;
use super::super::novel::open_novel_reader;
use super::super::state::*;
use super::last_page_index;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChapterStartPos {
    Saved,
    First,
    End,
}

pub fn open_reader(series_path: String, chapter_path: String) {
    super::super::mobile::close_action_sheet();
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

pub(super) fn preload_reader_window(start_page: usize) {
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

pub(super) fn reader_is_double_untracked() -> bool {
    let st = settings_sig().get_untracked().0;
    st.reading_mode == ReadingMode::PageFlip && st.layout == PageLayout::Double
}

pub(crate) fn schedule_debounced_progress_save() {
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

pub(super) fn go_to_chapter_at(index: usize, ch: ChapterSummary, start_pos: ChapterStartPos) {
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
