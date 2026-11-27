//! Image source resolution for disk comic pages and CBZ/ZIP archive entries.
//!
//! Verified against `nsh-core 0.7.1` (`src/image/loader.rs`, `src/core/mod.rs`):
//! - `nsh_core::image::loader::resolve` handles absolute OS file paths (`Path::is_absolute()`)
//!   and `file://` URIs directly into `Location::File`, as well as `data:` URIs into `Location::Data`.
//! - `nsh-core` lays out `Image` nodes with `Length::Auto` along an axis using `ImageSrc::size`
//!   (`LeafContext::Image(Some(natural))`), falling back to `0 × 0` when `ImageSrc::size` is `None`.
//!   Therefore every resolved `ImageSrc` carries its parsed natural pixel dimensions via
//!   `.size(size(px(w), px(h)))`.
//! - Archive entries (`archive_path::inner_path`) are extracted, checked for size (`<= 50 MiB`),
//!   measured via `imagesize::blob_size`, MIME-detected (with `\x89PNG` magic), base64-encoded into
//!   `data:` URIs, and kept alongside their dimensions in a bounded LRU cache.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::LazyLock;

use base64::Engine;
use nsh_core::element::ImageSrc;
use nsh_core::geometry::{px, size};
use parking_lot::Mutex;

use crate::scanner::archive;

/// Maximum allowed single image payload (50 MiB).
pub const MAX_IMAGE_SIZE: u64 = 50 * 1024 * 1024;

const FALLBACK_PAGE_SIZE: (f32, f32) = (800.0, 1200.0);
const CACHE_MAX_ENTRIES: usize = 96;
const CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone)]
struct CachedArchiveImage {
    data_url: String,
    width: f32,
    height: f32,
}

struct ArchiveLruCache {
    entries: HashMap<String, CachedArchiveImage>,
    order: VecDeque<String>,
    total_bytes: usize,
}

impl ArchiveLruCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: &str) -> Option<CachedArchiveImage> {
        let val = self.entries.get(key)?.clone();
        self.touch(key);
        Some(val)
    }

    fn insert(&mut self, key: String, value: CachedArchiveImage) {
        let new_len = value.data_url.len();
        if new_len > CACHE_MAX_BYTES {
            return;
        }
        if let Some(old) = self.entries.insert(key.clone(), value) {
            self.total_bytes = self.total_bytes.saturating_sub(old.data_url.len());
        }
        self.total_bytes += new_len;
        self.touch(&key);
        self.evict();
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_owned());
    }

    fn evict(&mut self) {
        while self.entries.len() > CACHE_MAX_ENTRIES || self.total_bytes > CACHE_MAX_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.data_url.len());
            }
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
    }
}

static ARCHIVE_CACHE: LazyLock<Mutex<ArchiveLruCache>> =
    LazyLock::new(|| Mutex::new(ArchiveLruCache::new()));

/// Infers an image MIME type from magic bytes.
pub fn mime_from_bytes(data: &[u8]) -> &'static str {
    if data.starts_with(b"\x89PNG") {
        return "image/png";
    }
    if data.starts_with(b"GIF8") {
        return "image/gif";
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return "image/webp";
    }
    if data.starts_with(b"BM") {
        return "image/bmp";
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "image/jpeg";
    }
    "image/jpeg"
}

/// Encodes raw image bytes into a `data:<mime>;base64,...` URI.
pub fn to_data_url(data: &[u8]) -> String {
    let mime = mime_from_bytes(data);
    let b64 = base64::engine::general_purpose::STANDARD.encode(data);
    format!("data:{mime};base64,{b64}")
}

fn sanitize_dims(dim: imagesize::ImageSize) -> (f32, f32) {
    let w = (dim.width as f32).clamp(1.0, 32768.0);
    let h = (dim.height as f32).clamp(1.0, 32768.0);
    if w.is_finite() && h.is_finite() {
        (w, h)
    } else {
        FALLBACK_PAGE_SIZE
    }
}

fn dimensions_from_file(path: &Path) -> (f32, f32) {
    imagesize::size(path)
        .map(sanitize_dims)
        .unwrap_or(FALLBACK_PAGE_SIZE)
}

fn dimensions_from_bytes(data: &[u8]) -> (f32, f32) {
    imagesize::blob_size(data)
        .map(sanitize_dims)
        .unwrap_or(FALLBACK_PAGE_SIZE)
}

fn clean_canonical_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    #[cfg(windows)]
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        let bytes = stripped.as_bytes();
        if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return stripped.to_owned();
        }
    }
    raw.into_owned()
}

/// Resolves a comic page or cover path (`disk_path` or `archive_path::inner_path`) into an NSH [`ImageSrc`]
/// populated with natural dimensions for layout sizing.
pub fn load_image_src(path: &str) -> Result<ImageSrc, String> {
    if path.trim().is_empty() {
        return Err("Empty image path".to_owned());
    }

    if let Some((archive_path, inner_path)) = path.split_once("::") {
        if let Some(cached) = ARCHIVE_CACHE.lock().get(path) {
            return Ok(ImageSrc::from(cached.data_url)
                .size(size(px(cached.width), px(cached.height))));
        }
        let data = archive::read_archive_image(archive_path, inner_path)?;
        if data.len() as u64 > MAX_IMAGE_SIZE {
            return Err(format!(
                "Image too large ({} MB, max {} MB)",
                data.len() / (1024 * 1024),
                MAX_IMAGE_SIZE / (1024 * 1024)
            ));
        }
        let (width, height) = dimensions_from_bytes(&data);
        let data_url = to_data_url(&data);
        ARCHIVE_CACHE.lock().insert(
            path.to_owned(),
            CachedArchiveImage {
                data_url: data_url.clone(),
                width,
                height,
            },
        );
        return Ok(ImageSrc::from(data_url).size(size(px(width), px(height))));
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

/// Clears the bounded archive data-URI LRU cache.
pub fn clear_cache() {
    ARCHIVE_CACHE.lock().clear();
}

/// Returns the number of cached archive image data URIs.
pub fn cache_len() -> usize {
    ARCHIVE_CACHE.lock().entries.len()
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn detects_magic_bytes_including_png() {
        assert_eq!(mime_from_bytes(b"\x89PNG\r\n\x1a\nxxxx"), "image/png");
        assert_eq!(mime_from_bytes(b"\xFF\xD8\xFF\xE0"), "image/jpeg");
        assert_eq!(mime_from_bytes(b"GIF89a"), "image/gif");
        assert_eq!(mime_from_bytes(b"RIFF\x00\x00\x00\x00WEBP"), "image/webp");
        assert_eq!(mime_from_bytes(b"BM\x00\x00"), "image/bmp");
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

        clear_cache();
        assert_eq!(cache_len(), 0);
    }

    #[test]
    fn lru_cache_evicts_oldest_when_over_capacity() {
        let mut cache = ArchiveLruCache::new();
        for i in 0..(CACHE_MAX_ENTRIES + 10) {
            cache.insert(
                format!("k{i}"),
                CachedArchiveImage {
                    data_url: format!("v{i}"),
                    width: 100.0,
                    height: 150.0,
                },
            );
        }
        assert_eq!(cache.entries.len(), CACHE_MAX_ENTRIES);
        assert!(cache.get("k0").is_none());
        assert!(cache.get(&format!("k{}", CACHE_MAX_ENTRIES + 9)).is_some());
    }
}
