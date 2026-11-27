//! Embedded `redb` persistence layer for series metadata, reading progress, and settings.

pub mod models;
pub mod operations;

use std::path::{Path, PathBuf};

use redb::Database;

use self::models::{SERIES_TABLE, SETTINGS_TABLE};

/// Default database path: `%LOCALAPPDATA%\Mango\mango.redb` (with `dirs::data_local_dir()` fallback).
pub fn default_db_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Mango").join("mango.redb")
}

/// Opens the default Mango database at [`default_db_path`].
pub fn open_default() -> Result<Database, String> {
    open_at(&default_db_path())
}

/// Opens (or creates) a Mango database at `path` and ensures required tables exist.
pub fn open_at(path: &Path) -> Result<Database, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create database directory {}: {e}", parent.display()))?;
    }
    let db = Database::create(path)
        .map_err(|e| format!("open redb database {}: {e}", path.display()))?;
    let tx = db.begin_write().map_err(|e| e.to_string())?;
    {
        let _ = tx.open_table(SERIES_TABLE).map_err(|e| e.to_string())?;
        let _ = tx.open_table(SETTINGS_TABLE).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(db)
}
