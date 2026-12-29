//! Image source resolution for disk comic pages and CBZ/ZIP archive entries.
//!
//! Delegates bounded LRU caching (`BoundedImageCache`), magic-byte MIME detection,
//! local disk loading, and base64 data-URI encoding to [`mochi::image_cache`].

use std::path::Path;
use std::sync::LazyLock;

pub use mochi::ImageCacheStats;
use mochi::image_cache::{
    BoundedImageCache, cached_image_from_bytes, load_local_file_image_src, read_local_file_bytes,
};
pub use mochi::image_cache::{MAX_IMAGE_SIZE, mime_from_bytes, to_data_url};
use nsh_core::element::ImageSrc;

use crate::scanner::archive;

static ARCHIVE_CACHE: LazyLock<BoundedImageCache> = LazyLock::new(BoundedImageCache::standard);

/// Resolves a comic page or cover path (`disk_path` or `archive_path::inner_path`) into an NSH [`ImageSrc`]
/// populated with natural dimensions for layout sizing, alongside its estimated encoded byte cost.
pub fn load_image_src_with_size(path: &str) -> Result<(ImageSrc, usize), String> {
    if path.trim().is_empty() {
        return Err("Empty image path".to_owned());
    }

    if let Some((archive_path, inner_path)) = path.split_once("::") {
        if let Some(cached) = ARCHIVE_CACHE.get(path) {
            let cost = cached.data_url.len().max(1);
            return Ok((cached.to_image_src(), cost));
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
        let cost = cached.data_url.len().max(1);
        let src = cached.to_image_src();
        ARCHIVE_CACHE.insert(path.to_owned(), cached);
        return Ok((src, cost));
    }

    let src = load_local_file_image_src(Path::new(path))?;
    Ok((src, path.len().saturating_add(256)))
}

/// Resolves a comic page or cover path (`disk_path` or `archive_path::inner_path`) into an NSH [`ImageSrc`]
/// populated with natural dimensions for layout sizing.
pub fn load_image_src(path: &str) -> Result<ImageSrc, String> {
    load_image_src_with_size(path).map(|(src, _)| src)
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
    read_local_file_bytes(Path::new(path))
}

/// Clears the bounded archive data-URI LRU cache.
pub fn clear_cache() {
    ARCHIVE_CACHE.clear();
}

/// Trims the archive image cache down to one-third of its current footprint on backgrounding.
pub fn trim_on_background() {
    ARCHIVE_CACHE.trim_on_background();
}

/// Returns a snapshot of current archive cache entries, encoded bytes, and estimated decoded RGBA bytes.
pub fn cache_stats() -> ImageCacheStats {
    ARCHIVE_CACHE.stats()
}

/// Returns the number of cached archive image data URIs.
pub fn cache_len() -> usize {
    ARCHIVE_CACHE.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mochi::image_cache::{dimensions_from_bytes, dimensions_from_file};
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
