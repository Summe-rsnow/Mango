//! Archive (CBZ / ZIP) image listing and extraction support.

use std::io::Read;

use crate::image_loader::MAX_IMAGE_SIZE;

const IMAGE_EXTS: [&str; 8] = [
    ".jpg", ".jpeg", ".png", ".gif", ".bmp", ".tiff", ".tif", ".webp",
];

const INITIAL_ALLOC_CAP: usize = 1024 * 1024;

/// Returns `true` when `path` is a supported archive extension (`.cbz` or `.zip`).
pub fn is_archive(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".cbz") || lower.ends_with(".zip")
}

/// Returns `true` when `name` ends with a supported comic image extension.
pub fn is_image(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    IMAGE_EXTS.iter().any(|ext| lower.ends_with(ext))
}

/// Reads at most `max_bytes` from `reader`, capping initial buffer allocation to avoid
/// OOM / zip-bomb DoS when an untrusted archive header declares an inflated `declared_size`.
pub(crate) fn read_bounded<R: Read>(
    reader: R,
    declared_size: u64,
    max_bytes: u64,
) -> Result<Vec<u8>, String> {
    let cap = (declared_size.min(max_bytes) as usize).min(INITIAL_ALLOC_CAP);
    let mut data = Vec::with_capacity(cap);
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|e| format!("Read error: {e}"))?;
    if data.len() as u64 > max_bytes {
        return Err(format!(
            "Archive entry exceeds maximum allowed size ({} MB)",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(data)
}

/// Lists image entries inside a ZIP/CBZ archive, sorted in natural order.
pub fn list_archive_images(archive_path: &str) -> Result<Vec<String>, String> {
    let file =
        std::fs::File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid archive: {e}"))?;

    let mut images: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Archive read error: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let Ok(name) = entry.name() else {
            continue;
        };
        let name = name.into_owned();
        if is_image(&name) && !name.starts_with("__MACOSX") && !name.starts_with('.') {
            images.push(name);
        }
    }
    images.sort_by(|a, b| super::natural_cmp(a, b));
    Ok(images)
}

/// Reads the raw bytes of `inner_path` from `archive_path`, bounded by [`MAX_IMAGE_SIZE`].
pub fn read_archive_image(archive_path: &str, inner_path: &str) -> Result<Vec<u8>, String> {
    let file =
        std::fs::File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid archive: {e}"))?;

    let normalized = inner_path.replace('\\', "/");
    let entry = archive
        .by_name(&normalized)
        .map_err(|e| format!("Entry not found in archive: {e}"))?;
    let declared_size = entry.size();
    read_bounded(entry, declared_size, MAX_IMAGE_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    #[test]
    fn read_bounded_rejects_oversized_payload_and_caps_inflated_header_size() {
        let small = vec![0xABu8; 64];
        let ok = read_bounded(Cursor::new(&small), u64::MAX, 1024).expect("small stream fits");
        assert_eq!(ok.len(), 64);

        let too_big = vec![0xCDu8; 1025];
        let err = read_bounded(Cursor::new(&too_big), 10, 1024).unwrap_err();
        assert!(err.contains("exceeds maximum allowed size"));
    }

    #[test]
    fn read_archive_image_rejects_zip_entry_above_max_image_size() {
        let dir = tempfile::tempdir().unwrap();
        let cbz_path = dir.path().join("bomb.cbz");
        {
            let file = std::fs::File::create(&cbz_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("01.png", SimpleFileOptions::default())
                .unwrap();
            let chunk = vec![0u8; 1024 * 1024];
            let total_mb = (MAX_IMAGE_SIZE / (1024 * 1024)) + 1;
            for _ in 0..total_mb {
                zip.write_all(&chunk).unwrap();
            }
            zip.finish().unwrap();
        }
        let err = read_archive_image(cbz_path.to_str().unwrap(), "01.png").unwrap_err();
        assert!(err.contains("exceeds maximum allowed size"));
    }
}
