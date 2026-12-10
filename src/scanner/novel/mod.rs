//! Local novel scanner and chapter content parser (`.epub` and `.txt`).
//!
//! Supported layouts:
//! - Single `.epub` file (parses `container.xml`, OPF metadata/manifest/spine, NCX/NAV titles,
//!   embedded cover, and inline illustrations via `epub_path::inner_path` compatible with `image_loader`)
//! - Single `.txt` file (auto-detects UTF-8 / UTF-16 / GB18030 encoding and splits chapters via regex)
//! - Folder of `.txt` files (each `.txt` file is a chapter, sorted naturally; optional `cover.*`)

mod epub;
mod txt;
mod xhtml;

#[cfg(test)]
mod tests;

use std::path::Path;

use crate::db::models::ChapterSummary;
use crate::novel::NovelBlock;

pub use epub::scan_epub_file;
pub use txt::{decode_text_bytes, scan_txt_file, scan_txt_folder};

/// Metadata extracted when scanning a local novel (`.epub`, `.txt`, or `.txt` folder).
#[derive(Debug, Clone, Default)]
pub struct ScannedNovel {
    pub name: String,
    pub author: Option<String>,
    pub summary: Option<String>,
    pub cover_path: Option<String>,
    pub chapters: Vec<ChapterSummary>,
}

pub fn is_epub(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".epub")
}

pub fn is_txt(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".txt")
}

pub fn is_novel_file(path: &str) -> bool {
    is_epub(path) || is_txt(path)
}

/// Loads structured [`NovelBlock`]s for a local novel chapter path:
/// - `{epub_path}::epub::{idx}::{href1}|{href2}|...`
/// - `{txt_path}::txt::{idx}`
/// - `{file.txt}`
pub fn load_novel_chapter(chapter_path: &str) -> Result<Vec<NovelBlock>, String> {
    if let Some((epub_path, rest)) = chapter_path.split_once("::epub::") {
        return epub::load_epub_chapter(epub_path, rest);
    }

    if let Some((txt_path, idx_str)) = chapter_path.split_once("::txt::") {
        return txt::load_txt_part(txt_path, idx_str);
    }

    let raw = txt::read_text_file(chapter_path)?;
    let title = Path::new(chapter_path)
        .file_stem()
        .and_then(|s| s.to_str());
    Ok(txt::plain_text_to_blocks(title, &raw))
}
