//! Image source resolution for disk comic pages and CBZ/ZIP archive entries.
//!
//! Delegates bounded LRU caching, magic-byte MIME detection, dimension parsing,
//! and base64 data-URI encoding to [`mochi::image_cache`].

use std::path::Path;
use std::sync::LazyLock;

use mochi::image_cache::{
    cached_image_from_bytes, clean_canonical_path, dimensions_from_file, ImageLruCache,
};
pub use mochi::image_cache::{mime_from_bytes, to_data_url, MAX_IMAGE_SIZE};
pub use mochi::ImageCacheStats;
use nsh_core::element::ImageSrc;
use nsh_core::geometry::{px, size};
use parking_lot::Mutex;

use crate::scanner::archive;

const CACHE_MAX_ENTRIES: usize = 96;
const CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
const CACHE_MAX_DECODED_BYTES: usize = 256 * 1024 * 1024;

static ARCHIVE_CACHE: LazyLock<Mutex<ImageLruCache>> = LazyLock::new(|| {
    Mutex::new(ImageLruCache::with_decoded_budget(
        CACHE_MAX_ENTRIES,
        CACHE_MAX_BYTES,
        CACHE_MAX_DECODED_BYTES,
    ))
});

/// Resolves a comic page or cover path (`disk_path` or `archive_path::inner_path`) into an NSH [`ImageSrc`]
/// populated with natural dimensions for layout sizing.
pub fn load_image_src(path: &str) -> Result<ImageSrc, String> {
    if path.trim().is_empty() {
        return Err("Empty image path".to_owned());
    }

    if let Some((archive_path, inner_path)) = path.split_once("::") {
        if let Some(cached) = ARCHIVE_CACHE.lock().get(path) {
            return Ok(cached.to_image_src());
        }
        let data = archive::read_archive_image(archive_path, inner_path)?;
        if data.len() as u64 > MAX_IMAGE_SIZE {
            return Err(format!(
                "Image too large ({} MB, max {} MB)",
                data.len() / (1024 * 1024),
                MAX_IMAGE_SIZE / (1024 * 1024)
            ));
        }
        let cached = cached_image_from_bytes(&data);
        let src = cached.to_image_src();
        ARCHIVE_CACHE.lock().insert(path.to_owned(), cached);
        return Ok(src);
    }

    let canonical = Path::new(path)
        .canonicalize()
        .map_err(|_| format!("Invalid image path: {path}"))?;
    let meta =
        std::fs::metadata(&canonical).map_err(|_| format!("Image not found: {path}"))?;
    if !meta.is_file() {
        return Err(format!("Image path is not a file: {path}"));
    }
    if meta.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "Image too large ({} MB, max {} MB)",
            meta.len() / (1024 * 1024),
            MAX_IMAGE_SIZE / (1024 * 1024)
        ));
    }

    let (width, height) = dimensions_from_file(&canonical);
    Ok(ImageSrc::from(clean_canonical_path(&canonical)).size(size(px(width), px(height))))
}

/// Reads raw image bytes from a local disk path or `archive_path::inner_path` entry.
pub fn read_image_bytes(path: &str) -> Result<Vec<u8>, String> {
    if path.trim().is_empty() {
        return Err("Empty image path".to_owned());
    }
    if let Some((archive_path, inner_path)) = path.split_once("::") {
        let data = archive::read_archive_image(archive_path, inner_path)?;
        if data.len() as u64 > MAX_IMAGE_SIZE {
            return Err(format!(
                "Image too large ({} MB, max {} MB)",
                data.len() / (1024 * 1024),
                MAX_IMAGE_SIZE / (1024 * 1024)
            ));
        }
        return Ok(data);
    }
    let canonical = Path::new(path)
        .canonicalize()
        .map_err(|_| format!("Invalid image path: {path}"))?;
    let meta =
        std::fs::metadata(&canonical).map_err(|_| format!("Image not found: {path}"))?;
    if !meta.is_file() {
        return Err(format!("Image path is not a file: {path}"));
    }
    if meta.len() > MAX_IMAGE_SIZE {
        return Err(format!(
            "Image too large ({} MB, max {} MB)",
            meta.len() / (1024 * 1024),
            MAX_IMAGE_SIZE / (1024 * 1024)
        ));
    }
    std::fs::read(&canonical).map_err(|e| format!("Failed to read image: {e}"))
}

/// Clears the bounded archive data-URI LRU cache.
pub fn clear_cache() {
    ARCHIVE_CACHE.lock().clear();
}

/// Trims the archive image cache down to one-third of its current footprint on backgrounding.
pub fn trim_on_background() {
    ARCHIVE_CACHE.lock().trim_fraction(1, 3);
}

/// Returns a snapshot of current archive cache entries, encoded bytes, and estimated decoded RGBA bytes.
pub fn cache_stats() -> ImageCacheStats {
    ARCHIVE_CACHE.lock().stats()
}

/// Returns the number of cached archive image data URIs.
pub fn cache_len() -> usize {
    ARCHIVE_CACHE.lock().len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mochi::image_cache::dimensions_from_bytes;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn minimal_png_header(w: u32, h: u32) -> Vec<u8> {
        let mut buf = Vec::from(&b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"[..]);
        buf.extend_from_slice(&w.to_be_bytes());
        buf.extend_from_slice(&h.to_be_bytes());
        buf.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        buf
    }

    #[test]
    fn loads_disk_and_archive_images_with_dimensions_and_lru_cache() {
        clear_cache();
        let dir = tempdir().unwrap();

        let disk_img = dir.path().join("page1.png");
        std::fs::write(&disk_img, minimal_png_header(640, 960)).unwrap();
        let disk_src = load_image_src(&disk_img.to_string_lossy()).unwrap();
        assert!(!disk_src.is_empty());
        assert_eq!(dimensions_from_file(&disk_img), (640.0, 960.0));

        let cbz_path = dir.path().join("vol1.cbz");
        let archive_bytes = minimal_png_header(800, 1280);
        {
            let file = std::fs::File::create(&cbz_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("01.png", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&archive_bytes).unwrap();
            zip.finish().unwrap();
        }

        let archive_key = format!("{}::01.png", cbz_path.to_string_lossy());
        let src = load_image_src(&archive_key).unwrap();
        assert!(!src.is_empty());
        assert_eq!(dimensions_from_bytes(&archive_bytes), (800.0, 1280.0));
        assert_eq!(cache_len(), 1);
        let src2 = load_image_src(&archive_key).unwrap();
        assert_eq!(src, src2);
        assert_eq!(cache_len(), 1);

        assert_eq!(
            read_image_bytes(&disk_img.to_string_lossy()).unwrap(),
            minimal_png_header(640, 960)
        );
        assert_eq!(read_image_bytes(&archive_key).unwrap(), archive_bytes);

        clear_cache();
        assert_eq!(cache_len(), 0);
    }
}
