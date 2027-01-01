//! Centralized reactive store for Mango.
//!
//! All `Signal`s are strictly private to this module (zero `pub Signal`).
//! Views and dialogs read state through tracked getter functions and mutate
//! state exclusively through command functions exported here.

mod detail;
mod keymap;
mod library;
mod mobile;
mod novel;
mod reader;
mod settings;
mod state;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::SyncMutex as Mutex;
use bento::shell::NoticeCenter;
use bento::{BentoLocale, set_bento_locale};
use nsh_core::prelude::*;

use crate::db::{self, operations};
use crate::i18n::Locale;

use state::*;

pub use detail::{
    card_shared_element_key, close_cover_picker, close_quick_edit, collection_scope_name,
    cover_candidate_src, cover_candidates, cover_picker_open, cover_picker_target_path, detail,
    detail_edit_mode, detail_progress, detail_shared_element_key, detail_transition_kind,
    detail_transition_telemetry, is_grid_card_visible, is_shared_cover_lifted, open_cover_picker,
    open_quick_edit, pick_cover, quick_edit_draft, quick_edit_open, save_quick_edit,
    set_detail_edit_mode, set_grid_viewport_metrics, set_quick_edit_author,
    set_quick_edit_language, set_quick_edit_name, set_quick_edit_summary, set_quick_edit_tags,
    set_quick_edit_type, set_series_cover, shared_cover_key, toggle_detail_edit_mode,
    update_series_meta,
};
pub use keymap::{
    KEYMAP_STORAGE_KEY, build_mango_keymap_registry, desktop_keymap, desktop_keymap_label,
    is_keymap_recording, persist_desktop_keymap, reset_all_desktop_shortcuts, set_keymap_recording,
};
pub use library::{
    all_series, batch_set_status, batch_toggle_favorite, clear_selection, exit_select_mode,
    favorites_count, filter_and_sort_series, filtered_series, import_book_files,
    import_picked_dirs, is_scanning, is_selected, last_read_summary, refresh_series, scan_library,
    search_query, select_mode, selected_count, selected_paths, series_cover_path, set_search_query,
    set_series_status, set_status_filter, sort_asc, sort_key, status_filter, toggle_favorite,
    toggle_select_mode, toggle_selected, toggle_sort, total_series_count,
};
pub use mobile::{
    active_action_sheet, close_action_sheet, detail_menu_sheet_open, filter_sheet_open,
    handle_mobile_back, mobile_bottom_bar_visible, open_action_sheet, set_detail_menu_sheet_open,
    set_filter_sheet_open, set_mobile_bottom_bar_visible, set_mobile_scroll_offset,
};
pub use novel::{
    novel_blocks, novel_char_offset, novel_char_offset_for_host, novel_error, novel_next_chapter,
    novel_prev_chapter, novel_prev_chapter_at_end, novel_step_page, open_novel_reader,
    set_novel_char_offset, set_novel_columns, set_novel_convert_sc, set_novel_flip_handler,
    set_novel_font_size, set_novel_line_height_pct, set_novel_padding, set_novel_page_mode,
    set_novel_paragraph_spacing, set_novel_theme, set_novel_vertical_padding, switch_novel_chapter,
};
pub use reader::{
    ReaderHookStats, clamp_zoom, close_reader_popovers, compute_display_page, compute_total_pages,
    open_reader, reader_chapter_index, reader_chapter_path, reader_chapter_picker_open,
    reader_chapters, reader_current_chapter_name, reader_display_page, reader_fit_mode,
    reader_flush_progress, reader_go_to_chapter, reader_has_next_chapter, reader_has_prev_chapter,
    reader_hook_stats, reader_hud_visible, reader_image_count, reader_image_hooks,
    reader_image_src, reader_images, reader_is_double, reader_is_scroll, reader_jump_to_page_str,
    reader_layout, reader_loading, reader_mode, reader_next_chapter, reader_next_page, reader_page,
    reader_page_jump_draft, reader_page_jump_open, reader_pan, reader_pan_by, reader_prev_chapter,
    reader_prev_chapter_at_end, reader_prev_page, reader_quick_settings_open, reader_reset_zoom,
    reader_rtl, reader_series_path, reader_set_fit_mode, reader_set_layout, reader_set_mode,
    reader_set_page, reader_set_pan, reader_set_zoom, reader_toggle_rtl, reader_total_pages,
    reader_zoom, reader_zoom_by, resolve_jump_page_index, save_reader_page_image,
    set_reader_chapter_picker_open, set_reader_hud_visible, set_reader_page_jump_draft,
    set_reader_page_jump_open, set_reader_quick_settings_open, toggle_reader_chapter_picker,
    toggle_reader_hud, toggle_reader_quick_settings,
};
pub use settings::{
    about_open, accent_color, add_root_dir, cancel_remove_root_dir, card_size, check_for_updates,
    close_behavior, close_behavior_untracked, confirm_remove_dir_target, confirm_remove_root_dir,
    haptics_enabled, locale, manga_scroll_gap, motion_preference, reader_orientation_lock,
    reader_show_status_bar, remove_root_dir, request_remove_root_dir, set_about_open,
    set_accent_color, set_auto_read_single, set_card_size, set_close_behavior, set_fit_mode,
    set_haptics_enabled, set_locale, set_manga_scroll_gap, set_motion_preference, set_page_layout,
    set_reader_orientation_lock, set_reader_show_status_bar, set_reading_mode, set_rtl,
    set_theme_mode, settings, theme_mode, toggle_locale, update_status,
};
pub use state::{
    ContinueReadingInfo, DetailTransitionFallback, DetailTransitionKind, DetailTransitionTelemetry,
    DetailTrigger, EditDraft, GridViewportMetrics, LibraryFilter, MobileActionSheetPayload, Route,
    clear_image_failed, has_cached_image, image_src_for, is_image_failed, mark_image_failed,
    request_image, request_reader_image,
};

/// Initializes the store with a database at `db_path` (or the default `%LOCALAPPDATA%\Mango\mango.redb`).
pub fn init_with_db_path(db_path: Option<PathBuf>) {
    let capture_owner = Owner::current();
    root_owner_sig().set(RootOwnerState(Some(capture_owner)));
    cleanup(flush_pending_db_writes);
    FAILED_IMAGES.lock().clear();
    IMAGE_LRU.lock().clear();
    READER_VISIBLE_PATHS.lock().clear();
    PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
    *LAST_GATE_CHAPTER.lock() = (String::new(), String::new());
    READER_PREFETCH_PAUSED.store(false, Ordering::Release);
    HOOK_CHAPTER_CHANGES.store(0, Ordering::Release);
    HOOK_STALE_CANCELS.store(0, Ordering::Release);
    HOOK_PRIORITIZE_CALLS.store(0, Ordering::Release);
    HOOK_PREFETCH_PAUSE_EVENTS.store(0, Ordering::Release);
    HOOK_BACKGROUND_TRIMS.store(0, Ordering::Release);
    HOOK_LAST_PRIORITIZED.lock().clear();
    *LAST_DETAIL_TELEMETRY.lock() = DetailTransitionTelemetry::default();
    detail_transition_sig().set(DetailTransitionState::default());
    library_grid_metrics_sig().set(LibraryGridMetricsState::default());
    favorites_grid_metrics_sig().set(FavoritesGridMetricsState::default());
    {
        let mut q = DB_WRITES.0.lock();
        q.settings = None;
        q.series_ops.clear();
        q.progress.clear();
    }
    let opened = match db_path {
        Some(p) => db::open_at(&p),
        None => db::open_default(),
    };
    match opened {
        Ok(database) => {
            let loaded_settings = operations::get_settings(&database).unwrap_or_default();
            let loc = Locale::from_code(&loaded_settings.language);
            let arc = Arc::new(Mutex::new(database));
            batch(|| {
                db_sig().set(DbHandle(Some(Arc::clone(&arc))));
                settings_sig().set(SettingsState(loaded_settings.clone()));
                locale_sig().set(LocaleState(loc));
                set_bento_locale(BentoLocale::from_code(loc.as_code()));
                last_collection_sig().set(LastCollectionRoute(Route::Library));
            });
            loaded_settings.theme.apply();
            bento::motion::set_motion_preference(loaded_settings.motion_preference);
            bento::motion::set_haptics_enabled(loaded_settings.haptics_enabled);
            if !loaded_settings.accent_color.is_empty() {
                let _ = bento::theme_accent::apply_accent_theme(
                    crate::MANGO_THEME_JSON,
                    &loaded_settings.accent_color,
                );
            }
            let guard = arc.lock();
            keymap::load_persisted_keymap(Some(&guard));
            reload_from_db_handle(&guard);
        }
        Err(err) => {
            log::error!("Failed to initialize Mango database: {err}");
            keymap::load_persisted_keymap(None);
            notices().notify_bad(err);
        }
    }
}

/// Standard desktop startup initialization: opens default DB and scans configured directories.
pub fn load() {
    init_with_db_path(None);
    if !settings_sig().get_untracked().0.comic_root_dirs.is_empty() {
        scan_library();
    }
}

/// Global floating toast notice controller.
pub fn notices() -> NoticeCenter {
    NoticeCenter::global()
}

pub fn route() -> Route {
    route_sig().get().0
}

pub fn search_focus_seq() -> u64 {
    search_focus_seq_sig().get().0
}

pub fn request_search_focus() {
    if !matches!(route_sig().get_untracked().0, Route::Library) {
        navigate(Route::Library);
    }
    search_focus_seq_sig().update(|s| s.0 = s.0.wrapping_add(1));
}

pub fn navigate(next: Route) {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    keymap::set_keymap_recording(false);
    if matches!(next, Route::Library | Route::Favorites) {
        last_collection_sig().set(LastCollectionRoute(next.clone()));
    }
    if route_sig().get_untracked().0.is_reader() && !next.is_reader() {
        reader_flush_progress();
    }
    route_sig().set(ActiveRoute(next));
}

pub fn open_detail(series_path: String) {
    open_detail_with_trigger(series_path, DetailTrigger::NonGrid);
}

pub fn open_detail_from_grid(is_favorites: bool, series_path: String, index: usize) {
    open_detail_with_trigger(
        series_path,
        DetailTrigger::GridCard {
            is_favorites,
            index,
        },
    );
}

fn open_detail_with_trigger(series_path: String, trigger: DetailTrigger) {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    detail_edit_mode_sig().set(DetailEditModeState(false));
    let cover_path = all_series_sig().with_untracked(|s| {
        s.0.iter()
            .find(|x| x.path == series_path)
            .and_then(|x| x.cover_path.clone())
    });
    batch(|| {
        detail_sig().set(DetailState(None));
        detail_progress_sig().set(DetailProgressState(None));
    });
    detail::plan_and_begin_detail_transition(&series_path, cover_path.as_deref(), trigger);
    navigate(Route::Detail(series_path.clone()));
    if let Some(db_arc) = current_db() {
        let req_path = series_path.clone();
        spawn_root(async move {
            let loaded = blocking(move || {
                flush_pending_db_writes_on_bg(&db_arc);
                let (rec, prog) = {
                    let db_guard = db_arc.lock();
                    (
                        operations::get_series(&db_guard, &req_path),
                        operations::get_reading_progress(&db_guard, &req_path)
                            .ok()
                            .flatten(),
                    )
                };
                // Run any fallback folder/ZIP scan outside `db_arc.lock()`.
                let detail = rec.map(to_detail);
                (detail, prog)
            })
            .await;
            if let Ok((detail, prog)) = loaded
                && matches!(route_sig().get_untracked().0, Route::Detail(ref p) if p == &series_path)
            {
                batch(|| {
                    detail_sig().set(DetailState(detail));
                    detail_progress_sig().set(DetailProgressState(prog));
                });
            }
        });
    }
}

/// Opens a series: jumps straight to Reader when `auto_read_single` is enabled and there is 1 chapter.
pub fn open_series(series_path: String) {
    open_series_with_trigger(series_path, DetailTrigger::NonGrid);
}

/// Opens a series from a virtualized Library/Favorites grid card (`X` shared-element eligible).
pub fn open_series_from_grid(is_favorites: bool, series_path: String, index: usize) {
    open_series_with_trigger(
        series_path,
        DetailTrigger::GridCard {
            is_favorites,
            index,
        },
    );
}

fn open_series_with_trigger(series_path: String, trigger: DetailTrigger) {
    let auto_single = settings_sig().get_untracked().0.auto_read_single;
    if auto_single {
        let single_chapter_known = all_series_sig().with_untracked(|s| {
            s.0.iter()
                .find(|x| x.path == series_path)
                .is_some_and(|x| x.chapter_count == 1)
        });
        if single_chapter_known && let Some(db_arc) = current_db() {
            let sr_path = series_path.clone();
            spawn_root(async move {
                let maybe_chapter = blocking(move || {
                    let db_guard = db_arc.lock();
                    operations::get_series(&db_guard, &sr_path).and_then(|rec| {
                        if rec.chapters.len() == 1 {
                            Some(rec.chapters[0].path.clone())
                        } else {
                            None
                        }
                    })
                })
                .await
                .ok()
                .flatten();
                if let Some(ch_path) = maybe_chapter {
                    open_reader(series_path, ch_path);
                } else {
                    open_detail_with_trigger(series_path, trigger);
                }
            });
            return;
        }
    }
    open_detail_with_trigger(series_path, trigger);
}

pub fn active_tab_route() -> Route {
    match route_sig().get().0 {
        Route::Detail(_) | Route::Reader { .. } | Route::NovelReader { .. } => {
            last_collection_sig().get().0
        }
        other => other,
    }
}

pub fn go_back_from_detail() {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    detail_menu_sheet_open_sig().set(DetailMenuSheetOpenState(false));
    let prev = last_collection_sig().get_untracked().0;
    let target_is_favorites = matches!(prev, Route::Favorites);
    detail::plan_back_from_detail_transition(target_is_favorites);
    let target = if target_is_favorites {
        Route::Favorites
    } else {
        Route::Library
    };
    navigate(target);
}

#[doc(hidden)]
pub fn push_test_series_summary(summary: crate::db::models::SeriesSummary) {
    all_series_sig().update(|s| s.0.push(summary));
}

pub fn go_back_from_reader() {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    reader::cancel_debounced_progress_save();
    reader_flush_progress();
    PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
    let sr_path = reader_series_sig().get_untracked().0;
    batch(|| {
        reader_series_sig().set(ReaderSeriesState(String::new()));
        reader_chapter_sig().set(ReaderChapterState(String::new()));
    });
    if sr_path.is_empty() {
        navigate(Route::Library);
    } else {
        open_detail(sr_path);
    }
}

/// Dismisses the topmost modal or reader popover (for Escape key).
pub fn dismiss_top_overlay() -> bool {
    if confirm_remove_dir_sig().get_untracked().0.is_some() {
        confirm_remove_dir_sig().set(ConfirmRemoveDirState(None));
        return true;
    }
    if filter_sheet_open_sig().get_untracked().0 {
        filter_sheet_open_sig().set(FilterSheetOpenState(false));
        return true;
    }
    if detail_menu_sheet_open_sig().get_untracked().0 {
        detail_menu_sheet_open_sig().set(DetailMenuSheetOpenState(false));
        return true;
    }
    if cover_picker_open_sig().get_untracked().0 {
        close_cover_picker();
        return true;
    }
    if quick_edit_open_sig().get_untracked().0 {
        close_quick_edit();
        return true;
    }
    if about_open_sig().get_untracked().0 {
        set_about_open(false);
        return true;
    }
    close_reader_popovers()
}
