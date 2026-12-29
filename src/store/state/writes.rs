//! Serialized background write-behind queue for `redb` settings, series edits, and progress.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, LazyLock};
use std::time::Duration;

use crate::SyncMutex as Mutex;
use nsh_core::prelude::*;
use redb::Database;

use crate::db::models::{AppSettings, ReadingProgress, ReadingStatus};
use crate::db::operations;

use super::{
    ContinueReadingInfo, LastReadFavoriteState, LastReadLibraryState, build_continue_info,
    current_db, last_read_fav_sig, last_read_lib_sig, spawn_root,
};

pub(in crate::store) enum SeriesWriteOp {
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
    UpdateMeta {
        path: String,
        name: String,
        author: Option<String>,
        language: Option<String>,
        r#type: Option<String>,
        tags: Vec<String>,
        summary: Option<String>,
    },
    SetCover {
        path: String,
        cover_path: String,
    },
}

#[derive(Default)]
pub(in crate::store) struct PendingDbWrites {
    pub(in crate::store) settings: Option<AppSettings>,
    pub(in crate::store) series_ops: VecDeque<SeriesWriteOp>,
    pub(in crate::store) progress: VecDeque<ReadingProgress>,
    pub(in crate::store) draining: bool,
}

pub(in crate::store) static DB_WRITES: LazyLock<(Mutex<PendingDbWrites>, Condvar)> =
    LazyLock::new(|| (Mutex::new(PendingDbWrites::default()), Condvar::new()));

struct DbDrainGuard;

impl Drop for DbDrainGuard {
    fn drop(&mut self) {
        let mut q = DB_WRITES.0.lock();
        q.draining = false;
        DB_WRITES.1.notify_all();
    }
}

type LastReadPair = (Option<ContinueReadingInfo>, Option<ContinueReadingInfo>);

pub(in crate::store) fn persist_settings(settings: &AppSettings) {
    enqueue_settings_write(settings.clone());
}

fn spawn_db_write_drain() {
    let Some(db_arc) = current_db() else {
        let mut q = DB_WRITES.0.lock();
        q.draining = false;
        DB_WRITES.1.notify_all();
        return;
    };
    spawn_root(async move {
        let _guard = DbDrainGuard;
        loop {
            let (settings_opt, series_ops, progress_ops) = {
                let mut q = DB_WRITES.0.lock();
                if q.settings.is_none() && q.series_ops.is_empty() && q.progress.is_empty() {
                    q.draining = false;
                    DB_WRITES.1.notify_all();
                    return;
                }
                (
                    q.settings.take(),
                    q.series_ops.drain(..).collect::<Vec<_>>(),
                    q.progress.drain(..).collect::<Vec<_>>(),
                )
            };
            let db_bg = Arc::clone(&db_arc);
            let res = blocking(move || {
                apply_db_write_batch(&db_bg, settings_opt, series_ops, progress_ops)
            })
            .await;
            match res {
                Ok(Ok(Some((lib_last, fav_last)))) => {
                    batch(|| {
                        last_read_lib_sig().set(LastReadLibraryState(lib_last));
                        last_read_fav_sig().set(LastReadFavoriteState(fav_last));
                    });
                }
                Ok(Ok(None)) => {}
                Ok(Err(err)) => log::warn!("Background DB write failed: {err}"),
                Err(err) => log::warn!("Background DB write task failed: {err}"),
            }
        }
    });
}

fn apply_db_write_batch(
    db_arc: &Arc<Mutex<Database>>,
    settings_opt: Option<AppSettings>,
    series_ops: Vec<SeriesWriteOp>,
    progress_ops: Vec<ReadingProgress>,
) -> Result<Option<LastReadPair>, String> {
    let had_fav_or_progress = !progress_ops.is_empty()
        || series_ops.iter().any(|op| {
            matches!(
                op,
                SeriesWriteOp::SetFavorite { .. } | SeriesWriteOp::ToggleFavorite { .. }
            )
        });
    let db_guard = db_arc.lock();
    if let Some(settings) = settings_opt
        && let Err(err) = operations::save_settings(&db_guard, &settings)
    {
        log::warn!("Failed to save settings: {err}");
    }
    for op in series_ops {
        match op {
            SeriesWriteOp::SetFavorite { paths, is_favorite } => {
                operations::batch_update(&db_guard, &paths, |s| {
                    s.is_favorite = is_favorite;
                })?;
            }
            SeriesWriteOp::ToggleFavorite { path } => {
                operations::update_series(&db_guard, &path, |s| {
                    s.is_favorite = !s.is_favorite;
                })?;
            }
            SeriesWriteOp::SetStatus { paths, status } => {
                operations::batch_update(&db_guard, &paths, |s| {
                    s.status = status;
                })?;
            }
            SeriesWriteOp::UpdateMeta {
                path,
                name,
                author,
                language,
                r#type,
                tags,
                summary,
            } => {
                operations::update_series(&db_guard, &path, |s| {
                    s.name = name.clone();
                    s.author = author.clone();
                    s.language = language.clone();
                    s.r#type = r#type.clone();
                    s.tags = tags.clone();
                    s.summary = summary.clone();
                })?;
            }
            SeriesWriteOp::SetCover { path, cover_path } => {
                operations::update_series(&db_guard, &path, |s| {
                    s.cover_path = Some(cover_path.clone());
                })?;
            }
        }
    }
    for prog in progress_ops {
        // Never resurrect progress for a series that has already been pruned from `SERIES_TABLE`.
        let Some(rec) = operations::get_series(&db_guard, &prog.series_path) else {
            continue;
        };
        if let Err(err) = operations::save_reading_progress(&db_guard, &prog, rec.is_favorite) {
            log::warn!("Failed to save reading progress: {err}");
        }
    }
    if had_fav_or_progress {
        let lib_last = operations::get_last_read_series(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        let fav_last = operations::get_last_read_favorite(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        Ok(Some((lib_last, fav_last)))
    } else {
        Ok(None)
    }
}

pub(in crate::store) fn enqueue_settings_write(settings: AppSettings) {
    let should_spawn = {
        let mut q = DB_WRITES.0.lock();
        q.settings = Some(settings);
        if q.draining {
            false
        } else {
            q.draining = true;
            true
        }
    };
    if should_spawn {
        spawn_db_write_drain();
    }
}

pub(in crate::store) fn enqueue_series_op(op: SeriesWriteOp) {
    let should_spawn = {
        let mut q = DB_WRITES.0.lock();
        q.series_ops.push_back(op);
        if q.draining {
            false
        } else {
            q.draining = true;
            true
        }
    };
    if should_spawn {
        spawn_db_write_drain();
    }
}

pub(in crate::store) fn enqueue_progress_write(progress: ReadingProgress) {
    let should_spawn = {
        let mut q = DB_WRITES.0.lock();
        q.progress.retain(|p| p.series_path != progress.series_path);
        q.progress.push_back(progress);
        if q.draining {
            false
        } else {
            q.draining = true;
            true
        }
    };
    if should_spawn {
        spawn_db_write_drain();
    }
}

pub(in crate::store) fn drop_queued_progress_for_series(series_path: &str) {
    let mut q = DB_WRITES.0.lock();
    q.progress.retain(|p| p.series_path != series_path);
}

pub(in crate::store) fn flush_pending_db_writes_on_bg(db_arc: &Arc<Mutex<Database>>) {
    let (settings_opt, series_ops, progress_ops) = {
        let guard = DB_WRITES.0.lock();
        let (mut guard, _) = DB_WRITES
            .1
            .wait_timeout_while(guard, Duration::from_secs(5), |q| q.draining)
            .unwrap_or_else(|e| e.into_inner());
        (
            guard.settings.take(),
            guard.series_ops.drain(..).collect::<Vec<_>>(),
            guard.progress.drain(..).collect::<Vec<_>>(),
        )
    };
    if settings_opt.is_some() || !series_ops.is_empty() || !progress_ops.is_empty() {
        let _ = apply_db_write_batch(db_arc, settings_opt, series_ops, progress_ops);
    }
}

pub(in crate::store) fn flush_pending_db_writes() {
    let Some(db_arc) = current_db() else {
        let mut q = DB_WRITES.0.lock();
        q.settings = None;
        q.series_ops.clear();
        q.progress.clear();
        return;
    };
    flush_pending_db_writes_on_bg(&db_arc);
}
