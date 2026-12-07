//! Local novel scanner and chapter content parser (`.epub` and `.txt`).
//!
//! Supported layouts:
//! - Single `.epub` file (parses `container.xml`, OPF metadata/manifest/spine, NCX/NAV titles,
//!   embedded cover, and inline illustrations via `epub_path::inner_path` compatible with `image_loader`)
//! - Single `.txt` file (auto-detects UTF-8 / UTF-16 / GB18030 encoding and splits chapters via regex)
//! - Folder of `.txt` files (each `.txt` file is a chapter, sorted naturally; optional `cover.*`)

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use regex_lite::Regex;

use crate::db::models::ChapterSummary;
use crate::novel::NovelBlock;
use crate::scanner::archive;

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

fn read_text_file(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read text file: {e}"))?;
    Ok(decode_text_bytes(&bytes))
}

fn chapter_heading_regex() -> Regex {
    Regex::new(
        r"^(?:第[0-9一二三四五六七八九十百千万零〇两]+[章节卷回部篇集](?:\s.*|：.*|:.*|$)|(?:Chapter|CHAPTER|Prologue|Epilogue|Volume|Vol\.)\s*[0-9IVXLC]+.*|(?:序章|楔子|引子|尾声|终章|后记|番外)(?:\s.*|：.*|:.*|$))",
    )
    .expect("valid chapter regex")
}

/// Splits plain text into `(title, body_lines)` chapters.
fn split_txt_into_chapters(raw: &str, fallback_title: &str) -> Vec<(String, String)> {
    let re = chapter_heading_regex();
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut chapters: Vec<(String, String)> = Vec::new();
    let mut cur_title = String::new();
    let mut cur_body = String::new();

    for line in normalized.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() && trimmed.chars().count() <= 64 && re.is_match(trimmed) {
            if !cur_body.trim().is_empty() || !cur_title.is_empty() {
                let title = if cur_title.is_empty() {
                    "前言".to_owned()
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
                chapters.push((format!("{fallback_title} ({part_idx})"), buf.trim().to_owned()));
                buf.clear();
                chars = 0;
                part_idx += 1;
            }
        }
        if !buf.trim().is_empty() {
            chapters.push((format!("{fallback_title} ({part_idx})"), buf.trim().to_owned()));
        }
    }

    chapters
}

fn plain_text_to_blocks(title: Option<&str>, body: &str) -> Vec<NovelBlock> {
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
    super::natural_sort_by_key(&mut txts, |p| {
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
            let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Chapter").to_owned();
            let char_count = std::fs::metadata(&p).map(|m| (m.len() / 2).max(1) as u32).unwrap_or(1);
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

// ── EPUB Parser ───────────────────────────────────────────────────────────────

fn zip_read_string(archive: &mut zip::ZipArchive<std::fs::File>, inner: &str) -> Option<String> {
    let norm = inner.trim_start_matches('/').replace('\\', "/");
    let mut entry = archive.by_name(&norm).ok()?;
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut bytes).ok()?;
    Some(decode_text_bytes(&bytes))
}

fn resolve_zip_relative(base_dir: &str, href: &str) -> String {
    let clean_href = href.split('#').next().unwrap_or(href).split('?').next().unwrap_or(href);
    let decoded = percent_decode(clean_href);
    let combined = if base_dir.is_empty() || decoded.starts_with('/') {
        decoded.trim_start_matches('/').to_owned()
    } else {
        format!("{base_dir}/{decoded}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_xml_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let replaced = match ent {
                "amp" => Some("&".to_owned()),
                "lt" => Some("<".to_owned()),
                "gt" => Some(">".to_owned()),
                "quot" => Some("\"".to_owned()),
                "apos" => Some("'".to_owned()),
                "nbsp" => Some(" ".to_owned()),
                "mdash" => Some("—".to_owned()),
                "ndash" => Some("–".to_owned()),
                "hellip" => Some("…".to_owned()),
                s if s.starts_with("#x") || s.starts_with("#X") => {
                    u32::from_str_radix(&s[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                }
                s if s.starts_with('#') => s[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string()),
                _ => None,
            };
            if let Some(r) = replaced {
                out.push_str(&r);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    let pattern = format!(r#"(?i)\b{attr_name}\s*=\s*(?:"([^"]*)"|'([^']*)')"#);
    let re = Regex::new(&pattern).ok()?;
    let caps = re.captures(tag)?;
    let val = caps.get(1).or_else(|| caps.get(2))?.as_str();
    Some(decode_xml_entities(val))
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let pattern = format!(r"(?is)<(?:[a-z0-9_-]+:)?{tag}\b[^>]*>(.*?)</(?:[a-z0-9_-]+:)?{tag}>");
    let re = Regex::new(&pattern).ok()?;
    let raw = re.captures(xml)?.get(1)?.as_str();
    let stripped = strip_html_tags(raw);
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn strip_html_tags(s: &str) -> String {
    let re = Regex::new(r"(?s)<[^>]*>").expect("valid tag regex");
    decode_xml_entities(&re.replace_all(s, ""))
}

fn parse_ncx_titles(ncx_xml: &str, ncx_dir: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let np_re = Regex::new(r"(?is)<navPoint\b[^>]*>(.*?)</navPoint>").expect("valid ncx regex");
    let text_re = Regex::new(r"(?is)<text\b[^>]*>(.*?)</text>").expect("valid text regex");
    let content_re = Regex::new(r"(?is)<content\b[^>]*>").expect("valid content regex");

    for caps in np_re.captures_iter(ncx_xml) {
        let block = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let title = text_re
            .captures(block)
            .and_then(|c| c.get(1))
            .map(|m| strip_html_tags(m.as_str()).trim().to_owned())
            .filter(|s| !s.is_empty());
        let src = content_re
            .captures(block)
            .and_then(|c| c.get(0))
            .and_then(|m| extract_attr(m.as_str(), "src"));
        if let (Some(t), Some(s)) = (title, src) {
            let resolved = resolve_zip_relative(ncx_dir, &s);
            map.entry(resolved).or_insert(t);
        }
    }
    map
}

fn parse_nav_titles(nav_xhtml: &str, nav_dir: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let a_re = Regex::new(r"(?is)<a\b([^>]*)>(.*?)</a>").expect("valid nav a regex");
    for caps in a_re.captures_iter(nav_xhtml) {
        let attrs = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let inner = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        if let Some(href) = extract_attr(attrs, "href") {
            let title = strip_html_tags(inner).trim().to_owned();
            if !title.is_empty() {
                let resolved = resolve_zip_relative(nav_dir, &href);
                map.entry(resolved).or_insert(title);
            }
        }
    }
    map
}

/// Scans an `.epub` archive into a [`ScannedNovel`] (metadata, cover, and spine chapters).
pub fn scan_epub_file(epub_path: &str) -> Option<ScannedNovel> {
    let file = std::fs::File::open(epub_path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;

    let container = zip_read_string(&mut zip, "META-INF/container.xml")?;
    let rootfile_re = Regex::new(r"(?is)<rootfile\b[^>]*>").ok()?;
    let opf_path = rootfile_re
        .captures(&container)
        .and_then(|c| c.get(0))
        .and_then(|m| extract_attr(m.as_str(), "full-path"))?;

    let opf_dir = opf_path
        .rsplit_once('/')
        .map(|(d, _)| d)
        .unwrap_or("")
        .to_owned();
    let opf = zip_read_string(&mut zip, &opf_path)?;

    let fallback_name = Path::new(epub_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("EPUB")
        .to_owned();
    let title = extract_tag_text(&opf, "title").unwrap_or(fallback_name);
    let author = extract_tag_text(&opf, "creator");
    let summary = extract_tag_text(&opf, "description");

    // Parse manifest items: id -> (resolved_href, media_type, properties)
    let item_re = Regex::new(r"(?is)<item\b[^>]*>").ok()?;
    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    let mut cover_href: Option<String> = None;
    let mut ncx_href: Option<String> = None;
    let mut nav_href: Option<String> = None;

    for caps in item_re.captures_iter(&opf) {
        let tag = caps.get(0).map(|m| m.as_str()).unwrap_or("");
        let Some(id) = extract_attr(tag, "id") else {
            continue;
        };
        let Some(href) = extract_attr(tag, "href") else {
            continue;
        };
        let media_type = extract_attr(tag, "media-type").unwrap_or_default();
        let props = extract_attr(tag, "properties").unwrap_or_default();
        let resolved = resolve_zip_relative(&opf_dir, &href);

        if props.split_whitespace().any(|p| p == "cover-image") && cover_href.is_none() {
            cover_href = Some(resolved.clone());
        }
        if props.split_whitespace().any(|p| p == "nav") && nav_href.is_none() {
            nav_href = Some(resolved.clone());
        }
        if media_type.contains("dtbncx") && ncx_href.is_none() {
            ncx_href = Some(resolved.clone());
        }
        manifest.insert(id, (resolved, media_type, props));
    }

    // Fallback cover via <meta name="cover" content="id"/>
    if cover_href.is_none() {
        let meta_re = Regex::new(r"(?is)<meta\b[^>]*>").ok()?;
        for caps in meta_re.captures_iter(&opf) {
            let tag = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            if extract_attr(tag, "name").as_deref() == Some("cover") {
                if let Some(cid) = extract_attr(tag, "content") {
                    if let Some((href, _, _)) = manifest.get(&cid) {
                        cover_href = Some(href.clone());
                        break;
                    }
                }
            }
        }
    }
    // Second fallback: any manifest image whose id or href contains "cover"
    if cover_href.is_none() {
        cover_href = manifest
            .iter()
            .find(|(id, (href, mt, _))| {
                mt.starts_with("image/")
                    && (id.to_ascii_lowercase().contains("cover")
                        || href.to_ascii_lowercase().contains("cover"))
            })
            .map(|(_, (href, _, _))| href.clone());
    }

    // Parse TOC titles from NCX or NAV
    let mut toc_titles: HashMap<String, String> = HashMap::new();
    if let Some(ref nav) = nav_href {
        if let Some(xml) = zip_read_string(&mut zip, nav) {
            let dir = nav.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            toc_titles.extend(parse_nav_titles(&xml, dir));
        }
    }
    if let Some(ref ncx) = ncx_href {
        if let Some(xml) = zip_read_string(&mut zip, ncx) {
            let dir = ncx.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            for (k, v) in parse_ncx_titles(&xml, dir) {
                toc_titles.entry(k).or_insert(v);
            }
        }
    }

    // Parse spine itemrefs
    let itemref_re = Regex::new(r"(?is)<itemref\b[^>]*>").ok()?;
    let mut chapters: Vec<ChapterSummary> = Vec::new();
    for (idx, caps) in itemref_re.captures_iter(&opf).enumerate() {
        let tag = caps.get(0).map(|m| m.as_str()).unwrap_or("");
        let Some(idref) = extract_attr(tag, "idref") else {
            continue;
        };
        let Some((href, media_type, _)) = manifest.get(&idref) else {
            continue;
        };
        if !media_type.contains("html") && !href.ends_with(".xhtml") && !href.ends_with(".html") && !href.ends_with(".htm") {
            continue;
        }
        let ch_title = toc_titles
            .get(href)
            .cloned()
            .unwrap_or_else(|| format!("Section {}", idx + 1));
        chapters.push(ChapterSummary {
            name: ch_title,
            path: format!("{epub_path}::epub::{idx}::{href}"),
            images: Vec::new(),
            image_count: 1,
        });
    }

    if chapters.is_empty() {
        return None;
    }

    let cover_path = cover_href.map(|h| format!("{epub_path}::{h}"));
    Some(ScannedNovel {
        name: title,
        author,
        summary,
        cover_path,
        chapters,
    })
}

/// Extracts structured [`NovelBlock`]s from an EPUB XHTML chapter.
fn parse_epub_xhtml(xhtml: &str, epub_path: &str, chapter_href: &str) -> Vec<NovelBlock> {
    let ch_dir = chapter_href.rsplit_once('/').map(|(d, _)| d).unwrap_or("");

    // Focus on <body> if present
    let body = Regex::new(r"(?is)<body\b[^>]*>(.*)</body>")
        .ok()
        .and_then(|re| re.captures(xhtml))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or(xhtml);

    // Strip script/style
    let cleaned = Regex::new(r"(?is)<(script|style)\b[^>]*>.*?</(script|style)>")
        .map(|re| re.replace_all(body, "").into_owned())
        .unwrap_or_else(|_| body.to_owned());

    // Replace <br> with newline marker
    let cleaned = Regex::new(r"(?is)<br\s*/?>")
        .map(|re| re.replace_all(&cleaned, "\n").into_owned())
        .unwrap_or(cleaned);

    // Tokenize headings, images, and paragraph-like blocks in document order
    let token_re = Regex::new(
        r"(?is)<(h[1-4])\b[^>]*>(.*?)</h[1-4]>|<img\b[^>]*>|<image\b[^>]*>|<(p|li|blockquote)\b[^>]*>(.*?)</(p|li|blockquote)>",
    )
    .expect("valid xhtml token regex");

    let mut blocks: Vec<NovelBlock> = Vec::new();
    let mut offset = 0usize;

    for caps in token_re.captures_iter(&cleaned) {
        let full = caps.get(0).map(|m| m.as_str()).unwrap_or("");
        if let Some(h_inner) = caps.get(2) {
            let text = strip_html_tags(h_inner.as_str()).trim().to_owned();
            if !text.is_empty() {
                let len = text.chars().count();
                blocks.push(NovelBlock::Heading {
                    text,
                    char_offset: offset,
                });
                offset += len;
            }
        } else if full.to_ascii_lowercase().starts_with("<img")
            || full.to_ascii_lowercase().starts_with("<image")
        {
            let src_attr = extract_attr(full, "src")
                .or_else(|| extract_attr(full, "xlink:href"))
                .or_else(|| extract_attr(full, "href"));
            if let Some(href) = src_attr {
                let resolved = resolve_zip_relative(ch_dir, &href);
                blocks.push(NovelBlock::Illustration {
                    src: format!("{epub_path}::{resolved}"),
                    char_offset: offset,
                });
                offset += 1;
            }
        } else if let Some(p_inner) = caps.get(4) {
            // Check for embedded images inside <p>
            let img_re = Regex::new(r"(?is)<(?:img|image)\b[^>]*>").expect("valid inline img regex");
            for img_m in img_re.find_iter(p_inner.as_str()) {
                let tag = img_m.as_str();
                if let Some(href) = extract_attr(tag, "src")
                    .or_else(|| extract_attr(tag, "xlink:href"))
                    .or_else(|| extract_attr(tag, "href"))
                {
                    let resolved = resolve_zip_relative(ch_dir, &href);
                    blocks.push(NovelBlock::Illustration {
                        src: format!("{epub_path}::{resolved}"),
                        char_offset: offset,
                    });
                    offset += 1;
                }
            }
            let text_raw = strip_html_tags(p_inner.as_str());
            for line in text_raw.lines() {
                let trimmed = line.trim().trim_start_matches('\u{3000}').trim();
                if !trimmed.is_empty() {
                    let len = trimmed.chars().count();
                    blocks.push(NovelBlock::Paragraph {
                        text: trimmed.to_owned(),
                        char_offset: offset,
                    });
                    offset += len;
                }
            }
        }
    }

    // Fallback when XHTML uses plain <div> blocks without <p>
    if blocks.is_empty() {
        let plain = strip_html_tags(&cleaned);
        return plain_text_to_blocks(None, &plain);
    }

    blocks
}

/// Loads structured [`NovelBlock`]s for a local novel chapter path:
/// - `{epub_path}::epub::{idx}::{href}`
/// - `{txt_path}::txt::{idx}`
/// - `{file.txt}`
pub fn load_novel_chapter(chapter_path: &str) -> Result<Vec<NovelBlock>, String> {
    if let Some((epub_path, rest)) = chapter_path.split_once("::epub::") {
        let (_idx, href) = rest
            .split_once("::")
            .ok_or_else(|| "Invalid EPUB chapter reference".to_owned())?;
        let file = std::fs::File::open(epub_path).map_err(|e| format!("Cannot open EPUB: {e}"))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Invalid EPUB: {e}"))?;
        let xhtml = zip_read_string(&mut zip, href)
            .ok_or_else(|| format!("Chapter not found in EPUB: {href}"))?;
        return Ok(parse_epub_xhtml(&xhtml, epub_path, href));
    }

    if let Some((txt_path, idx_str)) = chapter_path.split_once("::txt::") {
        let idx: usize = idx_str
            .parse()
            .map_err(|_| "Invalid TXT chapter index".to_owned())?;
        let raw = read_text_file(txt_path)?;
        let fallback_name = Path::new(txt_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Novel");
        let parts = split_txt_into_chapters(&raw, fallback_name);
        let (title, body) = parts
            .get(idx)
            .ok_or_else(|| format!("TXT chapter index {idx} out of range"))?;
        return Ok(plain_text_to_blocks(Some(title), body));
    }

    let raw = read_text_file(chapter_path)?;
    let title = Path::new(chapter_path)
        .file_stem()
        .and_then(|s| s.to_str());
    Ok(plain_text_to_blocks(title, &raw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn txt_chapter_splitting_and_gbk_decoding() {
        let sample = "序章 开始\n世界很安静。\n第一章 相遇\n风吹过窗边。\n第二章 启程\n踏上旅途。";
        let (gbk_bytes, _, _) = encoding_rs::GB18030.encode(sample);
        let decoded = decode_text_bytes(&gbk_bytes);
        assert_eq!(decoded, sample);

        let chapters = split_txt_into_chapters(&decoded, "测试小说");
        assert_eq!(chapters.len(), 3);
        assert_eq!(chapters[0].0, "序章 开始");
        assert_eq!(chapters[1].0, "第一章 相遇");
        assert_eq!(chapters[2].0, "第二章 启程");
    }

    #[test]
    fn epub_scan_and_load_with_illustration() {
        let dir = tempfile::tempdir().unwrap();
        let epub_path = dir.path().join("demo.epub");
        {
            let file = std::fs::File::create(&epub_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();

            zip.start_file("META-INF/container.xml", opts).unwrap();
            zip.write_all(
                br#"<?xml version="1.0"?>
                <container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
                  <rootfiles>
                    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
                  </rootfiles>
                </container>"#,
            )
            .unwrap();

            zip.start_file("OEBPS/content.opf", opts).unwrap();
            zip.write_all(
                r#"<?xml version="1.0"?>
                <package xmlns="http://www.idpf.org/2007/opf">
                  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
                    <dc:title>测试轻小说</dc:title>
                    <dc:creator>作者甲</dc:creator>
                    <meta name="cover" content="cover-img"/>
                  </metadata>
                  <manifest>
                    <item id="cover-img" href="images/cover.png" media-type="image/png"/>
                    <item id="ch1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
                  </manifest>
                  <spine>
                    <itemref idref="ch1"/>
                  </spine>
                </package>"#
                    .as_bytes(),
            )
            .unwrap();

            zip.start_file("OEBPS/text/ch1.xhtml", opts).unwrap();
            zip.write_all(
                r#"<html><body><h1>第一话</h1><p>你好，世界。</p><img src="../images/cover.png"/></body></html>"#
                    .as_bytes(),
            )
            .unwrap();

            zip.start_file("OEBPS/images/cover.png", opts).unwrap();
            zip.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
            zip.finish().unwrap();
        }

        let epub_str = epub_path.to_str().unwrap();
        let scanned = scan_epub_file(epub_str).expect("epub scan");
        assert_eq!(scanned.name, "测试轻小说");
        assert_eq!(scanned.author.as_deref(), Some("作者甲"));
        assert_eq!(
            scanned.cover_path.as_deref(),
            Some(format!("{epub_str}::OEBPS/images/cover.png").as_str())
        );
        assert_eq!(scanned.chapters.len(), 1);

        let blocks = load_novel_chapter(&scanned.chapters[0].path).expect("load chapter");
        assert_eq!(blocks.len(), 3);
        assert!(matches!(&blocks[0], NovelBlock::Heading { text, .. } if text == "第一话"));
        assert!(matches!(&blocks[1], NovelBlock::Paragraph { text, .. } if text == "你好，世界。"));
        assert!(matches!(
            &blocks[2],
            NovelBlock::Illustration { src, .. } if src == &format!("{epub_str}::OEBPS/images/cover.png")
        ));
    }
}
