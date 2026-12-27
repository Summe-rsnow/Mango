//! Bilingual (`zh-CN` / `en-US`) localization strings loaded from `assets/locales/*.json`
//! via [`bento::LocaleCatalog`].

pub use bento::BentoLocale as Locale;
use bento::LocaleCatalog;

static MANGO_LOCALES: LocaleCatalog = LocaleCatalog::new(
    include_str!("../../assets/locales/zh-CN.json"),
    include_str!("../../assets/locales/en-US.json"),
);

/// Looks up a static UI copy key for `locale`.
pub fn t(locale: Locale, key: &'static str) -> &'static str {
    MANGO_LOCALES.t(locale, key)
}

/// Formats a localized template string by replacing `{name}` placeholders.
pub fn tf(locale: Locale, key: &'static str, args: &[(&str, &str)]) -> String {
    MANGO_LOCALES.tf(locale, key, args)
}

/// Short display label for the locale switcher.
pub const fn locale_label(locale: Locale) -> &'static str {
    match locale {
        Locale::ZhCn => "中文",
        Locale::EnUs => "English",
    }
}

/// Toggles between Chinese and English.
pub const fn toggle_locale(locale: Locale) -> Locale {
    match locale {
        Locale::ZhCn => Locale::EnUs,
        Locale::EnUs => Locale::ZhCn,
    }
}

pub fn status_series(locale: Locale, count: usize) -> String {
    let n = count.to_string();
    tf(locale, "StatusSeries", &[("count", &n)])
}

pub fn status_favorites(locale: Locale, count: usize) -> String {
    let n = count.to_string();
    tf(locale, "StatusFavorites", &[("count", &n)])
}

pub fn batch_selected(locale: Locale, count: usize) -> String {
    let n = count.to_string();
    tf(locale, "BatchSelected", &[("count", &n)])
}

pub fn chapters_count(locale: Locale, count: usize) -> String {
    let n = count.to_string();
    tf(locale, "ChaptersCount", &[("count", &n)])
}

pub fn novel_chapters_count(locale: Locale, count: usize) -> String {
    let n = count.to_string();
    tf(locale, "NovelChaptersCount", &[("count", &n)])
}

pub fn confirm_remove_dir_desc(locale: Locale, path: &str) -> String {
    tf(locale, "ConfirmRemoveDirDesc", &[("name", path)])
}

pub fn novel_char_count(locale: Locale, count: u32) -> String {
    if count == 0 {
        return t(locale, "NovelIllustration").to_owned();
    }
    if count >= 10_000 && locale == Locale::ZhCn {
        let val = format!("{:.1}", count as f64 / 10_000.0);
        return tf(locale, "NovelCharsWan", &[("val", &val)]);
    }
    if count >= 1_000 {
        let val = format!("{:.1}", count as f64 / 1_000.0);
        return tf(locale, "NovelCharsK", &[("val", &val)]);
    }
    let n = count.to_string();
    tf(locale, "NovelChars", &[("count", &n)])
}

pub fn novel_progress(char_offset: usize, total_chars: usize) -> Option<String> {
    if total_chars == 0 || char_offset == 0 {
        return None;
    }
    let pct = ((char_offset.saturating_mul(100)) / total_chars).clamp(1, 100);
    Some(format!("{pct}%"))
}

pub fn pages_count(locale: Locale, count: u32) -> String {
    let n = count.to_string();
    tf(locale, "PagesCount", &[("count", &n)])
}

pub fn page_progress(locale: Locale, current: usize, total: usize) -> String {
    let cur = current.to_string();
    let tot = total.to_string();
    tf(
        locale,
        "PageProgress",
        &[("current", &cur), ("total", &tot)],
    )
}

pub fn scan_complete_msg(locale: Locale, added: usize, total: usize) -> String {
    let add_s = added.to_string();
    let tot_s = total.to_string();
    tf(
        locale,
        "ScanComplete",
        &[("added", &add_s), ("total", &tot_s)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_json_files_have_identical_non_empty_keys() {
        MANGO_LOCALES.assert_valid("Mango");
        assert_eq!(Locale::default(), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh-CN"), Locale::ZhCn);
        assert_eq!(Locale::from_code("en-US"), Locale::EnUs);
        assert_eq!(Locale::from_code("EN"), Locale::EnUs);
        assert_eq!(Locale::from_code("unknown"), Locale::ZhCn);
        assert_eq!(toggle_locale(Locale::ZhCn), Locale::EnUs);
        assert_eq!(toggle_locale(Locale::EnUs), Locale::ZhCn);
        assert_eq!(locale_label(Locale::ZhCn), "中文");
        assert_eq!(locale_label(Locale::EnUs), "English");
    }

    #[test]
    fn translates_core_keys_and_formats_counts() {
        assert_eq!(t(Locale::ZhCn, "NavLibrary"), "书库");
        assert_eq!(t(Locale::EnUs, "NavLibrary"), "Library");
        assert_eq!(status_series(Locale::ZhCn, 12), "12 部漫画");
        assert_eq!(status_series(Locale::EnUs, 12), "12 series");
        assert_eq!(batch_selected(Locale::ZhCn, 3), "已选择 3 项");
        assert_eq!(page_progress(Locale::ZhCn, 2, 18), "第 2 / 18 页");
        assert_eq!(page_progress(Locale::EnUs, 2, 18), "Page 2 / 18");
        assert_eq!(t(Locale::ZhCn, "ErrorDbUnavailable"), "数据库不可用");
        assert_eq!(
            t(Locale::EnUs, "ErrorDbUnavailable"),
            "Database unavailable"
        );
        assert_eq!(
            t(Locale::ZhCn, "AppTagline"),
            "轻量高性能原生本地漫画与小说阅读器"
        );
        assert_eq!(
            t(Locale::EnUs, "AppTagline"),
            "Lightweight, high-performance native local comic reader"
        );
        assert_eq!(
            tf(Locale::ZhCn, "NoticeSavedTo", &[("path", "C:/a.png")]),
            "已保存到 C:/a.png"
        );
        assert_eq!(
            tf(Locale::EnUs, "NoticeSavedTo", &[("path", "C:/a.png")]),
            "Saved to C:/a.png"
        );
        assert_eq!(novel_chapters_count(Locale::ZhCn, 52), "52 章");
        assert_eq!(novel_chapters_count(Locale::EnUs, 52), "52 chap");
        assert_eq!(novel_char_count(Locale::ZhCn, 0), "插图");
        assert_eq!(novel_char_count(Locale::ZhCn, 850), "850 字");
        assert_eq!(novel_char_count(Locale::ZhCn, 3200), "3.2 千字");
        assert_eq!(novel_char_count(Locale::ZhCn, 15000), "1.5 万字");
        assert_eq!(novel_char_count(Locale::EnUs, 0), "Illustration");
        assert_eq!(novel_char_count(Locale::EnUs, 2400), "2.4k chars");
        assert_eq!(novel_char_count(Locale::EnUs, 15000), "15.0k chars");
        assert_eq!(novel_progress(0, 1000), None);
        assert_eq!(novel_progress(420, 1000), Some("42%".to_owned()));
        assert_eq!(
            scan_complete_msg(Locale::EnUs, 2, 5),
            "Scan complete: 2 added, 5 total"
        );
    }
}
