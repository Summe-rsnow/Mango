//! App settings, locale, theme, accent color, root directories, and update checks.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::Ordering;

use bento::motion::MotionPreference;
use bento::shell::ThemeMode;
use bento::updater::UpdateStatus;
use bento::{AppMeta, BentoLocale, set_bento_locale};
use mochi::ReaderOrientationLock;
use nsh_core::prelude::*;

use crate::db::models::{AppSettings, CloseBehavior, FitMode, PageLayout, ReadingMode};
use crate::db::operations;
use crate::i18n::{self, Locale};

use super::library::scan_library;
use super::state::*;
use super::{navigate, notices};

pub fn settings() -> AppSettings {
    settings_sig().get().0
}

pub fn locale() -> Locale {
    locale_sig().get().0
}

pub fn set_locale(next: Locale) {
    locale_sig().set(LocaleState(next));
    set_bento_locale(BentoLocale::from_code(next.as_code()));
    update_settings_and_persist(|s| s.language = next.as_code().to_owned());
}

pub fn toggle_locale() {
    let next = i18n::toggle_locale(locale_sig().get_untracked().0);
    set_locale(next);
}

pub fn theme_mode() -> ThemeMode {
    settings_sig().get().0.theme
}

pub fn set_theme_mode(mode: ThemeMode) {
    mode.apply();
    update_settings_and_persist(|s| s.theme = mode);
}

pub fn accent_color() -> String {
    settings_sig().get().0.accent_color
}

pub fn set_accent_color(accent: String) {
    let trimmed = accent.trim();
    if trimmed.is_empty() {
        return;
    }
    let resolved = if trimmed.eq_ignore_ascii_case("default") {
        "default".to_owned()
    } else if trimmed.eq_ignore_ascii_case("system") {
        "system".to_owned()
    } else if bento::theme_accent::resolve_accent_hex(trimmed).is_some() {
        trimmed.to_owned()
    } else {
        return;
    };
    update_settings_and_persist(|s| s.accent_color = resolved.clone());
    let _ = bento::theme_accent::apply_accent_theme(crate::MANGO_THEME_JSON, &resolved);
}

pub fn reader_show_status_bar() -> bool {
    settings_sig().get().0.reader_show_status_bar
}

pub fn set_reader_show_status_bar(visible: bool) {
    update_settings_and_persist(|s| s.reader_show_status_bar = visible);
}

pub fn manga_scroll_gap() -> bool {
    settings_sig().get().0.manga_scroll_gap
}

pub fn set_manga_scroll_gap(enabled: bool) {
    update_settings_and_persist(|s| s.manga_scroll_gap = enabled);
}

pub fn close_behavior() -> CloseBehavior {
    settings_sig().get().0.close_behavior
}

pub fn close_behavior_untracked() -> CloseBehavior {
    settings_sig().get_untracked().0.close_behavior
}

pub fn set_close_behavior(behavior: CloseBehavior) {
    update_settings_and_persist(|s| s.close_behavior = behavior);
}

pub fn set_reading_mode(mode: ReadingMode) {
    update_settings_and_persist(|s| s.reading_mode = mode);
}

pub fn set_page_layout(layout: PageLayout) {
    update_settings_and_persist(|s| s.layout = layout);
}

pub fn set_fit_mode(fit_mode: FitMode) {
    update_settings_and_persist(|s| s.fit_mode = fit_mode);
}

pub fn set_rtl(rtl: bool) {
    update_settings_and_persist(|s| s.rtl = rtl);
}

pub fn set_auto_read_single(enabled: bool) {
    update_settings_and_persist(|s| s.auto_read_single = enabled);
}

pub fn motion_preference() -> MotionPreference {
    settings_sig().get().0.motion_preference
}

pub fn set_motion_preference(pref: MotionPreference) {
    update_settings_and_persist(|s| s.motion_preference = pref);
    bento::motion::set_motion_preference(pref);
}

pub fn card_size() -> bento::responsive::CardSize {
    settings_sig().get().0.card_size
}

pub fn set_card_size(size: bento::responsive::CardSize) {
    update_settings_and_persist(|s| s.card_size = size);
}

pub fn haptics_enabled() -> bool {
    settings_sig().get().0.haptics_enabled
}

pub fn set_haptics_enabled(enabled: bool) {
    update_settings_and_persist(|s| s.haptics_enabled = enabled);
    bento::motion::set_haptics_enabled(enabled);
}

pub fn reader_orientation_lock() -> ReaderOrientationLock {
    settings_sig().get().0.reader_orientation_lock
}

pub fn set_reader_orientation_lock(lock: ReaderOrientationLock) {
    update_settings_and_persist(|s| s.reader_orientation_lock = lock);
}

pub fn add_root_dir(dir: String) {
    let trimmed = dir.trim().to_owned();
    if trimmed.is_empty() {
        return;
    }
    let loc = locale_sig().get_untracked().0;
    let check_dir = trimmed.clone();
    spawn_root(async move {
        let validation = blocking(move || {
            let path = Path::new(&check_dir);
            if !path.is_dir() {
                return Err(None);
            }
            if let Err(err) = std::fs::read_dir(path) {
                return Err(Some(err.to_string()));
            }
            Ok(())
        })
        .await;
        match validation {
            Ok(Ok(())) => {}
            Ok(Err(None)) => {
                notices().notify_bad(i18n::tf(loc, "NoticeDirInvalid", &[("path", &trimmed)]));
                return;
            }
            Ok(Err(Some(err_s))) => {
                notices().notify_bad(i18n::tf(
                    loc,
                    "NoticeDirUnreadable",
                    &[("path", &trimmed), ("err", &err_s)],
                ));
                return;
            }
            Err(join_err) => {
                let err_s = join_err.to_string();
                notices().notify_bad(i18n::tf(
                    loc,
                    "NoticeDirUnreadable",
                    &[("path", &trimmed), ("err", &err_s)],
                ));
                return;
            }
        }
        let mut added = false;
        update_settings_and_persist(|s| {
            if !s.comic_root_dirs.contains(&trimmed) {
                s.comic_root_dirs.push(trimmed);
                added = true;
            }
        });
        if added {
            notices().notify_ok(i18n::t(loc, "NoticeDirAdded"));
            scan_library();
        }
    });
}

pub fn confirm_remove_dir_target() -> Option<String> {
    confirm_remove_dir_sig().get().0
}

pub fn request_remove_root_dir(dir: String) {
    confirm_remove_dir_sig().set(ConfirmRemoveDirState(Some(dir)));
}

pub fn cancel_remove_root_dir() {
    confirm_remove_dir_sig().set(ConfirmRemoveDirState(None));
}

pub fn confirm_remove_root_dir() {
    let target = confirm_remove_dir_sig().get_untracked().0;
    confirm_remove_dir_sig().set(ConfirmRemoveDirState(None));
    if let Some(dir) = target {
        remove_root_dir(&dir);
    }
}

pub fn remove_root_dir(dir: &str) {
    let mut removed = false;
    let mut remaining_dirs: Vec<String> = Vec::new();
    update_settings_and_persist(|s| {
        let before = s.comic_root_dirs.len();
        s.comic_root_dirs.retain(|d| d != dir);
        removed = s.comic_root_dirs.len() != before;
        remaining_dirs = s.comic_root_dirs.clone();
    });
    if !removed {
        return;
    }

    let loc = locale_sig().get_untracked().0;
    let Some(db_arc) = current_db() else {
        notices().notify_info(i18n::t(loc, "NoticeDirRemoved"));
        return;
    };

    let active_series = match route_sig().get_untracked().0 {
        Route::Detail(p) => Some(p),
        Route::Reader { series_path, .. } | Route::NovelReader { series_path, .. } => {
            Some(series_path)
        }
        _ => None,
    };
    let detail_path = current_detail_path_untracked();
    let dir_owned = dir.to_owned();

    // Prevent any stale debounced save from re-inserting progress for the removed root.
    if let Some(ref p) = active_series {
        drop_queued_progress_for_series(p);
    }

    spawn_root(async move {
        let res = blocking(move || {
            flush_pending_db_writes_on_bg(&db_arc);
            let removed_norm = operations::normalize_path_for_prefix(&dir_owned);
            let remaining_norm: Vec<String> = remaining_dirs
                .iter()
                .map(|d| d.trim())
                .filter(|d| !d.is_empty())
                .map(operations::normalize_path_for_prefix)
                .collect();
            let active_removed = active_series.as_deref().is_some_and(|p| {
                !operations::is_under_any_root(p, &remaining_norm)
                    || operations::is_under_any_root(p, &[removed_norm])
            });
            let db_guard = db_arc.lock();
            let _ = operations::prune_series_outside_roots(&db_guard, &remaining_dirs);
            let snapshot = load_snapshot_from_db(&db_guard, detail_path);
            (snapshot, active_removed)
        })
        .await;

        if let Ok((snapshot, active_removed)) = res {
            apply_snapshot(snapshot);
            let valid_paths: HashSet<String> = all_series_sig()
                .with_untracked(|list| list.0.iter().map(|s| s.path.clone()).collect());
            selected_paths_sig().update(|sel| sel.0.retain(|p| valid_paths.contains(p)));
            let current_active = match route_sig().get_untracked().0 {
                Route::Detail(p) => Some(p),
                Route::Reader { series_path, .. } | Route::NovelReader { series_path, .. } => {
                    Some(series_path)
                }
                _ => None,
            };
            if let Some(p) = current_active
                && (active_removed || !valid_paths.contains(&p))
            {
                // Clear reader session and cancel pending save BEFORE `navigate(Route::Library)`
                // so `navigate()` never calls `reader_flush_progress()` for the deleted series.
                super::reader::cancel_debounced_progress_save();
                drop_queued_progress_for_series(&p);
                PENDING_NOVEL_START_AT_END.store(false, Ordering::Release);
                batch(|| {
                    reader_series_sig().set(ReaderSeriesState(String::new()));
                    reader_chapter_sig().set(ReaderChapterState(String::new()));
                    detail_sig().set(DetailState(None));
                    detail_progress_sig().set(DetailProgressState(None));
                });
                navigate(Route::Library);
            }
        }
        notices().notify_info(i18n::t(loc, "NoticeDirRemoved"));
    });
}

pub fn about_open() -> bool {
    about_open_sig().get().0
}

pub fn set_about_open(open: bool) {
    about_open_sig().set(AboutOpenState(open));
}

pub fn update_status() -> UpdateStatus {
    update_status_sig().get()
}

pub fn check_for_updates(meta: AppMeta) {
    // Mango intentionally omits Bento's online HTTP updater feature; open Releases page & mark current version.
    std::mem::drop(open_url(meta.github_releases_url()));
    root_owner().run(|| {
        update_status_sig().set(UpdateStatus::UpToDate {
            latest: crate::APP_VERSION.to_owned(),
        });
    });
}
