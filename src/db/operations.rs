//! `redb` CRUD operations for series records, settings, and reading progress.

use std::collections::HashSet;

use redb::{Database, ReadableDatabase, ReadableTable, ReadableTableMetadata};

use crate::db::models::*;

fn to_bytes<T: serde::Serialize>(v: &T) -> Result<Vec<u8>, String> {
    bincode::serde::encode_to_vec(v, bincode::config::standard()).map_err(map_err)
}

fn from_series_bytes(bytes: &[u8]) -> Option<SeriesRecord> {
    match bincode::serde::decode_from_slice::<SeriesRecord, _>(bytes, bincode::config::standard()) {
        Ok((v, _)) => Some(v),
        Err(_) => match bincode::serde::decode_from_slice::<SeriesRecordV1, _>(
            bytes,
            bincode::config::standard(),
        ) {
            Ok((v, _)) => Some(SeriesRecord::from(v)),
            Err(e) => {
                log::warn!("bincode deserialization failed (skipping corrupt record): {e}");
                None
            }
        },
    }
}

fn map_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn get_series(db: &Database, path: &str) -> Option<SeriesRecord> {
    let tx = db.begin_read().ok()?;
    let table = tx.open_table(SERIES_TABLE).ok()?;
    table
        .get(path)
        .ok()?
        .and_then(|v| from_series_bytes(v.value()))
}

pub fn get_all_series(db: &Database) -> Result<Vec<SeriesRecord>, String> {
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
    let mut result = Vec::new();
    for entry in table.iter().map_err(map_err)? {
        let (_key, value) = entry.map_err(map_err)?;
        if let Some(rec) = from_series_bytes(value.value()) {
            result.push(rec);
        }
    }
    Ok(result)
}

pub fn search_series(db: &Database, query: &str) -> Result<Vec<SeriesRecord>, String> {
    let all = get_all_series(db)?;
    if query.is_empty() {
        return Ok(all);
    }
    let q = query.to_lowercase();
    Ok(all
        .into_iter()
        .filter(|s| s.name.to_lowercase().contains(&q))
        .collect())
}

pub fn update_series<F: FnMut(&mut SeriesRecord)>(
    db: &Database,
    path: &str,
    mut updater: F,
) -> Result<bool, String> {
    let tx = db.begin_write().map_err(map_err)?;
    let mut updated = false;
    {
        let mut table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        let bytes = table
            .get(path)
            .map_err(map_err)?
            .map(|g| g.value().to_vec());
        if let Some(data) = bytes
            && let Some(mut record) = from_series_bytes(&data)
        {
            updater(&mut record);
            if !record.path.is_empty() {
                let encoded = to_bytes(&record)?;
                table
                    .insert(record.path.as_str(), encoded.as_slice())
                    .map_err(map_err)?;
                updated = true;
            }
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(updated)
}

pub fn prune_missing(db: &Database) -> Result<usize, String> {
    const BATCH: usize = 200;

    // Step 1: Gather candidate keys in a short read transaction so filesystem probes
    // (`Path::exists`) never run while holding a redb write transaction.
    let (
        series_total,
        series_next,
        series_candidates,
        settings_total,
        settings_next,
        settings_candidates,
    ) = {
        let tx = db.begin_read().map_err(map_err)?;
        let (s_total, s_next, s_cands) = match tx.open_table(SERIES_TABLE) {
            Ok(table) => {
                let total = table.len().map_err(map_err)? as usize;
                if total == 0 {
                    (0usize, 0usize, Vec::new())
                } else {
                    let start = tx
                        .open_table(SETTINGS_TABLE)
                        .ok()
                        .and_then(|st| {
                            st.get("prune_cursor_series")
                                .ok()
                                .flatten()
                                .and_then(|g| g.value().parse::<usize>().ok())
                        })
                        .unwrap_or(0)
                        % total;
                    let cands: Vec<String> = table
                        .iter()
                        .map_err(map_err)?
                        .skip(start)
                        .take(BATCH)
                        .filter_map(|e| e.ok().map(|(k, _)| k.value().to_owned()))
                        .collect();
                    let next = (start + cands.len()) % total;
                    (total, next, cands)
                }
            }
            Err(_) => (0usize, 0usize, Vec::new()),
        };

        let (st_total, st_next, st_cands) = match tx.open_table(SETTINGS_TABLE) {
            Ok(table) => {
                let total = table.len().map_err(map_err)? as usize;
                let start = table
                    .get("prune_cursor_settings")
                    .map_err(map_err)?
                    .and_then(|g| g.value().parse::<usize>().ok())
                    .unwrap_or(0)
                    % total.max(1);
                let mut checked = 0usize;
                let mut cands: Vec<(String, String)> = Vec::new();
                for entry in table.iter().map_err(map_err)?.skip(start) {
                    let (key, val) = entry.map_err(map_err)?;
                    let k = key.value().to_owned();
                    checked += 1;
                    if k.starts_with("progress:")
                        || k == "last_read_series"
                        || k == "last_read_favorite"
                    {
                        cands.push((k, val.value().to_owned()));
                    }
                    if checked >= BATCH {
                        break;
                    }
                }
                let next = (start + checked) % total.max(1);
                (total, next, cands)
            }
            Err(_) => (0usize, 0usize, Vec::new()),
        };
        (s_total, s_next, s_cands, st_total, st_next, st_cands)
    };

    // Step 2: Check filesystem existence outside any database transaction.
    let missing_series: Vec<String> = series_candidates
        .into_iter()
        .filter(|p| !std::path::Path::new(p).exists())
        .collect();
    let missing_settings: Vec<String> = settings_candidates
        .into_iter()
        .filter_map(|(k, val)| {
            if let Some(series_path) = k.strip_prefix("progress:") {
                (!std::path::Path::new(series_path).exists()).then_some(k)
            } else if (k == "last_read_series" || k == "last_read_favorite")
                && !std::path::Path::new(&val).exists()
            {
                Some(k)
            } else {
                None
            }
        })
        .collect();

    // Step 3: Apply deletions and cursor updates in a tight write transaction.
    let tx = db.begin_write().map_err(map_err)?;
    let mut removed = 0usize;
    if series_total > 0 {
        let mut table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        for p in &missing_series {
            if table.remove(p.as_str()).map_err(map_err)?.is_some() {
                removed += 1;
            }
        }
    }
    {
        let mut table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        if series_total > 0 {
            table
                .insert("prune_cursor_series", series_next.to_string().as_str())
                .map_err(map_err)?;
        }
        for k in &missing_settings {
            if table.remove(k.as_str()).map_err(map_err)?.is_some() {
                removed += 1;
            }
        }
        if settings_total > 0 || !missing_settings.is_empty() {
            table
                .insert("prune_cursor_settings", settings_next.to_string().as_str())
                .map_err(map_err)?;
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(removed)
}

pub fn get_favorites(db: &Database) -> Result<Vec<SeriesRecord>, String> {
    Ok(get_all_series(db)?
        .into_iter()
        .filter(|s| s.is_favorite)
        .collect())
}

pub fn get_settings(db: &Database) -> Result<AppSettings, String> {
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
    let result = table
        .get("app_settings")
        .map_err(map_err)?
        .and_then(|v| serde_json::from_str(v.value()).ok())
        .unwrap_or_default();
    Ok(result)
}

pub fn save_settings(db: &Database, settings: &AppSettings) -> Result<(), String> {
    let tx = db.begin_write().map_err(map_err)?;
    {
        let mut table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        let json = serde_json::to_string(settings).map_err(map_err)?;
        table
            .insert("app_settings", json.as_str())
            .map_err(map_err)?;
    }
    tx.commit().map_err(map_err)?;
    Ok(())
}

pub fn get_keymap_json(db: &Database) -> Option<String> {
    let tx = db.begin_read().ok()?;
    let table = tx.open_table(SETTINGS_TABLE).ok()?;
    table
        .get("mango.keymap.v1")
        .ok()?
        .map(|v| v.value().to_owned())
}

pub fn save_keymap_json(db: &Database, json: &str) -> Result<(), String> {
    let tx = db.begin_write().map_err(map_err)?;
    {
        let mut table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        table.insert("mango.keymap.v1", json).map_err(map_err)?;
    }
    tx.commit().map_err(map_err)?;
    Ok(())
}

pub fn batch_update<F: FnMut(&mut SeriesRecord)>(
    db: &Database,
    paths: &[String],
    mut updater: F,
) -> Result<usize, String> {
    let tx = db.begin_write().map_err(map_err)?;
    let mut count = 0;
    {
        let mut table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        for path in paths {
            let bytes = table
                .get(path.as_str())
                .map_err(map_err)?
                .map(|g| g.value().to_vec());
            if let Some(data) = bytes
                && let Some(mut record) = from_series_bytes(&data)
            {
                updater(&mut record);
                if !record.path.is_empty() {
                    let encoded = to_bytes(&record)?;
                    table
                        .insert(record.path.as_str(), encoded.as_slice())
                        .map_err(map_err)?;
                    count += 1;
                }
            }
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(count)
}

pub fn replace_all_series(db: &Database, records: &[SeriesRecord]) -> Result<(), String> {
    let tx = db.begin_write().map_err(map_err)?;
    {
        let mut table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        let keys: Vec<String> = table
            .iter()
            .map_err(map_err)?
            .filter_map(|e| e.ok().map(|(k, _)| k.value().to_owned()))
            .collect();
        for k in &keys {
            table.remove(k.as_str()).map_err(map_err)?;
        }
        for r in records {
            if r.path.is_empty() {
                continue;
            }
            let encoded = to_bytes(r)?;
            table
                .insert(r.path.as_str(), encoded.as_slice())
                .map_err(map_err)?;
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(())
}

fn canonicalize_best_effort(path: &std::path::Path) -> std::path::PathBuf {
    if let Ok(canon) = std::fs::canonicalize(path) {
        return canon;
    }
    let mut missing_tail: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            missing_tail.push(name.to_os_string());
        } else {
            break;
        }
        if parent.as_os_str().is_empty() {
            break;
        }
        if let Ok(mut canon_parent) = std::fs::canonicalize(parent) {
            for seg in missing_tail.into_iter().rev() {
                canon_parent.push(seg);
            }
            return canon_parent;
        }
        cur = parent;
    }
    path.to_path_buf()
}

pub(crate) fn normalize_path_for_prefix(raw: &str) -> String {
    let pb = canonicalize_best_effort(std::path::Path::new(raw));
    let mut s = pb.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            let bytes = stripped.as_bytes();
            if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                s = stripped.to_owned();
            }
        }
        s = s.replace('/', "\\");
    }
    let sep = std::path::MAIN_SEPARATOR;
    while s.len() > 1 && s.ends_with(sep) {
        #[cfg(windows)]
        if s.len() == 3 && s.as_bytes()[1] == b':' {
            break;
        }
        s.pop();
    }
    #[cfg(windows)]
    {
        s = s.to_ascii_lowercase();
    }
    s
}

pub(crate) fn is_under_any_root(series_path: &str, normalized_roots: &[String]) -> bool {
    if normalized_roots.is_empty() {
        return false;
    }
    let norm = normalize_path_for_prefix(series_path);
    let sep = std::path::MAIN_SEPARATOR;
    normalized_roots.iter().any(|root| {
        if norm == *root {
            return true;
        }
        if root.ends_with(sep) {
            norm.starts_with(root)
        } else {
            norm.starts_with(root) && norm.as_bytes().get(root.len()) == Some(&(sep as u8))
        }
    })
}

/// Removes every series in `SERIES_TABLE` that does not live under `root_dirs`,
/// and clears stale `last_read_series` / `last_read_favorite` pointers.
pub fn prune_series_outside_roots(db: &Database, root_dirs: &[String]) -> Result<usize, String> {
    let normalized_roots: Vec<String> = root_dirs
        .iter()
        .map(|d| d.trim())
        .filter(|d| !d.is_empty())
        .map(normalize_path_for_prefix)
        .collect();

    // Read all keys and perform `canonicalize`-based prefix checks outside the write transaction.
    let all_keys: Vec<String> = {
        let tx = db.begin_read().map_err(map_err)?;
        let table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        table
            .iter()
            .map_err(map_err)?
            .filter_map(|e| e.ok().map(|(k, _)| k.value().to_owned()))
            .collect()
    };

    let mut to_remove: Vec<String> = Vec::new();
    let mut remaining_paths: HashSet<String> = HashSet::new();
    for key in all_keys {
        if is_under_any_root(&key, &normalized_roots) {
            remaining_paths.insert(key);
        } else {
            to_remove.push(key);
        }
    }

    let tx = db.begin_write().map_err(map_err)?;
    let mut removed = 0usize;
    {
        let mut table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        for key in &to_remove {
            if table.remove(key.as_str()).map_err(map_err)?.is_some() {
                removed += 1;
            }
        }
    }

    {
        let mut settings_table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        let stale_keys: Vec<String> = settings_table
            .iter()
            .map_err(map_err)?
            .filter_map(|e| {
                let (k, v) = e.ok()?;
                let key = k.value();
                if let Some(series_path) = key.strip_prefix("progress:") {
                    (!remaining_paths.contains(series_path)).then(|| key.to_owned())
                } else if (key == "last_read_series" || key == "last_read_favorite")
                    && !remaining_paths.contains(v.value())
                {
                    Some(key.to_owned())
                } else {
                    None
                }
            })
            .collect();
        for key in stale_keys {
            settings_table.remove(key.as_str()).map_err(map_err)?;
        }
    }

    tx.commit().map_err(map_err)?;
    Ok(removed)
}

/// Clears `progress:*`, `last_read_series`, and `last_read_favorite` when they reference a series absent from `SERIES_TABLE`.
pub fn cleanup_stale_last_read(db: &Database) -> Result<(), String> {
    let tx = db.begin_write().map_err(map_err)?;
    let existing: HashSet<String> = {
        let table = tx.open_table(SERIES_TABLE).map_err(map_err)?;
        table
            .iter()
            .map_err(map_err)?
            .filter_map(|e| e.ok().map(|(k, _)| k.value().to_owned()))
            .collect()
    };
    {
        let mut settings_table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        let stale_keys: Vec<String> = settings_table
            .iter()
            .map_err(map_err)?
            .filter_map(|e| {
                let (k, v) = e.ok()?;
                let key = k.value();
                if let Some(series_path) = key.strip_prefix("progress:") {
                    (!existing.contains(series_path)).then(|| key.to_owned())
                } else if (key == "last_read_series" || key == "last_read_favorite")
                    && !existing.contains(v.value())
                {
                    Some(key.to_owned())
                } else {
                    None
                }
            })
            .collect();
        for key in stale_keys {
            settings_table.remove(key.as_str()).map_err(map_err)?;
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(())
}

fn progress_key(series_path: &str) -> String {
    format!("progress:{series_path}")
}

pub fn save_reading_progress(
    db: &Database,
    progress: &ReadingProgress,
    is_favorite: bool,
) -> Result<(), String> {
    let tx = db.begin_write().map_err(map_err)?;
    {
        let mut table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        let json = serde_json::to_string(progress).map_err(map_err)?;
        table
            .insert(progress_key(&progress.series_path).as_str(), json.as_str())
            .map_err(map_err)?;
        table
            .insert("last_read_series", progress.series_path.as_str())
            .map_err(map_err)?;
        if is_favorite {
            table
                .insert("last_read_favorite", progress.series_path.as_str())
                .map_err(map_err)?;
        }
    }
    tx.commit().map_err(map_err)?;
    Ok(())
}

pub fn get_last_read_series(db: &Database) -> Result<Option<String>, String> {
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
    if let Some(val) = table
        .get("last_read_series")
        .map_err(map_err)?
        .map(|v| v.value().to_owned())
    {
        return Ok(Some(val));
    }
    let mut best: Option<(String, String)> = None;
    for entry in table.iter().map_err(map_err)? {
        let (key, value) = entry.map_err(map_err)?;
        let k = key.value();
        if let Some(series_path) = k.strip_prefix("progress:")
            && let Ok(p) = serde_json::from_str::<ReadingProgress>(value.value())
        {
            match &best {
                Some((_, best_time)) if best_time >= &p.updated_at => {}
                _ => best = Some((series_path.to_owned(), p.updated_at)),
            }
        }
    }
    Ok(best.map(|(p, _)| p))
}

pub fn get_last_read_favorite(db: &Database) -> Result<Option<String>, String> {
    {
        let tx = db.begin_read().map_err(map_err)?;
        let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
        if let Some(val) = table
            .get("last_read_favorite")
            .map_err(map_err)?
            .map(|v| v.value().to_owned())
            && get_series(db, &val).map(|s| s.is_favorite).unwrap_or(false)
        {
            return Ok(Some(val));
        }
    }
    let all = get_all_series(db)?;
    let fav_paths: HashSet<&str> = all
        .iter()
        .filter(|s| s.is_favorite)
        .map(|s| s.path.as_str())
        .collect();
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
    let mut best: Option<(String, String)> = None;
    for entry in table.iter().map_err(map_err)? {
        let (key, value) = entry.map_err(map_err)?;
        let k = key.value();
        if let Some(series_path) = k.strip_prefix("progress:")
            && fav_paths.contains(series_path)
            && let Ok(p) = serde_json::from_str::<ReadingProgress>(value.value())
        {
            match &best {
                Some((_, best_time)) if best_time >= &p.updated_at => {}
                _ => best = Some((series_path.to_owned(), p.updated_at)),
            }
        }
    }
    Ok(best.map(|(p, _)| p))
}

pub fn get_reading_progress(
    db: &Database,
    series_path: &str,
) -> Result<Option<ReadingProgress>, String> {
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
    let result = table
        .get(progress_key(series_path).as_str())
        .map_err(map_err)?
        .and_then(|v| serde_json::from_str(v.value()).ok());
    Ok(result)
}

pub fn list_recent_progress(db: &Database, limit: usize) -> Result<Vec<ReadingProgress>, String> {
    let tx = db.begin_read().map_err(map_err)?;
    let table = tx.open_table(SETTINGS_TABLE).map_err(map_err)?;
    let mut results: Vec<ReadingProgress> = Vec::new();
    for entry in table.iter().map_err(map_err)? {
        let (key, value) = entry.map_err(map_err)?;
        if key.value().starts_with("progress:")
            && let Ok(p) = serde_json::from_str::<ReadingProgress>(value.value())
        {
            results.push(p);
        }
    }
    results.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    results.truncate(limit);
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_at;
    use tempfile::tempdir;

    #[test]
    fn settings_and_series_round_trip() {
        let dir = tempdir().unwrap();
        let db = open_at(&dir.path().join("mango.redb")).unwrap();

        let defaults = get_settings(&db).unwrap();
        assert_eq!(defaults.language, "zh-CN");
        assert_eq!(defaults.theme, ThemeMode::System);
        assert_eq!(defaults.sort_key, SortKey::Name);
        assert!(defaults.sort_asc);

        let mut custom = defaults.clone();
        custom.language = "en-US".to_owned();
        custom.theme = ThemeMode::Dark;
        custom.sort_key = SortKey::Status;
        custom.sort_asc = false;
        custom
            .comic_root_dirs
            .push(dir.path().to_string_lossy().into_owned());
        save_settings(&db, &custom).unwrap();
        assert_eq!(get_settings(&db).unwrap(), custom);

        let series_dir = dir.path().join("SeriesA");
        std::fs::create_dir_all(&series_dir).unwrap();
        let series_path = series_dir.to_string_lossy().into_owned();

        let rec = SeriesRecord {
            path: series_path.clone(),
            name: "Series A".to_owned(),
            tags: vec!["action".to_owned()],
            status: ReadingStatus::WantToRead,
            is_favorite: true,
            chapters: vec![ChapterRecord {
                name: "Ch 1".to_owned(),
                path: series_dir.join("Ch 1").to_string_lossy().into_owned(),
                image_count: 10,
                images: vec!["1.png".to_owned()],
            }],
            ..Default::default()
        };
        replace_all_series(&db, &[rec]).unwrap();
        assert_eq!(get_all_series(&db).unwrap().len(), 1);
        assert_eq!(get_favorites(&db).unwrap().len(), 1);

        update_series(&db, &series_path, |s| s.status = ReadingStatus::Completed).unwrap();
        assert_eq!(
            get_series(&db, &series_path).unwrap().status,
            ReadingStatus::Completed
        );

        let prog = ReadingProgress {
            series_path: series_path.clone(),
            chapter_path: "ch1".to_owned(),
            page_index: 4,
            updated_at: "2026-11-26T12:00:00Z".to_owned(),
        };
        save_reading_progress(&db, &prog, true).unwrap();
        assert_eq!(
            get_reading_progress(&db, &series_path)
                .unwrap()
                .unwrap()
                .page_index,
            4
        );
        assert_eq!(
            get_last_read_favorite(&db).unwrap().as_deref(),
            Some(series_path.as_str())
        );
    }

    #[test]
    fn prune_missing_removes_nonexistent_series() {
        let dir = tempdir().unwrap();
        let db = open_at(&dir.path().join("mango.redb")).unwrap();
        let missing = dir.path().join("gone");
        let rec = SeriesRecord {
            path: missing.to_string_lossy().into_owned(),
            name: "Gone".to_owned(),
            ..Default::default()
        };
        replace_all_series(&db, &[rec]).unwrap();
        // Removing all roots? Actually prune_missing removes nonexistent series:
        let removed = prune_missing(&db).unwrap();
        assert_eq!(removed, 1);
        assert!(get_all_series(&db).unwrap().is_empty());
    }

    #[test]
    fn to_bytes_propagates_serialization_error_without_panicking() {
        struct FailingSerialize;
        impl serde::Serialize for FailingSerialize {
            fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom(
                    "intentional test serialization error",
                ))
            }
        }
        let err = to_bytes(&FailingSerialize).unwrap_err();
        assert!(err.contains("intentional test serialization error"));
    }

    #[test]
    fn corrupt_series_bytes_skipped_and_empty_path_not_written() {
        let dir = tempdir().unwrap();
        let db = open_at(&dir.path().join("mango.redb")).unwrap();

        let valid_path = dir
            .path()
            .join("ValidSeries")
            .to_string_lossy()
            .into_owned();
        let valid_rec = SeriesRecord {
            path: valid_path.clone(),
            name: "Valid".to_owned(),
            ..Default::default()
        };

        // Insert a valid record alongside raw corrupt bytes under another key.
        {
            let tx = db.begin_write().unwrap();
            {
                let mut table = tx.open_table(SERIES_TABLE).unwrap();
                let encoded = to_bytes(&valid_rec).unwrap();
                table
                    .insert(valid_path.as_str(), encoded.as_slice())
                    .unwrap();
                table
                    .insert("corrupt-key", [0xFFu8, 0xFE, 0x01, 0x02].as_slice())
                    .unwrap();
            }
            tx.commit().unwrap();
        }

        // Corrupt bytes are skipped on read and never resurrected under "".
        assert!(get_series(&db, "corrupt-key").is_none());
        let all = get_all_series(&db).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].path, valid_path);
        assert!(!update_series(&db, "corrupt-key", |s| s.is_favorite = true).unwrap());
        assert!(get_series(&db, "").is_none());

        // replace_all_series must defensively skip empty-path records.
        let empty_rec = SeriesRecord {
            path: String::new(),
            name: "ShouldSkip".to_owned(),
            ..Default::default()
        };
        replace_all_series(&db, &[valid_rec, empty_rec]).unwrap();
        let all_after = get_all_series(&db).unwrap();
        assert_eq!(all_after.len(), 1);
        assert_eq!(all_after[0].path, valid_path);
        assert!(get_series(&db, "").is_none());
    }
}
