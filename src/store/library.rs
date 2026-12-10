//! Library scanning, filtering, sorting, and batch selection commands.

use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesSummary, SortKey};
use crate::db::operations;
use crate::i18n;
use crate::scanner;

use super::notices;
use super::state::*;

fn status_rank(status: ReadingStatus) -> u8 {
    match status {
        ReadingStatus::WantToRead => 0,
        ReadingStatus::OnHold => 1,
        ReadingStatus::Completed => 2,
        ReadingStatus::None => 3,
    }
}

/// Pure filter/search/sort helper used by [`filtered_series`] and unit tests.
pub fn filter_and_sort_series(
    items: &[SeriesSummary],
    favorites_only: bool,
    filter: LibraryFilter,
    query: &str,
    sort_key: SortKey,
    sort_asc: bool,
) -> Vec<SeriesSummary> {
    let q = query.trim().to_lowercase();
    let mut list: Vec<SeriesSummary> = items
        .iter()
        .filter(|s| !favorites_only || s.is_favorite)
        .filter(|s| match filter {
            LibraryFilter::All => true,
            LibraryFilter::Comics => s.media_kind == MediaKind::Comic,
            LibraryFilter::Novels => s.media_kind == MediaKind::Novel,
            LibraryFilter::WantToRead => s.status == ReadingStatus::WantToRead,
            LibraryFilter::Completed => s.status == ReadingStatus::Completed,
            LibraryFilter::OnHold => s.status == ReadingStatus::OnHold,
            LibraryFilter::Favorites => s.is_favorite,
        })
        .filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q))
        .cloned()
        .collect();

    list.sort_by(|a, b| {
        let ord = match sort_key {
            SortKey::Name => {
                let na = a.name.to_lowercase();
                let nb = b.name.to_lowercase();
                scanner::natural_cmp(&na, &nb)
            }
            SortKey::Status => status_rank(a.status)
                .cmp(&status_rank(b.status))
                .then_with(|| {
                    let na = a.name.to_lowercase();
                    let nb = b.name.to_lowercase();
                    scanner::natural_cmp(&na, &nb)
                }),
        };
        if sort_asc { ord } else { ord.reverse() }
    });
    list
}

pub fn all_series() -> Vec<SeriesSummary> {
    all_series_sig().get().0
}

pub fn filtered_series(favorites_only: bool) -> Vec<SeriesSummary> {
    let items = all_series_sig().get().0;
    let filter = filter_sig().get().0;
    let query = search_query_sig().get().0;
    let st = settings_sig().get().0;
    filter_and_sort_series(&items, favorites_only, filter, &query, st.sort_key, st.sort_asc)
}

pub fn total_series_count() -> usize {
    all_series_sig().with(|s| s.0.len())
}

pub fn favorites_count() -> usize {
    all_series_sig().with(|s| s.0.iter().filter(|x| x.is_favorite).count())
}

pub fn is_scanning() -> bool {
    scanning_sig().get().0
}

pub fn scan_library() {
    if scanning_sig().get_untracked().0 {
        return;
    }
    let Some(db_arc) = current_db() else {
        return;
    };
    let dirs = settings_sig().get_untracked().0.comic_root_dirs;
    let loc = locale_sig().get_untracked().0;
    scanning_sig().set(ScanningState(true));

    spawn_root(async move {
        let outcome = blocking(move || -> Result<crate::db::models::ScanResult, String> {
            let scanned = scanner::scan_library(&dirs);
            let db_guard = db_arc.lock();
            let res = scanner::merge_into_db(&db_guard, scanned)?;
            let _ = operations::prune_missing(&db_guard);
            Ok(res)
        })
        .await;

        scanning_sig().set(ScanningState(false));
        match outcome {
            Ok(Ok(res)) => {
                refresh_series();
                notices().notify_ok(i18n::scan_complete_msg(loc, res.added, res.total_series));
            }
            Ok(Err(err)) => {
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
            Err(err) => {
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
        }
    });
}

pub fn refresh_series() {
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    reload_from_db_handle(&db_guard);
}

pub fn search_query() -> String {
    search_query_sig().get().0
}

pub fn set_search_query(query: impl Into<String>) {
    search_query_sig().set(SearchQueryState(query.into()));
}

pub fn status_filter() -> LibraryFilter {
    filter_sig().get().0
}

pub fn set_status_filter(filter: LibraryFilter) {
    filter_sig().set(FilterState(filter));
}

pub fn sort_key() -> SortKey {
    settings_sig().get().0.sort_key
}

pub fn sort_asc() -> bool {
    settings_sig().get().0.sort_asc
}

pub fn toggle_sort(key: SortKey) {
    update_settings_and_persist(|s| {
        if s.sort_key == key {
            s.sort_asc = !s.sort_asc;
        } else {
            s.sort_key = key;
            s.sort_asc = true;
        }
    });
}

pub fn select_mode() -> bool {
    select_mode_sig().get().0
}

pub fn toggle_select_mode() {
    let next = !select_mode_sig().get_untracked().0;
    batch(|| {
        select_mode_sig().set(SelectModeState(next));
        if !next {
            selected_paths_sig().set(SelectedPathsState(Vec::new()));
        }
    });
}

pub fn exit_select_mode() {
    batch(|| {
        select_mode_sig().set(SelectModeState(false));
        selected_paths_sig().set(SelectedPathsState(Vec::new()));
    });
}

pub fn selected_paths() -> Vec<String> {
    selected_paths_sig().get().0
}

pub fn selected_count() -> usize {
    selected_paths_sig().with(|s| s.0.len())
}

pub fn is_selected(path: &str) -> bool {
    selected_paths_sig().with(|s| s.0.iter().any(|p| p == path))
}

pub fn toggle_selected(path: &str) {
    selected_paths_sig().update(|s| {
        if let Some(pos) = s.0.iter().position(|p| p == path) {
            s.0.remove(pos);
        } else {
            s.0.push(path.to_owned());
        }
    });
}

pub fn clear_selection() {
    selected_paths_sig().set(SelectedPathsState(Vec::new()));
}

pub fn batch_toggle_favorite() {
    let paths = selected_paths_sig().get_untracked().0;
    if paths.is_empty() {
        return;
    }
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let all_fav = paths.iter().all(|p| {
            operations::get_series(&db_guard, p)
                .map(|s| s.is_favorite)
                .unwrap_or(false)
        });
        let _ = operations::batch_update(&db_guard, &paths, |s| s.is_favorite = !all_fav);
        reload_from_db_handle(&db_guard);
    }
    exit_select_mode();
}

pub fn batch_set_status(status: ReadingStatus) {
    let paths = selected_paths_sig().get_untracked().0;
    if paths.is_empty() {
        return;
    }
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::batch_update(&db_guard, &paths, |s| s.status = status);
        reload_from_db_handle(&db_guard);
    }
    exit_select_mode();
}

pub fn toggle_favorite(path: &str) {
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::update_series(&db_guard, path, |s| s.is_favorite = !s.is_favorite);
        reload_from_db_handle(&db_guard);
    }
}

pub fn set_series_status(path: &str, status: ReadingStatus) {
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::update_series(&db_guard, path, |s| s.status = status);
        reload_from_db_handle(&db_guard);
    }
}

pub fn last_read_summary(favorites_only: bool) -> Option<ContinueReadingInfo> {
    if favorites_only {
        last_read_fav_sig().get().0
    } else {
        last_read_lib_sig().get().0
    }
}
