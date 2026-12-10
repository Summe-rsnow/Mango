//! Centralized reactive store for Mango.
//!
//! All `Signal`s are strictly private to this module (zero `pub Signal`).
//! Views and dialogs read state through tracked getter functions and mutate
//! state exclusively through command functions exported here.

mod detail;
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

use bento::shell::NoticeCenter;
use bento::{set_bento_locale, BentoLocale};
use nsh_core::prelude::*;
use parking_lot::Mutex;

use crate::db::{self, operations};
use crate::i18n::Locale;

use state::*;

pub use detail::{
    close_cover_picker, close_quick_edit, cover_candidate_src, cover_candidates, cover_picker_open,
    cover_picker_target_path, detail, detail_edit_mode, detail_progress, open_cover_picker,
    open_quick_edit, pick_cover, quick_edit_draft, quick_edit_open, save_quick_edit,
    set_detail_edit_mode, set_quick_edit_author, set_quick_edit_language, set_quick_edit_name,
    set_quick_edit_summary, set_quick_edit_tags, set_quick_edit_type, set_series_cover,
    toggle_detail_edit_mode, update_series_meta,
};
pub use library::{
    all_series, batch_set_status, batch_toggle_favorite, clear_selection, exit_select_mode,
    filter_and_sort_series, filtered_series, favorites_count, import_book_files, is_scanning,
    is_selected, last_read_summary, refresh_series, scan_library, search_query, select_mode,
    selected_count, selected_paths, set_search_query, set_series_status, set_status_filter,
    sort_asc, sort_key, status_filter, toggle_favorite, toggle_select_mode, toggle_selected,
    toggle_sort, total_series_count,
};
pub use mobile::{
    active_action_sheet, close_action_sheet, handle_mobile_back, mobile_bottom_bar_visible,
    open_action_sheet, set_mobile_bottom_bar_visible, set_mobile_scroll_offset,
};
pub use novel::{
    novel_blocks, novel_char_offset, novel_error, novel_next_chapter, novel_prev_chapter,
    novel_prev_chapter_at_end, open_novel_reader, set_novel_char_offset, set_novel_columns,
    set_novel_convert_sc, set_novel_font_size, set_novel_line_height_pct, set_novel_padding,
    set_novel_page_mode, set_novel_paragraph_spacing, set_novel_theme,
    set_novel_vertical_padding, switch_novel_chapter,
};
pub use reader::{
    clamp_zoom, close_reader_popovers, compute_display_page, compute_total_pages, open_reader,
    reader_chapter_index, reader_chapter_path, reader_chapter_picker_open, reader_chapters,
    reader_current_chapter_name, reader_display_page, reader_fit_mode, reader_flush_progress,
    reader_go_to_chapter, reader_has_next_chapter, reader_has_prev_chapter, reader_hud_visible,
    reader_image_count, reader_image_src, reader_images, reader_is_double, reader_is_scroll,
    reader_jump_to_page_str, reader_layout, reader_loading, reader_mode, reader_next_chapter,
    reader_next_page, reader_page, reader_page_jump_draft, reader_page_jump_open, reader_pan,
    reader_pan_by, reader_prev_chapter, reader_prev_chapter_at_end, reader_prev_page,
    reader_quick_settings_open, reader_reset_zoom, reader_rtl, reader_series_path,
    reader_set_fit_mode, reader_set_layout, reader_set_mode, reader_set_page, reader_set_pan,
    reader_set_zoom, reader_toggle_rtl, reader_total_pages, reader_zoom, reader_zoom_by,
    resolve_jump_page_index, save_reader_page_image, set_reader_chapter_picker_open,
    set_reader_hud_visible, set_reader_page_jump_draft, set_reader_page_jump_open,
    set_reader_quick_settings_open, toggle_reader_chapter_picker, toggle_reader_hud,
    toggle_reader_quick_settings,
};
pub use settings::{
    about_open, accent_color, add_root_dir, check_for_updates, close_behavior,
    close_behavior_untracked, locale, manga_scroll_gap, reader_show_status_bar, remove_root_dir,
    set_about_open, set_accent_color, set_auto_read_single, set_close_behavior, set_fit_mode,
    set_locale, set_manga_scroll_gap, set_page_layout, set_reader_show_status_bar,
    set_reading_mode, set_rtl, set_theme_mode, settings, theme_mode, toggle_locale,
    update_status,
};
pub use state::{
    image_src_for, request_image, ContinueReadingInfo, EditDraft, LibraryFilter,
    MobileActionSheetPayload, Route,
};

/// Initializes the store with a database at `db_path` (or the default `%LOCALAPPDATA%\Mango\mango.redb`).
pub fn init_with_db_path(db_path: Option<PathBuf>) {
    let capture_owner = Owner::current();
    root_owner_sig().set(RootOwnerState(Some(capture_owner)));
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
            if !loaded_settings.accent_color.is_empty()
                && !loaded_settings.accent_color.eq_ignore_ascii_case("default")
            {
                let _ = bento::theme_accent::apply_accent_theme(
                    crate::MANGO_THEME_JSON,
                    &loaded_settings.accent_color,
                );
            }
            let guard = arc.lock();
            reload_from_db_handle(&guard);
        }
        Err(err) => {
            log::error!("Failed to initialize Mango database: {err}");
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

pub fn navigate(next: Route) {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    if matches!(next, Route::Library | Route::Favorites) {
        last_collection_sig().set(LastCollectionRoute(next.clone()));
    }
    if route_sig().get_untracked().0.is_reader() && !next.is_reader() {
        reader_flush_progress();
    }
    route_sig().set(ActiveRoute(next));
}

pub fn open_detail(series_path: String) {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    detail_edit_mode_sig().set(DetailEditModeState(false));
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let detail = operations::get_series(&db_guard, &series_path).map(to_detail);
        let prog = operations::get_reading_progress(&db_guard, &series_path)
            .ok()
            .flatten();
        batch(|| {
            detail_sig().set(DetailState(detail));
            detail_progress_sig().set(DetailProgressState(prog));
        });
    }
    navigate(Route::Detail(series_path));
}

/// Opens a series: jumps straight to Reader when `auto_read_single` is enabled and there is 1 chapter.
pub fn open_series(series_path: String) {
    let auto_single = settings_sig().get_untracked().0.auto_read_single;
    if auto_single && let Some(db_arc) = current_db() {
        let maybe_chapter = {
            let db_guard = db_arc.lock();
            operations::get_series(&db_guard, &series_path).and_then(|rec| {
                if rec.chapters.len() == 1 {
                    Some(rec.chapters[0].path.clone())
                } else {
                    None
                }
            })
        };
        if let Some(ch_path) = maybe_chapter {
            open_reader(series_path, ch_path);
            return;
        }
    }
    open_detail(series_path);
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
    let prev = last_collection_sig().get_untracked().0;
    let target = match prev {
        Route::Favorites => Route::Favorites,
        _ => Route::Library,
    };
    navigate(target);
}

pub fn go_back_from_reader() {
    set_mobile_bottom_bar_visible(true);
    close_action_sheet();
    reader_flush_progress();
    let sr_path = reader_series_sig().get_untracked().0;
    if sr_path.is_empty() {
        navigate(Route::Library);
    } else {
        open_detail(sr_path);
    }
}

/// Dismisses the topmost modal or reader popover (for Escape key).
pub fn dismiss_top_overlay() -> bool {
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
    if close_reader_popovers() {
        return true;
    }
    false
}
