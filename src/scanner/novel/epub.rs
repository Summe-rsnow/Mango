//! EPUB archive parser: `container.xml`, OPF metadata/manifest/spine, NCX/NAV titles,
//! and bounded zip entry extraction.

use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use regex_lite::Regex;

use crate::db::models::ChapterSummary;
use crate::novel::NovelBlock;
use crate::scanner::archive;

use super::ScannedNovel;
use super::txt::{CHAPTER_HEADING_RE, decode_text_bytes};
use super::xhtml::{
    extract_attr, extract_tag_text, parse_epub_xhtml, resolve_zip_relative, strip_html_tags,
};

/// Upper bound for any single XML/XHTML entry inside an EPUB (32 MiB) to guard against zip bombs.
pub(super) const MAX_EPUB_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
/// Upper bound on spine chapters parsed from a single EPUB during scan.
const MAX_EPUB_CHAPTERS: usize = 2_000;
/// Upper bound on cumulative uncompressed bytes read from a single EPUB during scan.
const MAX_EPUB_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

static NCX_PAIR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?is)<navLabel\b[^>]*>.*?<text\b[^>]*>(.*?)</text>.*?</navLabel>\s*<content\b[^>]*>",
    )
    .expect("valid ncx regex")
});
static NCX_CONTENT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<content\b[^>]*>").expect("valid content regex"));
static NAV_TOC_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<nav\b[^>]*epub:type\s*=\s*(?:"[^"]*\btoc\b[^"]*"|'[^']*\btoc\b[^']*')[^>]*>(.*?)</nav>"#,
    )
    .expect("valid nav toc regex")
});
static NAV_A_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<a\b([^>]*)>(.*?)</a>").expect("valid nav a regex"));
static GENERIC_TITLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:section|part|split|page|file|text|xhtml|html|ch|chap|c|p)[_\-\s]*\d+$")
        .expect("valid generic title regex")
});
static ROOTFILE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<rootfile\b[^>]*>").expect("valid rootfile regex"));
static ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<item\b[^>]*>").expect("valid item regex"));
static META_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<meta\b[^>]*>").expect("valid meta regex"));
static ITEMREF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<itemref\b[^>]*>").expect("valid itemref regex"));

fn zip_read_string_budgeted(
    archive_zip: &mut zip::ZipArchive<std::fs::File>,
    inner: &str,
    remaining_bytes: &mut u64,
) -> Option<String> {
    if *remaining_bytes == 0 {
        return None;
    }
    let norm = inner.trim_start_matches('/').replace('\\', "/");
    let entry = archive_zip.by_name(&norm).ok()?;
    let declared_size = entry.size();
    let cap = MAX_EPUB_ENTRY_BYTES.min(*remaining_bytes);
    let bytes = archive::read_bounded(entry, declared_size, cap).ok()?;
    *remaining_bytes = remaining_bytes.saturating_sub(bytes.len() as u64);
    Some(decode_text_bytes(&bytes))
}

fn quick_xhtml_stats(xhtml: &str) -> (usize, bool) {
    let lower = xhtml.to_ascii_lowercase();
    let has_img = lower.contains("<img") || lower.contains("<image");
    let body_slice = if let Some(idx) = lower.find("<body") {
        &xhtml[idx..]
    } else {
        xhtml
    };
    let mut in_tag = false;
    let mut chars = 0usize;
    for ch in body_slice.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag && !c.is_whitespace() => chars += 1,
            _ => {}
        }
    }
    (chars, has_img)
}

fn parse_ncx_titles(ncx_xml: &str, ncx_dir: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for caps in NCX_PAIR_RE.captures_iter(ncx_xml) {
        let full = caps.get(0).map(|m| m.as_str()).unwrap_or("");
        let title = caps
            .get(1)
            .map(|m| strip_html_tags(m.as_str()).trim().to_owned())
            .filter(|s| !s.is_empty());
        let src = NCX_CONTENT_RE
            .captures(full)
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
    let scope = NAV_TOC_RE
        .captures(nav_xhtml)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or(nav_xhtml);

    for caps in NAV_A_RE.captures_iter(scope) {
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

/// Returns `true` when an XHTML `<title>` is a generic placeholder or raw filename rather than a real chapter title.
fn is_generic_epub_title(title: &str, href: &str) -> bool {
    let t = title.trim();
    if t.is_empty() || t.chars().count() > 80 {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "unknown" | "untitled" | "无标题" | "index" | "toc" | "contents" | "text" | "body"
    ) {
        return true;
    }
    let stem = Path::new(href)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !stem.is_empty() && lower == stem {
        return true;
    }
    GENERIC_TITLE_RE.is_match(t)
}

/// Extracts a human-readable chapter title from parsed XHTML blocks or `<head><title>`.
fn infer_epub_chapter_title(
    xhtml: &str,
    href: &str,
    blocks: &[NovelBlock],
    heading_re: &Regex,
) -> Option<String> {
    for block in blocks.iter().take(4) {
        if let NovelBlock::Heading { text, .. } = block {
            let trimmed = text.trim();
            if !trimmed.is_empty()
                && trimmed.chars().count() <= 80
                && !is_generic_epub_title(trimmed, href)
            {
                return Some(trimmed.to_owned());
            }
        }
    }
    for block in blocks.iter().take(3) {
        if let NovelBlock::Paragraph { text, .. } = block {
            let trimmed = text.trim();
            if !trimmed.is_empty() && trimmed.chars().count() <= 64 && heading_re.is_match(trimmed)
            {
                return Some(trimmed.to_owned());
            }
        }
    }
    if let Some(head_title) = extract_tag_text(xhtml, "title") {
        let trimmed = head_title.trim();
        if !is_generic_epub_title(trimmed, href) {
            return Some(trimmed.to_owned());
        }
    }
    None
}

/// Scans an `.epub` archive into a [`ScannedNovel`] (metadata, cover, and spine chapters).
pub fn scan_epub_file(epub_path: &str) -> Option<ScannedNovel> {
    let file = std::fs::File::open(epub_path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;

    let mut remaining_bytes = MAX_EPUB_TOTAL_BYTES;
    let container =
        zip_read_string_budgeted(&mut zip, "META-INF/container.xml", &mut remaining_bytes)?;
    let opf_path = ROOTFILE_RE
        .captures(&container)
        .and_then(|c| c.get(0))
        .and_then(|m| extract_attr(m.as_str(), "full-path"))?;

    let opf_dir = opf_path
        .rsplit_once('/')
        .map(|(d, _)| d)
        .unwrap_or("")
        .to_owned();
    let opf = zip_read_string_budgeted(&mut zip, &opf_path, &mut remaining_bytes)?;

    let fallback_name = Path::new(epub_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("EPUB")
        .to_owned();
    let title = extract_tag_text(&opf, "title").unwrap_or(fallback_name);
    let author = extract_tag_text(&opf, "creator");
    let summary = extract_tag_text(&opf, "description");

    let mut manifest: HashMap<String, (String, String, String)> = HashMap::new();
    let mut cover_href: Option<String> = None;
    let mut ncx_href: Option<String> = None;
    let mut nav_href: Option<String> = None;

    for caps in ITEM_RE.captures_iter(&opf) {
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

    if cover_href.is_none() {
        for caps in META_RE.captures_iter(&opf) {
            let tag = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            if extract_attr(tag, "name").as_deref() == Some("cover")
                && let Some(cid) = extract_attr(tag, "content")
                && let Some((href, _, _)) = manifest.get(&cid)
            {
                cover_href = Some(href.clone());
                break;
            }
        }
    }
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

    let mut toc_titles: HashMap<String, String> = HashMap::new();
    if let Some(ref nav) = nav_href
        && let Some(xml) = zip_read_string_budgeted(&mut zip, nav, &mut remaining_bytes)
    {
        let dir = nav.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        toc_titles.extend(parse_nav_titles(&xml, dir));
    }
    if let Some(ref ncx) = ncx_href
        && let Some(xml) = zip_read_string_budgeted(&mut zip, ncx, &mut remaining_bytes)
    {
        let dir = ncx.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        for (k, v) in parse_ncx_titles(&xml, dir) {
            toc_titles.entry(k).or_insert(v);
        }
    }

    let toc_titles_lower: HashMap<String, String> = toc_titles
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
        .collect();

    let heading_re = &*CHAPTER_HEADING_RE;
    let loc = bento::bento_locale_untracked();
    let mut chapters: Vec<ChapterSummary> = Vec::new();
    let mut last_is_text = false;
    let mut illus_count: usize = 0;

    for (idx, caps) in ITEMREF_RE.captures_iter(&opf).enumerate() {
        if chapters.len() >= MAX_EPUB_CHAPTERS || remaining_bytes == 0 {
            break;
        }
        let tag = caps.get(0).map(|m| m.as_str()).unwrap_or("");
        if extract_attr(tag, "linear")
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case("no"))
        {
            continue;
        }
        let Some(idref) = extract_attr(tag, "idref") else {
            continue;
        };
        let Some((href, media_type, _)) = manifest.get(&idref) else {
            continue;
        };
        let href_lower = href.to_ascii_lowercase();
        if !media_type.contains("html")
            && !href_lower.ends_with(".xhtml")
            && !href_lower.ends_with(".html")
            && !href_lower.ends_with(".htm")
        {
            continue;
        }

        let toc_title = toc_titles
            .get(href)
            .or_else(|| toc_titles_lower.get(&href_lower))
            .cloned();

        let xhtml_opt = zip_read_string_budgeted(&mut zip, href, &mut remaining_bytes);
        if let Some(t) = toc_title {
            // Fast path: avoid full XHTML body parsing when TOC already provides the title.
            let (char_count, _has_img) = xhtml_opt
                .as_deref()
                .map(quick_xhtml_stats)
                .unwrap_or((0, false));
            last_is_text = char_count > 0;
            chapters.push(ChapterSummary {
                name: t,
                path: format!("{epub_path}::epub::{idx}::{href}"),
                images: Vec::new(),
                image_count: char_count.min(u32::MAX as usize) as u32,
            });
            continue;
        }

        let blocks = xhtml_opt
            .as_deref()
            .map(|x| parse_epub_xhtml(x, epub_path, href))
            .unwrap_or_default();
        let char_count: usize = blocks
            .iter()
            .map(|b| match b {
                NovelBlock::Heading { text, .. } | NovelBlock::Paragraph { text, .. } => {
                    text.chars().count()
                }
                NovelBlock::Illustration { .. } => 0,
            })
            .sum();
        let has_illustrations = blocks
            .iter()
            .any(|b| matches!(b, NovelBlock::Illustration { .. }));

        if char_count == 0 && !has_illustrations {
            continue;
        }

        if char_count > 0 {
            let inferred = xhtml_opt
                .as_deref()
                .and_then(|x| infer_epub_chapter_title(x, href, &blocks, heading_re));
            let should_merge = last_is_text
                && chapters
                    .last()
                    .is_some_and(|prev| match inferred.as_deref() {
                        Some(t) => t.eq_ignore_ascii_case(prev.name.trim()),
                        None => true,
                    });
            if should_merge {
                if let Some(prev) = chapters.last_mut() {
                    prev.path.push('|');
                    prev.path.push_str(href);
                    prev.image_count = prev
                        .image_count
                        .saturating_add(char_count.min(u32::MAX as usize) as u32);
                }
                continue;
            }
            let num_s = (chapters.len() + 1).to_string();
            let ch_title = inferred
                .unwrap_or_else(|| crate::i18n::tf(loc, "NovelSectionN", &[("num", &num_s)]));
            last_is_text = true;
            chapters.push(ChapterSummary {
                name: ch_title,
                path: format!("{epub_path}::epub::{idx}::{href}"),
                images: Vec::new(),
                image_count: char_count.min(u32::MAX as usize) as u32,
            });
            continue;
        }

        last_is_text = false;
        let ch_title = if chapters.is_empty() && href_lower.contains("cover") {
            crate::i18n::t(loc, "NovelCover").to_owned()
        } else {
            illus_count += 1;
            let num_s = illus_count.to_string();
            crate::i18n::tf(loc, "NovelIllustrationN", &[("num", &num_s)])
        };

        chapters.push(ChapterSummary {
            name: ch_title,
            path: format!("{epub_path}::epub::{idx}::{href}"),
            images: Vec::new(),
            image_count: char_count.min(u32::MAX as usize) as u32,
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

pub(super) fn load_epub_chapter(epub_path: &str, rest: &str) -> Result<Vec<NovelBlock>, String> {
    let (_idx, hrefs) = rest
        .split_once("::")
        .ok_or_else(|| "Invalid EPUB chapter reference".to_owned())?;
    let file = std::fs::File::open(epub_path).map_err(|e| format!("Cannot open EPUB: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Invalid EPUB: {e}"))?;
    let mut combined: Vec<NovelBlock> = Vec::new();
    let mut offset = 0usize;
    let mut last_heading: Option<String> = None;
    let mut remaining_bytes = MAX_EPUB_ENTRY_BYTES;

    for href in hrefs.split('|').filter(|s| !s.is_empty()) {
        if remaining_bytes == 0 {
            return Err("EPUB chapter exceeds size limit".to_owned());
        }
        let xhtml = zip_read_string_budgeted(&mut zip, href, &mut remaining_bytes)
            .ok_or_else(|| format!("Chapter not found or exceeds size limit in EPUB: {href}"))?;
        let part = parse_epub_xhtml(&xhtml, epub_path, href);
        let mut is_first_block_in_part = true;
        for block in part {
            match block {
                NovelBlock::Heading { text, .. } => {
                    if is_first_block_in_part && last_heading.as_deref().is_some_and(|h| h == text)
                    {
                        is_first_block_in_part = false;
                        continue;
                    }
                    let len = text.chars().count();
                    last_heading = Some(text.clone());
                    combined.push(NovelBlock::Heading {
                        text,
                        char_offset: offset,
                    });
                    offset += len;
                }
                NovelBlock::Paragraph { text, .. } => {
                    let len = text.chars().count();
                    combined.push(NovelBlock::Paragraph {
                        text,
                        char_offset: offset,
                    });
                    offset += len;
                }
                NovelBlock::Illustration { src, .. } => {
                    combined.push(NovelBlock::Illustration {
                        src,
                        char_offset: offset,
                    });
                    offset += 1;
                }
            }
            is_first_block_in_part = false;
        }
    }
    Ok(combined)
}
