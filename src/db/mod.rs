//! Embedded `redb` persistence layer for series metadata, reading progress, and settings.

pub mod models;
pub mod operations;

use std::path::{Path, PathBuf};

use redb::{Database, DatabaseError, StorageError};

use self::models::{SERIES_TABLE, SETTINGS_TABLE};

/// Default database path via [`crate::paths::default_db_path`].
pub fn default_db_path() -> PathBuf {
    crate::paths::default_db_path()
}

/// Opens the default Mango database at [`default_db_path`].
pub fn open_default() -> Result<Database, String> {
    open_at(&default_db_path())
}

fn is_corrupt_db_error(err: &DatabaseError) -> bool {
    match err {
        DatabaseError::Storage(StorageError::Corrupted(_)) => true,
        DatabaseError::Storage(StorageError::Io(io_err)) => {
            io_err.kind() == std::io::ErrorKind::InvalidData
        }
        _ => false,
    }
}

/// Opens (or creates) a Mango database at `path` and ensures required tables exist.
pub fn open_at(path: &Path) -> Result<Database, String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create database directory {}: {e}", parent.display()))?;
    }
    let db = match Database::create(path) {
        Ok(d) => d,
        Err(first_err) if path.is_file() && is_corrupt_db_error(&first_err) => {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("mango.redb");
            let mut backup = path.with_file_name(format!("{file_name}.corrupt-{ts}"));
            let mut seq = 1u32;
            while backup.exists() {
                backup = path.with_file_name(format!("{file_name}.corrupt-{ts}-{seq}"));
                seq += 1;
            }
            log::warn!(
                "Mango db open failed ({first_err}); quarantining {} to {} and recreating",
                path.display(),
                backup.display()
            );
            if let Err(rename_err) = std::fs::rename(path, &backup) {
                return Err(format!(
                    "quarantine corrupt database {} to {}: {rename_err} (original error: {first_err})",
                    path.display(),
                    backup.display()
                ));
            }
            Database::create(path)
                .map_err(|e| format!("recreate redb database {}: {e}", path.display()))?
        }
        Err(first_err @ DatabaseError::UpgradeRequired(_)) => {
            return Err(format!(
                "database {} requires a schema upgrade ({first_err}); refusing to overwrite existing data",
                path.display()
            ));
        }
        Err(first_err) => {
            return Err(format!(
                "open redb database {}: {first_err}",
                path.display()
            ));
        }
    };
    let tx = db.begin_write().map_err(|e| e.to_string())?;
    {
        let _ = tx.open_table(SERIES_TABLE).map_err(|e| e.to_string())?;
        let _ = tx.open_table(SETTINGS_TABLE).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn open_at_quarantines_corrupt_db_and_recreates() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("mango.redb");
        std::fs::write(&db_path, vec![0xDEu8; 4096]).unwrap();

        let db = open_at(&db_path).expect("corrupt header db should be quarantined and recreated");
        drop(db);

        // Also corrupt an actual redb file's internal payload while preserving the magic header.
        let mut bytes = std::fs::read(&db_path).unwrap();
        for b in bytes.iter_mut().skip(64) {
            *b ^= 0xFF;
        }
        std::fs::write(&db_path, &bytes).unwrap();

        let db2 = open_at(&db_path).expect("corrupt body db should be quarantined and recreated");
        drop(db2);

        let backups: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("mango.redb.corrupt-")
            })
            .collect();
        assert_eq!(backups.len(), 2, "expected two .corrupt-* backup files");

        let reopened = open_at(&db_path).expect("recreated db should reopen cleanly");
        assert!(operations::get_all_series(&reopened).unwrap().is_empty());
    }

    #[test]
    fn open_at_does_not_quarantine_already_open_db() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("mango.redb");

        let live_db = open_at(&db_path).unwrap();
        let settings = models::AppSettings {
            language: "en-US".to_owned(),
            ..Default::default()
        };
        operations::save_settings(&live_db, &settings).unwrap();

        let err = open_at(&db_path).expect_err("second open while locked must fail");
        assert!(
            err.contains("open redb database"),
            "unexpected error: {err}"
        );

        let backups: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".corrupt-"))
            .collect();
        assert!(
            backups.is_empty(),
            "already-open healthy db must never be quarantined"
        );

        drop(live_db);
        let reopened = open_at(&db_path).unwrap();
        assert_eq!(
            operations::get_settings(&reopened).unwrap().language,
            "en-US"
        );
    }

    #[test]
    fn upgrade_required_is_not_classified_as_corrupt() {
        assert!(!is_corrupt_db_error(&DatabaseError::UpgradeRequired(1)));
        assert!(is_corrupt_db_error(&DatabaseError::Storage(
            StorageError::Corrupted("bad page".to_owned())
        )));
    }
}
