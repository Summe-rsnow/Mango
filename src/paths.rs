//! Cross-platform storage path resolution for Mango.
//!
//! Centralizing data, library, and saved-page directories here ensures desktop
//! platforms (`LOCALAPPDATA` / `dirs`) and mobile targets (Android `HOME` / `filesDir`)
//! share a single source of truth.

use std::path::PathBuf;

/// Root application data directory (`mango.redb` lives here).
pub fn data_dir() -> PathBuf {
    #[cfg(not(target_os = "android"))]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(std::env::temp_dir);
        base.join("Mango")
    }
    #[cfg(target_os = "android")]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/data/com.xcmm.mango/files"))
            .join("Mango")
    }
}

/// Default `redb` database file (`mango.redb`) inside [`data_dir`].
pub fn default_db_path() -> PathBuf {
    data_dir().join("mango.redb")
}

/// Default managed local library directory used for imported books (`.cbz`, `.zip`, `.epub`, `.txt`).
pub fn default_library_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        data_dir().join("library")
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::document_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(std::env::temp_dir)
            .join("MangoLibrary")
    }
}

/// Fallback directory for saved comic pages when external Pictures storage is unavailable.
pub fn saved_pages_dir() -> PathBuf {
    data_dir().join("saved_pages")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_paths_have_expected_leaf_names() {
        let data = data_dir();
        assert_eq!(data.file_name().and_then(|s| s.to_str()), Some("Mango"));

        let db = default_db_path();
        assert_eq!(db.parent(), Some(data.as_path()));
        assert_eq!(db.file_name().and_then(|s| s.to_str()), Some("mango.redb"));

        let saved = saved_pages_dir();
        assert_eq!(saved.parent(), Some(data.as_path()));
        assert_eq!(
            saved.file_name().and_then(|s| s.to_str()),
            Some("saved_pages")
        );

        let lib = default_library_dir();
        #[cfg(target_os = "android")]
        assert_eq!(lib, data.join("library"));
        #[cfg(not(target_os = "android"))]
        assert_eq!(
            lib.file_name().and_then(|s| s.to_str()),
            Some("MangoLibrary")
        );
    }
}
