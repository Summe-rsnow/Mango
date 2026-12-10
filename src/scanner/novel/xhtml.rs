//! XHTML / XML parsing helpers, entity decoding, and EPUB chapter block extraction.

use std::sync::LazyLock;

use regex_lite::Regex;

use crate::novel::NovelBlock;

use super::txt::plain_text_to_blocks;

static TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("valid tag regex"));
static BODY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<body\b[^>]*>(.*)</body>").expect("valid body regex"));
static SCRIPT_STYLE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(script|style)\b[^>]*>.*?</(script|style)>")
        .expect("valid script/style regex")
});
static BR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<br\s*/?>").expect("valid br regex"));
static TOKEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?is)<(h[1-4])\b[^>]*>(.*?)</h[1-4]>|<img\b[^>]*>|<image\b[^>]*>|<(p|li|blockquote)\b[^>]*>(.*?)</(p|li|blockquote)>",
    )
    .expect("valid xhtml token regex")
});
static INLINE_IMG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<(?:img|image)\b[^>]*>").expect("valid inline img regex"));

static TITLE_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(?:[a-z0-9_-]+:)?title\b[^>]*>(.*?)</(?:[a-z0-9_-]+:)?title>")
        .expect("valid title tag regex")
});
static CREATOR_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(?:[a-z0-9_-]+:)?creator\b[^>]*>(.*?)</(?:[a-z0-9_-]+:)?creator>")
        .expect("valid creator tag regex")
});
static DESCRIPTION_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(?:[a-z0-9_-]+:)?description\b[^>]*>(.*?)</(?:[a-z0-9_-]+:)?description>")
        .expect("valid description tag regex")
});

pub(super) fn resolve_zip_relative(base_dir: &str, href: &str) -> String {
    let clean_href = href
        .split('#')
        .next()
        .unwrap_or(href)
        .split('?')
        .next()
        .unwrap_or(href);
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

pub(super) fn decode_xml_entities(input: &str) -> String {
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

/// Extracts an XML/HTML attribute value without allocating or compiling a regex per lookup.
pub(super) fn extract_attr(tag: &str, attr_name: &str) -> Option<String> {
    if attr_name.is_empty() {
        return None;
    }
    let bytes = tag.as_bytes();
    let needle = attr_name.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Skip quoted literals outside attribute names so an attribute value containing
        // `foo="bar"` cannot spoof another attribute match.
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            i += 1;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }

        let at_boundary = i == 0 || bytes[i - 1].is_ascii_whitespace();
        if at_boundary
            && i + needle.len() <= bytes.len()
            && bytes[i..i + needle.len()].eq_ignore_ascii_case(needle)
        {
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    let start = j + 1;
                    if let Some(rel_end) = bytes[start..].iter().position(|&b| b == quote) {
                        let raw = &tag[start..start + rel_end];
                        return Some(decode_xml_entities(raw));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

pub(super) fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let re = match tag {
        "title" => &*TITLE_TAG_RE,
        "creator" => &*CREATOR_TAG_RE,
        "description" => &*DESCRIPTION_TAG_RE,
        _ => return None,
    };
    let raw = re.captures(xml)?.get(1)?.as_str();
    let stripped = strip_html_tags(raw);
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub(super) fn strip_html_tags(s: &str) -> String {
    decode_xml_entities(&TAG_RE.replace_all(s, ""))
}

/// Extracts structured [`NovelBlock`]s from an EPUB XHTML chapter.
pub(super) fn parse_epub_xhtml(xhtml: &str, epub_path: &str, chapter_href: &str) -> Vec<NovelBlock> {
    let ch_dir = chapter_href.rsplit_once('/').map(|(d, _)| d).unwrap_or("");

    let body = BODY_RE
        .captures(xhtml)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or(xhtml);

    let cleaned = SCRIPT_STYLE_RE.replace_all(body, "");
    let cleaned = BR_RE.replace_all(&cleaned, "\n");

    let mut blocks: Vec<NovelBlock> = Vec::new();
    let mut offset = 0usize;

    for caps in TOKEN_RE.captures_iter(&cleaned) {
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
            for img_m in INLINE_IMG_RE.find_iter(p_inner.as_str()) {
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

    if blocks.is_empty() {
        let plain = strip_html_tags(&cleaned);
        return plain_text_to_blocks(None, &plain);
    }

    blocks
}
