//! Embedded `redb` persistence layer for series metadata, reading progress, and settings.

pub mod models;
pub mod operations;

use std::path::{Path, PathBuf};

use redb::Database;

use self::models::{SERIES_TABLE, SETTINGS_TABLE};

/// Default database path via [`crate::paths::default_db_path`].
pub fn default_db_path() -> PathBuf {
    crate::paths::default_db_path()
}

/// Opens the default Mango database at [`default_db_path`].
pub fn open_default() -> Result<Database, String> {
    open_at(&default_db_path())
}

/// Opens (or creates) a Mango database at `path` and ensures required tables exist.
pub fn open_at(path: &Path) -> Result<Database, String> {
    let db = mochi::db_support::open_or_quarantine_db(path, "Mango")?;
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
            err.contains("open Mango redb database"),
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
        use redb::{DatabaseError, StorageError};
        assert!(!mochi::db_support::is_corrupt_db_error(
            &DatabaseError::UpgradeRequired(1)
        ));
        assert!(mochi::db_support::is_corrupt_db_error(
            &DatabaseError::Storage(StorageError::Corrupted("bad page".to_owned()))
        ));
    }
}
