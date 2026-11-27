//! Archive (CBZ / ZIP) image listing and extraction support.

use std::io::Read;

const IMAGE_EXTS: [&str; 8] = [
    ".jpg", ".jpeg", ".png", ".gif", ".bmp", ".tiff", ".tif", ".webp",
];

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
        let name = entry.name().to_owned();
        if is_image(&name) && !name.starts_with("__MACOSX") && !name.starts_with('.') {
            images.push(name);
        }
    }
    images.sort_by(|a, b| super::natural_cmp(a, b));
    Ok(images)
}

/// Reads the raw bytes of `inner_path` from `archive_path`.
pub fn read_archive_image(archive_path: &str, inner_path: &str) -> Result<Vec<u8>, String> {
    let file =
        std::fs::File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid archive: {e}"))?;

    let normalized = inner_path.replace('\\', "/");
    let mut entry = archive
        .by_name(&normalized)
        .map_err(|e| format!("Entry not found in archive: {e}"))?;

    let mut data = Vec::with_capacity(entry.size() as usize);
    entry
        .read_to_end(&mut data)
        .map_err(|e| format!("Read error: {e}"))?;
    Ok(data)
}
