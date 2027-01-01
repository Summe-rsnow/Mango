//! Novel reader session state, chapter switching, typography settings, and async loading.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use nsh_core::prelude::*;

use crate::db::models::ChapterSummary;
use crate::db::operations;
use crate::novel::{NovelBlock, NovelColumns, NovelPageMode, NovelThemePreset};
use crate::scanner;

use super::navigate;
use super::reader::{
    cancel_debounced_progress_save, reader_flush_progress, schedule_debounced_progress_save,
};
use super::state::{request_reader_image, *};

type NovelFlipCb = Rc<dyn Fn(i32)>;

thread_local! {
    /// Active novel reader animated page-flip callback (`dir > 0` next, `dir < 0` prev).
    static NOVEL_FLIP_CB: RefCell<Option<NovelFlipCb>> = const { RefCell::new(None) };
}

pub fn set_novel_flip_handler(cb: Option<NovelFlipCb>) {
    NOVEL_FLIP_CB.with(|slot| {
        *slot.borrow_mut() = cb;
    });
}

pub fn novel_step_page(delta: i32) {
    let cb = NOVEL_FLIP_CB.with(|slot| slot.borrow().clone());
    if let Some(cb) = cb {
        cb(delta);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NovelStartPos {
    Saved,
    Start,
    End,
}

pub fn novel_blocks() -> Vec<NovelBlock> {
    novel_blocks_sig().get().0
}

pub fn novel_char_offset() -> usize {
    novel_char_offset_sig().get().0
}

/// Offset accessor passed to `mochi::NovelReaderHost::char_offset`.
/// Translates the internal `PENDING_NOVEL_START_AT_END` flag to Mochi's end-of-chapter
/// jump contract without ever storing `usize::MAX` in signals or `redb`.
pub fn novel_char_offset_for_host() -> usize {
    let real = novel_char_offset_sig().get().0;
    if PENDING_NOVEL_START_AT_END.load(Ordering::Acquire) {
        usize::MAX
    } else {
        real
    }
}

pub fn novel_error() -> Option<String> {
    novel_error_sig().get().0
}

pub fn set_novel_page_mode(mode: NovelPageMode) {
    update_settings_and_persist(|s| s.novel_page_mode = mode);
}

pub fn set_novel_theme(preset: NovelThemePreset) {
    update_settings_and_persist(|s| s.novel_theme = preset);
}

pub fn set_novel_columns(cols: NovelColumns) {
    update_settings_and_persist(|s| s.novel_columns = cols);
}

pub fn set_novel_font_size(size: u32) {
    update_settings_and_persist(|s| s.novel_font_size = size.clamp(10, 40));
}

pub fn set_novel_line_height_pct(pct: u32) {
    update_settings_and_persist(|s| s.novel_line_height_pct = pct.clamp(110, 300));
}

pub fn set_novel_padding(pad: u32) {
    update_settings_and_persist(|s| s.novel_padding = pad.clamp(4, 320));
}

pub fn set_novel_vertical_padding(pad: u32) {
    update_settings_and_persist(|s| s.novel_vertical_padding = pad.clamp(4, 80));
}

pub fn set_novel_paragraph_spacing(gap: u32) {
    update_settings_and_persist(|s| s.novel_paragraph_spacing = gap.clamp(0, 36));
}

pub fn set_novel_convert_sc(enabled: bool) {
    update_settings_and_persist(|s| s.novel_convert_sc = enabled);
}

pub fn open_novel_reader(series_path: String, chapter_path: String) {
    super::mobile::close_action_sheet();
    if matches!(
        route_sig().get_untracked().0,
        Route::Reader { .. } | Route::NovelReader { .. }
    ) {
        reader_flush_progress();
    }
    cancel_debounced_progress_save();
    PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
    CHAPTER_GATE.advance();
    HOOK_CHAPTER_CHANGES.fetch_add(1, Ordering::AcqRel);
    *LAST_GATE_CHAPTER.lock() = (series_path.clone(), chapter_path.clone());
    READER_VISIBLE_PATHS.lock().clear();
    READER_PREFETCH_PAUSED.store(false, Ordering::Release);
    batch(|| {
        reader_series_sig().set(ReaderSeriesState(series_path.clone()));
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        reader_chapter_idx_sig().set(ReaderChapterIdxState(0));
        reader_page_sig().set(ReaderPageState(0));
        reader_loading_sig().set(ReaderLoadingState(true));
        novel_blocks_sig().set(NovelBlocksState(Vec::new()));
        novel_char_offset_sig().set(NovelCharOffsetState(0));
        novel_error_sig().set(NovelErrorState(None));
        reader_hud_sig().set(ReaderHudVisibleState(true));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
    });
    navigate(Route::NovelReader {
        series_path: series_path.clone(),
        chapter_path: chapter_path.clone(),
    });
    load_novel_chapter_async(series_path, chapter_path, NovelStartPos::Saved);
}

fn switch_novel_chapter_at(chapter_path: String, start_pos: NovelStartPos) {
    let series_path = reader_series_sig().get_untracked().0;
    if series_path.is_empty() {
        return;
    }
    cancel_debounced_progress_save();
    reader_flush_progress();
    let start_at_end = start_pos == NovelStartPos::End;
    PENDING_NOVEL_START_AT_END.store(start_at_end, Ordering::Release);
    CHAPTER_GATE.advance();
    HOOK_CHAPTER_CHANGES.fetch_add(1, Ordering::AcqRel);
    *LAST_GATE_CHAPTER.lock() = (series_path.clone(), chapter_path.clone());
    READER_VISIBLE_PATHS.lock().clear();
    batch(|| {
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        reader_page_sig().set(ReaderPageState(0));
        novel_blocks_sig().set(NovelBlocksState(Vec::new()));
        novel_char_offset_sig().set(NovelCharOffsetState(0));
        novel_error_sig().set(NovelErrorState(None));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        route_sig().set(ActiveRoute(Route::NovelReader {
            series_path: series_path.clone(),
            chapter_path: chapter_path.clone(),
        }));
    });
    load_novel_chapter_async(series_path, chapter_path, start_pos);
}

pub fn switch_novel_chapter(chapter_path: String) {
    switch_novel_chapter_at(chapter_path, NovelStartPos::Start);
}

pub fn novel_prev_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx == 0 {
        return;
    }
    let next_ch =
        reader_chapters_sig().with_untracked(|c| c.0.get(idx - 1).map(|ch| ch.path.clone()));
    if let Some(p) = next_ch {
        switch_novel_chapter(p);
    }
}

/// Switches to the previous novel chapter and opens directly at its last page.
pub fn novel_prev_chapter_at_end() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx == 0 {
        return;
    }
    let next_ch =
        reader_chapters_sig().with_untracked(|c| c.0.get(idx - 1).map(|ch| ch.path.clone()));
    if let Some(p) = next_ch {
        switch_novel_chapter_at(p, NovelStartPos::End);
    }
}

pub fn novel_next_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    let next_ch =
        reader_chapters_sig().with_untracked(|c| c.0.get(idx + 1).map(|ch| ch.path.clone()));
    if let Some(p) = next_ch {
        switch_novel_chapter(p);
    }
}

pub fn set_novel_char_offset(offset: usize) {
    if offset == usize::MAX {
        return;
    }
    PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
    novel_char_offset_sig().set(NovelCharOffsetState(offset));
    reader_page_sig().set(ReaderPageState(offset));
    schedule_debounced_progress_save();
}

fn load_novel_chapter_async(series_path: String, chapter_path: String, start_pos: NovelStartPos) {
    let Some(db_arc) = current_db() else {
        PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
        reader_loading_sig().set(ReaderLoadingState(false));
        return;
    };
    reader_loading_sig().set(ReaderLoadingState(true));
    novel_error_sig().set(NovelErrorState(None));
    let gate_token = CHAPTER_GATE.current();
    let sr_clone = series_path.clone();
    let ch_clone = chapter_path.clone();

    spawn_root(async move {
        let data = blocking(move || {
            flush_pending_db_writes_on_bg(&db_arc);
            let (chapters, start_offset) = {
                let db_guard = db_arc.lock();
                let rec = operations::get_series(&db_guard, &sr_clone);
                let chapters: Vec<ChapterSummary> = rec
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

                let start_offset = match start_pos {
                    NovelStartPos::Start | NovelStartPos::End => 0,
                    NovelStartPos::Saved if !sr_clone.is_empty() => {
                        operations::get_reading_progress(&db_guard, &sr_clone)
                            .ok()
                            .flatten()
                            .filter(|p| p.chapter_path == ch_clone)
                            .map(|p| {
                                if p.page_index == u32::MAX {
                                    0
                                } else {
                                    p.page_index as usize
                                }
                            })
                            .unwrap_or(0)
                    }
                    NovelStartPos::Saved => 0,
                };
                (chapters, start_offset)
            };

            let blocks_res = scanner::novel::load_novel_chapter(&ch_clone);
            (chapters, blocks_res, start_offset)
        })
        .await;

        if !CHAPTER_GATE.is_current(gate_token)
            || reader_chapter_sig().get_untracked().0 != chapter_path
        {
            return;
        }

        let Ok((chapters, blocks_res, start_offset)) = data else {
            PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
            reader_loading_sig().set(ReaderLoadingState(false));
            return;
        };
        let idx = chapters
            .iter()
            .position(|c| c.path == chapter_path)
            .unwrap_or(0);

        match blocks_res {
            Ok(blocks) => {
                let start_at_end = start_pos == NovelStartPos::End && !blocks.is_empty();
                PENDING_NOVEL_START_AT_END.store(start_at_end, Ordering::Release);
                for b in &blocks {
                    if let NovelBlock::Illustration { src, .. } = b {
                        request_reader_image(src);
                    }
                }
                batch(|| {
                    reader_chapters_sig().set(ReaderChaptersState(chapters));
                    reader_chapter_idx_sig().set(ReaderChapterIdxState(idx));
                    novel_blocks_sig().set(NovelBlocksState(blocks));
                    novel_char_offset_sig().set(NovelCharOffsetState(start_offset));
                    reader_page_sig().set(ReaderPageState(start_offset));
                    novel_error_sig().set(NovelErrorState(None));
                    reader_loading_sig().set(ReaderLoadingState(false));
                });
                if !start_at_end {
                    reader_flush_progress();
                }
            }
            Err(err) => {
                PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
                batch(|| {
                    reader_chapters_sig().set(ReaderChaptersState(chapters));
                    reader_chapter_idx_sig().set(ReaderChapterIdxState(idx));
                    novel_blocks_sig().set(NovelBlocksState(Vec::new()));
                    novel_char_offset_sig().set(NovelCharOffsetState(0));
                    reader_page_sig().set(ReaderPageState(0));
                    novel_error_sig().set(NovelErrorState(Some(err)));
                    reader_loading_sig().set(ReaderLoadingState(false));
                });
            }
        }
    });
}
