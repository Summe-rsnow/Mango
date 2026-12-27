//! Library scanning, filtering, sorting, and batch selection commands.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::SyncMutex as Mutex;
use nsh_core::prelude::*;

use crate::db::models::{MediaKind, ReadingStatus, SeriesSummary, SortKey};
use crate::db::operations;
use crate::i18n;
use crate::scanner;

use super::notices;
use super::state::*;

enum SeriesMutation {
    SetFavorite {
        paths: Vec<String>,
        is_favorite: bool,
    },
    ToggleFavorite {
        path: String,
    },
    SetStatus {
        paths: Vec<String>,
        status: ReadingStatus,
    },
}

#[derive(Default)]
struct SeriesWriteQueue {
    pending: VecDeque<SeriesMutation>,
    draining: bool,
}

static SERIES_WRITE_QUEUE: LazyLock<Mutex<SeriesWriteQueue>> =
    LazyLock::new(|| Mutex::new(SeriesWriteQueue::default()));

struct SeriesWriteDrainGuard;

impl Drop for SeriesWriteDrainGuard {
    fn drop(&mut self) {
        SERIES_WRITE_QUEUE.lock().draining = false;
    }
}

fn enqueue_series_mutation(mutation: SeriesMutation) {
    let should_spawn = {
        let mut q = SERIES_WRITE_QUEUE.lock();
        q.pending.push_back(mutation);
        if q.draining {
            false
        } else {
            q.draining = true;
            true
        }
    };
    if !should_spawn {
        return;
    }
    spawn_root(async move {
        let _guard = SeriesWriteDrainGuard;
        loop {
            let batch_ops: Vec<SeriesMutation> = {
                let mut q = SERIES_WRITE_QUEUE.lock();
                if q.pending.is_empty() {
                    q.draining = false;
                    return;
                }
                q.pending.drain(..).collect()
            };
            let Some(db_arc) = current_db() else {
                return;
            };
            let had_fav_change = batch_ops.iter().any(|op| {
                matches!(
                    op,
                    SeriesMutation::SetFavorite { .. } | SeriesMutation::ToggleFavorite { .. }
                )
            });
            let res = blocking(
                move || -> Result<Option<Option<ContinueReadingInfo>>, String> {
                    let db_guard = db_arc.lock();
                    for op in batch_ops {
                        match op {
                            SeriesMutation::SetFavorite { paths, is_favorite } => {
                                operations::batch_update(&db_guard, &paths, |s| {
                                    s.is_favorite = is_favorite;
                                })?;
                            }
                            SeriesMutation::ToggleFavorite { path } => {
                                operations::update_series(&db_guard, &path, |s| {
                                    s.is_favorite = !s.is_favorite;
                                })?;
                            }
                            SeriesMutation::SetStatus { paths, status } => {
                                operations::batch_update(&db_guard, &paths, |s| {
                                    s.status = status;
                                })?;
                            }
                        }
                    }
                    if had_fav_change {
                        let fav_last = operations::get_last_read_favorite(&db_guard)
                            .ok()
                            .flatten()
                            .and_then(|p| build_continue_info(&db_guard, &p));
                        Ok(Some(fav_last))
                    } else {
                        Ok(None)
                    }
                },
            )
            .await;

            match res {
                Ok(Ok(Some(fav_last))) => {
                    last_read_fav_sig().set(LastReadFavoriteState(fav_last));
                }
                Ok(Ok(None)) => {}
                _ => {
                    refresh_series();
                }
            }
        }
    });
}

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

pub fn series_cover_path(path: &str) -> Option<String> {
    all_series_sig().with(|s| {
        s.0.iter()
            .find(|x| x.path == path)
            .and_then(|x| x.cover_path.clone())
    })
}

pub fn filtered_series(favorites_only: bool) -> Vec<SeriesSummary> {
    let items = all_series_sig().get().0;
    let filter = filter_sig().get().0;
    let query = search_query_sig().get().0;
    let st = settings_sig().get().0;
    filter_and_sort_series(
        &items,
        favorites_only,
        filter,
        &query,
        st.sort_key,
        st.sort_asc,
    )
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

    let detail_path = current_detail_path_untracked();
    spawn_root(async move {
        let outcome = blocking(
            move || -> Result<(crate::db::models::ScanResult, DbSnapshot), String> {
                let (scanned, accessible_roots) = scanner::scan_library_with_roots(&dirs);
                let db_guard = db_arc.lock();
                let res = scanner::merge_into_db_for_roots(&db_guard, scanned, &accessible_roots)?;
                let snapshot = load_snapshot_from_db(&db_guard, detail_path);
                Ok((res, snapshot))
            },
        )
        .await;

        match outcome {
            Ok(Ok((res, snapshot))) => {
                apply_snapshot(snapshot);
                scanning_sig().set(ScanningState(false));
                notices().notify_ok(i18n::scan_complete_msg(loc, res.added, res.total_series));
            }
            Ok(Err(err)) => {
                scanning_sig().set(ScanningState(false));
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
            Err(err) => {
                scanning_sig().set(ScanningState(false));
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
        }
    });
}

pub fn refresh_series() {
    let Some(db_arc) = current_db() else {
        return;
    };
    let detail_path = current_detail_path_untracked();
    spawn_root(async move {
        let db_bg = db_arc.clone();
        if let Ok(snapshot) = blocking(move || {
            let db_guard = db_bg.lock();
            load_snapshot_from_db(&db_guard, detail_path)
        })
        .await
        {
            apply_snapshot(snapshot);
        }
    });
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
    let path_set: std::collections::HashSet<&str> = paths.iter().map(String::as_str).collect();
    let all_fav = all_series_sig().with_untracked(|s| {
        let mut found = false;
        let all =
            s.0.iter()
                .filter(|x| path_set.contains(x.path.as_str()))
                .all(|x| {
                    found = true;
                    x.is_favorite
                });
        found && all
    });
    let target_fav = !all_fav;
    batch(|| {
        all_series_sig().update(|s| {
            for item in &mut s.0 {
                if path_set.contains(item.path.as_str()) {
                    item.is_favorite = target_fav;
                }
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && path_set.contains(det.path.as_str())
            {
                det.is_favorite = target_fav;
            }
        });
    });
    exit_select_mode();
    enqueue_series_mutation(SeriesMutation::SetFavorite {
        paths,
        is_favorite: target_fav,
    });
}

pub fn batch_set_status(status: ReadingStatus) {
    let paths = selected_paths_sig().get_untracked().0;
    if paths.is_empty() {
        return;
    }
    let path_set: std::collections::HashSet<&str> = paths.iter().map(String::as_str).collect();
    batch(|| {
        all_series_sig().update(|s| {
            for item in &mut s.0 {
                if path_set.contains(item.path.as_str()) {
                    item.status = status;
                }
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && path_set.contains(det.path.as_str())
            {
                det.status = status;
            }
        });
    });
    exit_select_mode();
    enqueue_series_mutation(SeriesMutation::SetStatus { paths, status });
}

pub fn toggle_favorite(path: &str) {
    let path = path.to_owned();
    let mut next_fav = None;
    batch(|| {
        all_series_sig().update(|s| {
            if let Some(item) = s.0.iter_mut().find(|x| x.path == path) {
                item.is_favorite = !item.is_favorite;
                next_fav = Some(item.is_favorite);
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && det.path == path
            {
                let v = next_fav.unwrap_or(!det.is_favorite);
                det.is_favorite = v;
                next_fav = Some(v);
            }
        });
    });
    let mutation = match next_fav {
        Some(is_favorite) => SeriesMutation::SetFavorite {
            paths: vec![path],
            is_favorite,
        },
        None => SeriesMutation::ToggleFavorite { path },
    };
    enqueue_series_mutation(mutation);
}

pub fn set_series_status(path: &str, status: ReadingStatus) {
    let path = path.to_owned();
    batch(|| {
        all_series_sig().update(|s| {
            if let Some(item) = s.0.iter_mut().find(|x| x.path == path) {
                item.status = status;
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && det.path == path
            {
                det.status = status;
            }
        });
    });
    enqueue_series_mutation(SeriesMutation::SetStatus {
        paths: vec![path],
        status,
    });
}

pub fn last_read_summary(favorites_only: bool) -> Option<ContinueReadingInfo> {
    if favorites_only {
        last_read_fav_sig().get().0
    } else {
        last_read_lib_sig().get().0
    }
}

pub(crate) fn is_supported_book_extension(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "cbz" | "zip" | "epub" | "txt" => Some(ext),
        _ => None,
    }
}

pub(crate) fn sanitize_import_filename(src: &Path) -> Option<(String, String)> {
    let ext = is_supported_book_extension(src)?;
    let raw_stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("book");
    let clean_stem = bento::sanitize_filename_segment(raw_stem);
    Some((clean_stem, ext))
}

pub(crate) fn unique_import_dest(target_dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let primary = target_dir.join(format!("{stem}.{ext}"));
    if !primary.exists() {
        return primary;
    }
    for n in 1usize..10_000 {
        let candidate = target_dir.join(format!("{stem} ({n}).{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    target_dir.join(format!(
        "{stem}_{}.{}",
        chrono::Utc::now().timestamp_millis(),
        ext
    ))
}

const MAX_SINGLE_IMPORT_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_DIR_IMPORT_DEPTH: usize = 16;
const MAX_DIR_IMPORT_FILES: usize = 10_000;
const MAX_DIR_IMPORT_TOTAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;

pub(crate) fn copy_import_files_into(
    paths: &[PathBuf],
    target_dir: &Path,
) -> Result<(usize, usize), String> {
    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("create library directory {}: {e}", target_dir.display()))?;
    let canonical_target = target_dir.canonicalize().ok();

    let mut imported = 0usize;
    let mut skipped = 0usize;
    for src in paths {
        let Ok(sym_meta) = std::fs::symlink_metadata(src) else {
            skipped += 1;
            continue;
        };
        if sym_meta.file_type().is_symlink() || !sym_meta.is_file() {
            skipped += 1;
            continue;
        }
        if sym_meta.len() > MAX_SINGLE_IMPORT_FILE_BYTES {
            log::warn!(
                "skipping oversized import file {} ({} bytes)",
                src.display(),
                sym_meta.len()
            );
            skipped += 1;
            continue;
        }
        let Some((stem, ext)) = sanitize_import_filename(src) else {
            skipped += 1;
            continue;
        };
        if let Some(ref ct) = canonical_target
            && let Ok(cs) = src.canonicalize()
            && cs.parent() == Some(ct.as_path())
        {
            imported += 1;
            continue;
        }
        let dest = unique_import_dest(target_dir, &stem, &ext);
        std::fs::copy(src, &dest)
            .map_err(|e| format!("copy {} to {}: {e}", src.display(), dest.display()))?;
        imported += 1;
    }
    Ok((imported, skipped))
}

/// Imports `.cbz`/`.zip`/`.epub`/`.txt` files into [`crate::paths::default_library_dir`],
/// ensures the directory is registered in `comic_root_dirs`, and triggers a library scan.
pub fn import_book_files(paths: Vec<PathBuf>) {
    import_book_files_to_dir(paths, crate::paths::default_library_dir());
}

pub(crate) fn is_ephemeral_picker_cache(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|s| s.starts_with("nsh-picked-"))
    })
}

fn unique_dir_dest(parent: &Path, name: &str) -> PathBuf {
    let sanitized = if name.trim().is_empty() {
        "imported-folder".to_owned()
    } else {
        bento::sanitize_filename_segment(name)
    };
    let primary = parent.join(&sanitized);
    if !primary.exists() {
        return primary;
    }
    for n in 1usize..10_000 {
        let candidate = parent.join(format!("{sanitized} ({n})"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        "{sanitized}_{}",
        chrono::Utc::now().timestamp_millis()
    ))
}

struct DirCopyBudget {
    files_copied: usize,
    total_bytes: u64,
}

fn copy_dir_recursive(
    src: &Path,
    dest: &Path,
    depth: usize,
    budget: &mut DirCopyBudget,
) -> Result<(), String> {
    if depth > MAX_DIR_IMPORT_DEPTH {
        return Err(format!(
            "directory nesting exceeds limit ({MAX_DIR_IMPORT_DEPTH})"
        ));
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("create dir {}: {e}", dest.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("read dir {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let child_src = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&child_src) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        let Some(name) = child_src.file_name() else {
            continue;
        };
        let child_dest = dest.join(name);
        if meta.is_dir() {
            copy_dir_recursive(&child_src, &child_dest, depth + 1, budget)?;
        } else if meta.is_file() {
            let file_len = meta.len();
            if file_len > MAX_SINGLE_IMPORT_FILE_BYTES {
                return Err(format!(
                    "file {} exceeds single-file import limit",
                    child_src.display()
                ));
            }
            if budget.files_copied >= MAX_DIR_IMPORT_FILES {
                return Err(format!(
                    "folder import exceeds file count limit ({MAX_DIR_IMPORT_FILES})"
                ));
            }
            let next_total = budget.total_bytes.saturating_add(file_len);
            if next_total > MAX_DIR_IMPORT_TOTAL_BYTES {
                return Err("folder import exceeds total size limit".to_owned());
            }
            std::fs::copy(&child_src, &child_dest).map_err(|e| {
                format!(
                    "copy {} to {}: {e}",
                    child_src.display(),
                    child_dest.display()
                )
            })?;
            budget.files_copied += 1;
            budget.total_bytes = next_total;
        }
    }
    Ok(())
}

pub(crate) fn copy_picked_dirs_into(
    paths: &[PathBuf],
    library_dir: &Path,
) -> Result<usize, String> {
    std::fs::create_dir_all(library_dir)
        .map_err(|e| format!("create library directory {}: {e}", library_dir.display()))?;
    let mut copied_dirs = 0usize;
    let mut budget = DirCopyBudget {
        files_copied: 0,
        total_bytes: 0,
    };
    for src in paths {
        let Ok(meta) = std::fs::symlink_metadata(src) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            continue;
        }
        let folder_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("imported-folder");
        let dest = unique_dir_dest(library_dir, folder_name);
        copy_dir_recursive(src, &dest, 0, &mut budget)?;
        copied_dirs += 1;
    }
    Ok(copied_dirs)
}

/// Imports user-picked directories from native folder pickers (`file_dialog().open_folder()`).
///
/// On Android, NSH extracts SAF folder picks into an ephemeral `cache/nsh-picked-*` directory;
/// those folders are persistently copied into [`crate::paths::default_library_dir`] so they survive
/// cache cleanup and support single-series folders seamlessly. Persistent directories are added
/// as root directories directly.
pub fn import_picked_dirs(paths: Vec<PathBuf>) {
    import_picked_dirs_to_library(paths, crate::paths::default_library_dir());
}

pub(crate) fn import_picked_dirs_to_library(paths: Vec<PathBuf>, library_dir: PathBuf) {
    if paths.is_empty() {
        return;
    }
    let mut ephemeral = Vec::new();
    let mut persistent = Vec::new();
    for p in paths {
        if bento::shell::is_mobile_platform() || is_ephemeral_picker_cache(&p) {
            ephemeral.push(p);
        } else {
            persistent.push(p);
        }
    }
    for p in persistent {
        super::add_root_dir(p.to_string_lossy().into_owned());
    }
    if ephemeral.is_empty() {
        return;
    }
    let loc = locale_sig().get_untracked().0;
    spawn_root(async move {
        let dir_bg = library_dir.clone();
        let res = blocking(move || copy_picked_dirs_into(&ephemeral, &dir_bg)).await;
        match res {
            Ok(Ok(count)) if count > 0 => {
                let dir_str = library_dir.to_string_lossy().into_owned();
                update_settings_and_persist(|s| {
                    if !s.comic_root_dirs.contains(&dir_str) {
                        s.comic_root_dirs.push(dir_str);
                    }
                });
                let count_s = count.to_string();
                notices().notify_ok(i18n::tf(loc, "NoticeDirsImported", &[("count", &count_s)]));
                scan_library();
            }
            Ok(Ok(_)) => {
                notices().notify_warn(i18n::t(loc, "NoticeImportNoValidFiles"));
            }
            Ok(Err(err)) => {
                notices().notify_bad(i18n::tf(loc, "NoticeDirPickFailed", &[("err", &err)]));
            }
            Err(err) => {
                let err_s = err.to_string();
                notices().notify_bad(i18n::tf(loc, "NoticeDirPickFailed", &[("err", &err_s)]));
            }
        }
    });
}

pub(crate) fn import_book_files_to_dir(paths: Vec<PathBuf>, target_dir: PathBuf) {
    if paths.is_empty() {
        return;
    }
    let loc = locale_sig().get_untracked().0;

    spawn_root(async move {
        let dir_bg = target_dir.clone();
        let res = blocking(move || copy_import_files_into(&paths, &dir_bg)).await;
        match res {
            Ok(Ok((imported, _skipped))) if imported > 0 => {
                let dir_str = target_dir.to_string_lossy().into_owned();
                update_settings_and_persist(|s| {
                    if !s.comic_root_dirs.contains(&dir_str) {
                        s.comic_root_dirs.push(dir_str);
                    }
                });
                let count_s = imported.to_string();
                notices().notify_ok(i18n::tf(loc, "NoticeImportedFiles", &[("count", &count_s)]));
                scan_library();
            }
            Ok(Ok(_)) => {
                notices().notify_warn(i18n::t(loc, "NoticeImportNoValidFiles"));
            }
            Ok(Err(err)) => {
                notices().notify_bad(i18n::tf(loc, "NoticeImportFailed", &[("err", &err)]));
            }
            Err(err) => {
                let err_s = err.to_string();
                notices().notify_bad(i18n::tf(loc, "NoticeImportFailed", &[("err", &err_s)]));
            }
        }
    });
}
