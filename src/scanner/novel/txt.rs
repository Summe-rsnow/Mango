//! Plain-text (`.txt`) novel encoding detection, chapter splitting, and scanning.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex_lite::Regex;

use crate::db::models::ChapterSummary;
use crate::novel::NovelBlock;
use crate::scanner::archive;

use super::{ScannedNovel, is_txt};

pub(super) static CHAPTER_HEADING_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:第[0-9一二三四五六七八九十百千万零〇两]+[章节卷回部篇集](?:\s.*|：.*|:.*|$)|(?:Chapter|CHAPTER|Prologue|Epilogue|Volume|Vol\.)\s*[0-9IVXLC]+.*|(?:序章|楔子|引子|尾声|终章|后记|番外)(?:\s.*|：.*|:.*|$))",
    )
    .expect("valid chapter regex")
});

/// Auto-detects text encoding (UTF-8 BOM, UTF-16LE/BE BOM, valid UTF-8, or GB18030 fallback).
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    let (cow, _, _) = encoding_rs::GB18030.decode(bytes);
    cow.into_owned()
}

fn decode_text_bytes_owned(bytes: Vec<u8>) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF])
        || bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0xFE, 0xFF])
    {
        return decode_text_bytes(&bytes);
    }
    match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(err) => {
            let raw = err.into_bytes();
            let (cow, _, _) = encoding_rs::GB18030.decode(&raw);
            cow.into_owned()
        }
    }
}

const MAX_TXT_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn read_text_file(path: &str) -> Result<String, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot read text file: {e}"))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("Cannot inspect text file: {e}"))?;
    if meta.len() > MAX_TXT_FILE_BYTES {
        return Err(crate::i18n::t(bento::bento_locale_untracked(), "ErrTxtTooLarge").to_owned());
    }
    let mut bytes = Vec::new();
    file.take(MAX_TXT_FILE_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read text file: {e}"))?;
    if bytes.len() as u64 > MAX_TXT_FILE_BYTES {
        return Err(crate::i18n::t(bento::bento_locale_untracked(), "ErrTxtTooLarge").to_owned());
    }
    Ok(decode_text_bytes_owned(bytes))
}

fn has_lone_cr(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\r' && bytes.get(i + 1) != Some(&b'\n') {
            return true;
        }
    }
    false
}

fn normalize_newlines_cow(raw: &str) -> std::borrow::Cow<'_, str> {
    if !has_lone_cr(raw) {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Splits plain text into `(title, body_lines)` chapters without duplicating the full buffer for `\n`/`\r\n`.
pub(super) fn split_txt_into_chapters(raw: &str, fallback_title: &str) -> Vec<(String, String)> {
    let re = &*CHAPTER_HEADING_RE;
    let normalized = normalize_newlines_cow(raw);
    let mut chapters: Vec<(String, String)> = Vec::new();
    let mut cur_title = String::new();
    let mut cur_body = String::new();

    for line in normalized.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim();
        if !trimmed.is_empty() && trimmed.chars().count() <= 64 && re.is_match(trimmed) {
            if !cur_body.trim().is_empty() || !cur_title.is_empty() {
                let title = if cur_title.is_empty() {
                    crate::i18n::t(bento::bento_locale_untracked(), "NovelPreface").to_owned()
                } else {
                    cur_title.clone()
                };
                chapters.push((title, cur_body.trim().to_owned()));
            }
            cur_title = trimmed.to_owned();
            cur_body.clear();
        } else {
            cur_body.push_str(line);
            cur_body.push('\n');
        }
    }

    if !cur_body.trim().is_empty() || !cur_title.is_empty() {
        let title = if cur_title.is_empty() {
            fallback_title.to_owned()
        } else {
            cur_title
        };
        chapters.push((title, cur_body.trim().to_owned()));
    }

    if chapters.is_empty() {
        return vec![(fallback_title.to_owned(), normalized.trim().to_owned())];
    }

    // If the entire file had no chapter headings and is very long, split into ~10,000-char parts.
    if chapters.len() == 1 && chapters[0].1.chars().count() > 14_000 {
        let full = std::mem::take(&mut chapters[0].1);
        chapters.clear();
        let mut part_idx = 1usize;
        let mut buf = String::new();
        let mut chars = 0usize;
        for line in full.lines() {
            buf.push_str(line);
            buf.push('\n');
            chars += line.chars().count();
            if chars >= 10_000 {
                chapters.push((
                    format!("{fallback_title} ({part_idx})"),
                    buf.trim().to_owned(),
                ));
                buf.clear();
                chars = 0;
                part_idx += 1;
            }
        }
        if !buf.trim().is_empty() {
            chapters.push((
                format!("{fallback_title} ({part_idx})"),
                buf.trim().to_owned(),
            ));
        }
    }

    chapters
}

fn load_txt_chapter_at(
    raw: &str,
    fallback_title: &str,
    target_idx: usize,
) -> Option<(String, String)> {
    let re = &*CHAPTER_HEADING_RE;
    let normalized = normalize_newlines_cow(raw);
    let mut heading_count = 0usize;
    let mut ch_idx = 0usize;
    let mut cur_title = String::new();
    let mut has_content = false;
    let mut target_body = String::new();
    let mut found: Option<(String, String)> = None;

    for line in normalized.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim();
        if !trimmed.is_empty() && trimmed.chars().count() <= 64 && re.is_match(trimmed) {
            heading_count += 1;
            if has_content || !cur_title.is_empty() {
                if ch_idx == target_idx {
                    let title = if cur_title.is_empty() {
                        crate::i18n::t(bento::bento_locale_untracked(), "NovelPreface").to_owned()
                    } else {
                        cur_title.clone()
                    };
                    found = Some((title, target_body.trim().to_owned()));
                    break;
                }
                ch_idx += 1;
            }
            cur_title.clear();
            cur_title.push_str(trimmed);
            has_content = false;
            target_body.clear();
        } else {
            if !trimmed.is_empty() {
                has_content = true;
            }
            if ch_idx == target_idx {
                target_body.push_str(line);
                target_body.push('\n');
            }
        }
    }

    if found.is_none() && (has_content || !cur_title.is_empty()) && ch_idx == target_idx {
        let title = if cur_title.is_empty() {
            fallback_title.to_owned()
        } else {
            cur_title
        };
        found = Some((title, target_body.trim().to_owned()));
    }

    if let Some((title, body)) = found {
        // Only chunk when the entire file had zero headings (single unheaded block).
        if ch_idx == 0 && heading_count == 0 && body.chars().count() > 14_000 {
            let mut part_idx = 0usize;
            let mut buf = String::new();
            let mut chars = 0usize;
            for line in body.lines() {
                buf.push_str(line);
                buf.push('\n');
                chars += line.chars().count();
                if chars >= 10_000 {
                    if part_idx == target_idx {
                        return Some((
                            format!("{fallback_title} ({})", part_idx + 1),
                            buf.trim().to_owned(),
                        ));
                    }
                    buf.clear();
                    chars = 0;
                    part_idx += 1;
                }
            }
            if !buf.trim().is_empty() && part_idx == target_idx {
                return Some((
                    format!("{fallback_title} ({})", part_idx + 1),
                    buf.trim().to_owned(),
                ));
            }
            return None;
        }
        return Some((title, body));
    }

    if heading_count == 0 && normalized.trim().is_empty() && target_idx == 0 {
        return Some((fallback_title.to_owned(), String::new()));
    }
    // Single-chapter unheaded file split into ~10,000-char parts for `target_idx > 0`.
    if ch_idx == 0 && heading_count == 0 && target_idx > 0 {
        return split_txt_into_chapters(&normalized, fallback_title)
            .into_iter()
            .nth(target_idx);
    }
    None
}

pub(super) fn plain_text_to_blocks(title: Option<&str>, body: &str) -> Vec<NovelBlock> {
    let mut blocks = Vec::new();
    let mut offset = 0usize;
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        blocks.push(NovelBlock::Heading {
            text: t.trim().to_owned(),
            char_offset: offset,
        });
        offset += t.chars().count();
    }
    for line in body.lines() {
        let trimmed = line.trim().trim_start_matches('\u{3000}').trim();
        if trimmed.is_empty() {
            continue;
        }
        let len = trimmed.chars().count();
        blocks.push(NovelBlock::Paragraph {
            text: trimmed.to_owned(),
            char_offset: offset,
        });
        offset += len;
    }
    blocks
}

pub(super) fn load_txt_part(txt_path: &str, idx_str: &str) -> Result<Vec<NovelBlock>, String> {
    let idx: usize = idx_str
        .parse()
        .map_err(|_| "Invalid TXT chapter index".to_owned())?;
    let raw = read_text_file(txt_path)?;
    let fallback_name = Path::new(txt_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Novel");
    let (title, body) = load_txt_chapter_at(&raw, fallback_name, idx)
        .ok_or_else(|| format!("TXT chapter index {idx} out of range"))?;
    Ok(plain_text_to_blocks(Some(&title), &body))
}

/// Scans a single `.txt` file into a [`ScannedNovel`].
pub fn scan_txt_file(txt_path: &str) -> Option<ScannedNovel> {
    let raw = read_text_file(txt_path).ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    let name = Path::new(txt_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Novel")
        .to_owned();
    let parts = split_txt_into_chapters(&raw, &name);
    let chapters = parts
        .into_iter()
        .enumerate()
        .map(|(idx, (title, body))| ChapterSummary {
            name: title,
            path: format!("{txt_path}::txt::{idx}"),
            images: Vec::new(),
            image_count: body.chars().count().max(1) as u32,
        })
        .collect();
    Some(ScannedNovel {
        name,
        author: None,
        summary: None,
        cover_path: None,
        chapters,
    })
}

/// Scans a directory containing `.txt` chapter files into a [`ScannedNovel`].
pub fn scan_txt_folder(dir: &str) -> Option<ScannedNovel> {
    let dir_path = Path::new(dir);
    let entries: Vec<PathBuf> = std::fs::read_dir(dir_path)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();

    let mut txts: Vec<PathBuf> = entries
        .iter()
        .filter(|p| p.is_file() && is_txt(p.to_str().unwrap_or("")))
        .cloned()
        .collect();
    if txts.is_empty() {
        return None;
    }
    crate::scanner::natural_sort_by_key(&mut txts, |p| {
        p.file_stem().and_then(|s| s.to_str()).unwrap_or("")
    });

    let cover = entries
        .iter()
        .find(|p| {
            p.is_file()
                && archive::is_image(p.to_str().unwrap_or(""))
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("cover"))
        })
        .or_else(|| {
            entries
                .iter()
                .find(|p| p.is_file() && archive::is_image(p.to_str().unwrap_or("")))
        })
        .and_then(|p| p.to_str().map(str::to_owned));

    let chapters: Vec<ChapterSummary> = txts
        .into_iter()
        .filter_map(|p| {
            let p_str = p.to_str()?.to_owned();
            let title = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Chapter")
                .to_owned();
            let char_count = std::fs::metadata(&p)
                .map(|m| (m.len() / 2).max(1) as u32)
                .unwrap_or(1);
            Some(ChapterSummary {
                name: title,
                path: p_str,
                images: Vec::new(),
                image_count: char_count,
            })
        })
        .collect();

    if chapters.is_empty() {
        return None;
    }

    let name = dir_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Novel")
        .to_owned();

    Some(ScannedNovel {
        name,
        author: None,
        summary: None,
        cover_path: cover,
        chapters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_txt_chapter_at_matches_split_for_headed_preface_and_chunked_txt() {
        let headed = "前言\r\n引文。\r\n第一章 开端\r正文一。\r第二章 转折\r\n正文二。";
        let expected = split_txt_into_chapters(headed, "书名");
        assert_eq!(expected.len(), 3);
        for (idx, exp) in expected.iter().enumerate() {
            assert_eq!(load_txt_chapter_at(headed, "书名", idx).as_ref(), Some(exp));
        }
        assert_eq!(load_txt_chapter_at(headed, "书名", 3), None);

        // Preface + exactly 1 heading must NOT trigger unheaded chunking.
        let preface_plus_one = format!("引子\n{}\n第一章 唯一\n正文", "甲".repeat(15_000));
        let exp2 = split_txt_into_chapters(&preface_plus_one, "书名");
        assert_eq!(exp2.len(), 2);
        assert_eq!(
            load_txt_chapter_at(&preface_plus_one, "书名", 0).as_ref(),
            Some(&exp2[0])
        );
        assert_eq!(
            load_txt_chapter_at(&preface_plus_one, "书名", 1).as_ref(),
            Some(&exp2[1])
        );

        // Unheaded long file chunks cleanly across parts.
        let unheaded = "这一行用来测试无标题长文本自动切分章节。\n".repeat(1_000);
        let exp3 = split_txt_into_chapters(&unheaded, "长文");
        assert!(exp3.len() >= 2);
        for (idx, exp) in exp3.iter().enumerate() {
            assert_eq!(
                load_txt_chapter_at(&unheaded, "长文", idx).as_ref(),
                Some(exp)
            );
        }
    }
}
