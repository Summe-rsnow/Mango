//! Bilingual (`zh-CN` / `en-US`) localization strings and formatted helpers for Mango.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    ZhCn,
    EnUs,
}

impl Locale {
    /// Parses a BCP-47 language tag (e.g. `"zh-CN"`, `"en-US"`), defaulting to [`Locale::ZhCn`].
    pub fn from_code(code: &str) -> Self {
        let lower = code.trim().to_ascii_lowercase();
        if lower.starts_with("en") {
            Self::EnUs
        } else {
            Self::ZhCn
        }
    }

    /// Canonical BCP-47 code stored in settings.
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// Short display label for the locale switcher.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ZhCn => "中文",
            Self::EnUs => "English",
        }
    }

    /// Toggles between Chinese and English.
    pub const fn toggle(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::ZhCn,
        }
    }
}

/// Looks up a static UI copy key for `locale`.
pub fn t(locale: Locale, key: &'static str) -> &'static str {
    match locale {
        Locale::ZhCn => zh_cn(key),
        Locale::EnUs => en_us(key),
    }
}

fn zh_cn(key: &'static str) -> &'static str {
    match key {
        "NavLibrary" => "书库",
        "NavFavorites" => "收藏",
        "NavAbout" => "关于",
        "NavSettings" => "设置",

        "LibraryAddDir" => "添加漫画目录",
        "LibraryRefresh" => "刷新",
        "LibrarySeriesHeader" => "漫画系列",
        "LibraryChapterHeader" => "选择一个系列",
        "LibrarySearch" => "搜索漫画...",
        "LibraryEmptyTitle" => "尚未配置漫画目录",
        "LibraryEmptyDesc" => "点击「添加漫画目录」或前往设置添加文件夹",
        "LibraryFavoritesEmptyTitle" => "暂无收藏漫画",
        "LibraryFavoritesEmptyDesc" => "在漫画库中点击星标或右键将系列加入收藏",
        "LibraryNoResults" => "未找到匹配的漫画",
        "LibraryNoResultsDesc" => "尝试更换搜索关键词或筛选条件",
        "LibraryStatusNone" => "未配置目录",
        "LibraryStatusScanning" => "正在扫描...",
        "LibraryChapters" => "话",
        "LibraryFilterAll" => "全部",
        "LibraryFilterWantToRead" => "待看",
        "LibraryFilterCompleted" => "看完",
        "LibraryFilterOnHold" => "搁置",
        "LibraryFilterFavorites" => "收藏",
        "LibrarySelect" => "选择",

        "BatchExit" => "退出选择",
        "BatchFavorite" => "收藏",
        "BatchSetStatus" => "设置状态",

        "EditTitle" => "编辑信息",
        "EditAction" => "编辑",
        "EditNameLabel" => "名称",
        "EditAuthorLabel" => "作者",
        "EditLanguageLabel" => "语言",
        "EditTypeLabel" => "类型",
        "EditTagsLabel" => "标签",
        "EditTagsPlaceholder" => "输入标签后按回车或逗号...",
        "EditSummaryLabel" => "简介",
        "EditSave" => "保存",
        "EditCancel" => "取消",
        "EditStatusLabel" => "阅读状态",
        "EditStatusNone" => "未设置",
        "EditStatusWantToRead" => "待看",
        "EditStatusCompleted" => "看完",
        "EditStatusOnHold" => "搁置",
        "EditFavoriteLabel" => "收藏",

        "ContextFavorite" => "收藏",
        "ContextUnfavorite" => "取消收藏",
        "ContextEdit" => "编辑信息...",

        "ReaderBack" => "返回",
        "ReaderScroll" => "滚动",
        "ReaderPageFlip" => "翻页",
        "ReaderFitWidth" => "自适应宽度",
        "ReaderZoomIn" => "放大",
        "ReaderZoomOut" => "缩小",
        "ReaderNoImages" => "未找到图片",
        "ReaderFit" => "适配",
        "ReaderLayout" => "双页",
        "ReaderPrev" => "上一页",
        "ReaderNext" => "下一页",
        "ReaderPrevChapter" => "上一话",
        "ReaderNextChapter" => "下一话",
        "ReaderFullscreen" => "全屏",
        "ReaderExitFullscreen" => "退出全屏",
        "ReaderBackToolTip" => "返回 (Esc)",
        "ReaderModeToolTip" => "切换阅读模式",
        "ReaderLayoutToolTip" => "单页 / 双页",
        "ReaderFitToolTip" => "适配模式",
        "ReaderFullscreenToolTip" => "全屏 (F)",
        "ReaderSettings" => "阅读器设置",
        "ReaderChapters" => "章节目录",
        "ReaderEnd" => "已到末尾",
        "ReaderRTL" => "从右到左",
        "ReaderResetZoom" => "重置缩放",
        "ReaderJumpToPage" => "点击输入页码跳转",
        "ReaderJumpPageLabel" => "页码",
        "ReaderJumpConfirm" => "跳转",
        "ReaderJumpPlaceholder" => "页码",
        "ReaderWindowMinimize" => "最小化",
        "ReaderWindowMaximize" => "最大化",
        "ReaderWindowRestore" => "还原",
        "ReaderWindowClose" => "关闭窗口",

        "FitModeWidth" => "宽度",
        "FitModeHeight" => "高度",
        "FitModeBest" => "最佳",
        "FitModeActual" => "原图",

        "SettingsTitle" => "设置",
        "SettingsReadingMode" => "阅读模式",
        "SettingsReadingModeDesc" => "选择阅读章节时的页面显示方式",
        "SettingsModeScroll" => "滚动",
        "SettingsModePageFlip" => "翻页",
        "SettingsDisplay" => "显示",
        "SettingsFitWidth" => "适配模式",
        "SettingsFitDesc" => "选择页面在阅读器中的缩放适配方式",
        "SettingsLang" => "语言",
        "SettingsLangDesc" => "切换界面显示语言（即时生效）",
        "SettingsLangZh" => "中文",
        "SettingsLangEn" => "English",
        "SettingsDirs" => "漫画目录",
        "SettingsDirsDesc" => "添加或移除包含漫画系列的本地文件夹",
        "SettingsAddDir" => "添加目录...",
        "SettingsOpenDir" => "打开目录",
        "SettingsRemoveDir" => "移除",
        "SettingsDirsEmpty" => "尚未添加漫画目录",
        "SettingsFormats" => "支持的格式",
        "SettingsFormatsDesc" => "漫画：JPEG、PNG、GIF、BMP、TIFF、WebP、CBZ、ZIP；小说：EPUB、TXT",
        "SettingsAbout" => "关于",
        "SettingsAboutDesc" => "轻量高性能原生本地漫画与小说阅读器",
        "SettingsOK" => "确定",
        "SettingsLayout" => "页面布局",
        "SettingsLayoutSingle" => "单页",
        "SettingsLayoutDouble" => "双页",
        "SettingsLayoutDesc" => "选择翻页模式下页面的排列方式",
        "SettingsTheme" => "主题",
        "SettingsThemeLight" => "浅色",
        "SettingsThemeDark" => "深色",
        "SettingsThemeSystem" => "跟随系统",
        "SettingsThemeDesc" => "选择应用外观主题",
        "SettingsAccentColor" => "主题强调色",
        "SettingsAccentColorDesc" => "选择预设配色或输入自定义 Hex 颜色",
        "SettingsAccentDefault" => "默认",
        "SettingsAccentCustomHint" => "自定义 Hex，如 #1a73e8",
        "SettingsAccentApply" => "应用",
        "SettingsAccentInvalid" => "请输入有效的 6 位 Hex 颜色（如 #1a73e8）",
        "ReaderStatusBarSetting" => "阅读器底部状态栏",
        "ReaderStatusBarSettingDesc" => "阅读漫画与小说时在底部显示时间、电量与页码进度",
        "SettingsAutoRead" => "单话自动阅读",
        "SettingsAutoReadDesc" => "漫画只有一话时直接进入阅读器",
        "SettingsRtl" => "从右到左 (RTL)",
        "SettingsRtlDesc" => "翻页模式下启用日漫从右到左翻页方向",

        "AboutDesc" => "Mango - 轻量高性能原生本地漫画阅读器",
        "SortName" => "名称",
        "SortStatus" => "状态",
        "ContinueReading" => "继续阅读",
        "UploadFile" => "从本地选择图片...",
        "ChangeCover" => "更换封面",
        "SelectFromChapters" => "从漫画页中选择",
        "NoCandidates" => "暂无可选图片",

        "NoticeSaved" => "已保存",
        "NoticeDirAdded" => "已添加漫画目录",
        "NoticeDirRemoved" => "已移除漫画目录",
        "NoticeScanFailed" => "扫描漫画目录失败",
        "ErrorDbUnavailable" => "数据库不可用",
        "DialogImageFilter" => "图片",
        "AppTagline" => "轻量高性能原生本地漫画与小说阅读器",
        "LibraryFilterComics" => "漫画",
        "LibraryFilterNovels" => "小说",
        "MediaKindComic" => "漫画",
        "MediaKindNovel" => "小说",
        "NovelPageMode" => "翻页动画",
        "NovelModeSlide" => "左右平移",
        "NovelModeCover" => "覆盖翻页",
        "NovelModeFade" => "淡入淡出",
        "NovelModeScroll" => "上下滚动",
        "NovelTheme" => "护眼主题",
        "NovelThemePaper" => "白纸",
        "NovelThemeSepia" => "羊皮纸",
        "NovelThemeGreen" => "护眼绿",
        "NovelThemeSlate" => "深灰",
        "NovelThemeOled" => "纯黑",
        "NovelColumns" => "排版栏数",
        "NovelColumnsSingle" => "单栏",
        "NovelColumnsDouble" => "双栏",
        "NovelFontSize" => "字号",
        "NovelLineHeight" => "行距",
        "NovelPadding" => "页边距",
        "NovelConvertSc" => "繁转简",
        "NovelEmptyChapter" => "当前章节暂无正文内容",
        "NovelTapToClose" => "点击任意处或按 Esc 关闭插图预览",
        "NovelLoading" => "正在加载章节...",
        "NovelReading" => "正在阅读",
        "NovelIllustration" => "插图",
        _ => key,
    }
}

fn en_us(key: &'static str) -> &'static str {
    match key {
        "NavLibrary" => "Library",
        "NavFavorites" => "Favorites",
        "NavAbout" => "About",
        "NavSettings" => "Settings",

        "LibraryAddDir" => "Add Comic Directory",
        "LibraryRefresh" => "Refresh",
        "LibrarySeriesHeader" => "Comic Series",
        "LibraryChapterHeader" => "Select a series",
        "LibrarySearch" => "Search comics...",
        "LibraryEmptyTitle" => "No comic directories configured",
        "LibraryEmptyDesc" => "Click 'Add Comic Directory' or open Settings to add a folder",
        "LibraryFavoritesEmptyTitle" => "No favorites yet",
        "LibraryFavoritesEmptyDesc" => "Star a series or right-click a card in Library to add it here",
        "LibraryNoResults" => "No matching comics",
        "LibraryNoResultsDesc" => "Try a different search query or filter",
        "LibraryStatusNone" => "No directories configured",
        "LibraryStatusScanning" => "Scanning...",
        "LibraryChapters" => "chapters",
        "LibraryFilterAll" => "All",
        "LibraryFilterWantToRead" => "To Read",
        "LibraryFilterCompleted" => "Completed",
        "LibraryFilterOnHold" => "On Hold",
        "LibraryFilterFavorites" => "Favorites",
        "LibrarySelect" => "Select",

        "BatchExit" => "Exit Select",
        "BatchFavorite" => "Favorite",
        "BatchSetStatus" => "Set Status",

        "EditTitle" => "Edit Info",
        "EditAction" => "Edit",
        "EditNameLabel" => "Name",
        "EditAuthorLabel" => "Author",
        "EditLanguageLabel" => "Language",
        "EditTypeLabel" => "Type",
        "EditTagsLabel" => "Tags",
        "EditTagsPlaceholder" => "Type a tag and press Enter or comma...",
        "EditSummaryLabel" => "Summary",
        "EditSave" => "Save",
        "EditCancel" => "Cancel",
        "EditStatusLabel" => "Reading Status",
        "EditStatusNone" => "None",
        "EditStatusWantToRead" => "To Read",
        "EditStatusCompleted" => "Completed",
        "EditStatusOnHold" => "On Hold",
        "EditFavoriteLabel" => "Favorite",

        "ContextFavorite" => "Add to Favorites",
        "ContextUnfavorite" => "Remove from Favorites",
        "ContextEdit" => "Edit Info...",

        "ReaderBack" => "Back",
        "ReaderScroll" => "Scroll",
        "ReaderPageFlip" => "Page Flip",
        "ReaderFitWidth" => "Fit Width",
        "ReaderZoomIn" => "Zoom In",
        "ReaderZoomOut" => "Zoom Out",
        "ReaderNoImages" => "No images found",
        "ReaderFit" => "Fit",
        "ReaderLayout" => "Double",
        "ReaderPrev" => "Prev",
        "ReaderNext" => "Next",
        "ReaderPrevChapter" => "Previous chapter",
        "ReaderNextChapter" => "Next chapter",
        "ReaderFullscreen" => "Fullscreen",
        "ReaderExitFullscreen" => "Exit Fullscreen",
        "ReaderBackToolTip" => "Back (Esc)",
        "ReaderModeToolTip" => "Toggle mode",
        "ReaderLayoutToolTip" => "Single / Double",
        "ReaderFitToolTip" => "Fit mode",
        "ReaderFullscreenToolTip" => "Fullscreen (F)",
        "ReaderSettings" => "Reader Settings",
        "ReaderChapters" => "Chapters",
        "ReaderEnd" => "The End",
        "ReaderRTL" => "RTL",
        "ReaderResetZoom" => "Reset Zoom",
        "ReaderJumpToPage" => "Jump to page",
        "ReaderJumpPageLabel" => "Page",
        "ReaderJumpConfirm" => "Go",
        "ReaderJumpPlaceholder" => "Page",
        "ReaderWindowMinimize" => "Minimize",
        "ReaderWindowMaximize" => "Maximize",
        "ReaderWindowRestore" => "Restore",
        "ReaderWindowClose" => "Close Window",

        "FitModeWidth" => "Width",
        "FitModeHeight" => "Height",
        "FitModeBest" => "Best",
        "FitModeActual" => "Actual",

        "SettingsTitle" => "Settings",
        "SettingsReadingMode" => "Reading Mode",
        "SettingsReadingModeDesc" => "Choose how pages are displayed when reading",
        "SettingsModeScroll" => "Scroll",
        "SettingsModePageFlip" => "PageFlip",
        "SettingsDisplay" => "Display",
        "SettingsFitWidth" => "Fit Mode",
        "SettingsFitDesc" => "Choose how comic pages scale within the reader viewport",
        "SettingsLang" => "Language",
        "SettingsLangDesc" => "Switch interface language immediately",
        "SettingsLangZh" => "中文",
        "SettingsLangEn" => "English",
        "SettingsDirs" => "Comic Directories",
        "SettingsDirsDesc" => "Add or remove folders that contain your comics",
        "SettingsAddDir" => "Add Directory...",
        "SettingsOpenDir" => "Open Folder",
        "SettingsRemoveDir" => "Remove",
        "SettingsDirsEmpty" => "No comic directories added yet",
        "SettingsFormats" => "Supported Formats",
        "SettingsFormatsDesc" => "Comics: JPEG, PNG, GIF, BMP, TIFF, WebP, CBZ, ZIP; Novels: EPUB, TXT",
        "SettingsAbout" => "About",
        "SettingsAboutDesc" => "A lightweight, native local comic reader",
        "SettingsOK" => "OK",
        "SettingsLayout" => "Page Layout",
        "SettingsLayoutSingle" => "Single",
        "SettingsLayoutDouble" => "Double",
        "SettingsLayoutDesc" => "Choose how pages are arranged side by side",
        "SettingsTheme" => "Theme",
        "SettingsThemeLight" => "Light",
        "SettingsThemeDark" => "Dark",
        "SettingsThemeSystem" => "System",
        "SettingsThemeDesc" => "Choose application appearance",
        "SettingsAccentColor" => "Accent Color",
        "SettingsAccentColorDesc" => "Choose a preset palette or enter a custom hex color",
        "SettingsAccentDefault" => "Default",
        "SettingsAccentCustomHint" => "Custom hex, e.g. #1a73e8",
        "SettingsAccentApply" => "Apply",
        "SettingsAccentInvalid" => "Please enter a valid 6-digit hex color (e.g. #1a73e8)",
        "ReaderStatusBarSetting" => "Reader Status Bar",
        "ReaderStatusBarSettingDesc" => "Show clock, battery, and page progress at the bottom of the reader",
        "SettingsAutoRead" => "Auto-read single chapter",
        "SettingsAutoReadDesc" => "Skip chapter selection when a series has only one chapter",
        "SettingsRtl" => "Right-to-left (RTL)",
        "SettingsRtlDesc" => "Enable manga right-to-left navigation in PageFlip mode",

        "AboutDesc" => "Mango - A lightweight native local comic reader",
        "SortName" => "Name",
        "SortStatus" => "Status",
        "ContinueReading" => "Continue Reading",
        "UploadFile" => "Choose local image...",
        "ChangeCover" => "Change Cover",
        "SelectFromChapters" => "Select from comic pages",
        "NoCandidates" => "No images available",

        "NoticeSaved" => "Saved",
        "NoticeDirAdded" => "Comic directory added",
        "NoticeDirRemoved" => "Comic directory removed",
        "NoticeScanFailed" => "Failed to scan comic directories",
        "ErrorDbUnavailable" => "Database unavailable",
        "DialogImageFilter" => "Images",
        "LibraryFilterComics" => "Comics",
        "LibraryFilterNovels" => "Novels",
        "MediaKindComic" => "Comic",
        "MediaKindNovel" => "Novel",
        "NovelPageMode" => "Page Flip",
        "NovelModeSlide" => "Slide",
        "NovelModeCover" => "Cover",
        "NovelModeFade" => "Fade",
        "NovelModeScroll" => "Scroll",
        "NovelTheme" => "Theme",
        "NovelThemePaper" => "Paper",
        "NovelThemeSepia" => "Sepia",
        "NovelThemeGreen" => "Green",
        "NovelThemeSlate" => "Slate",
        "NovelThemeOled" => "OLED",
        "NovelColumns" => "Columns",
        "NovelColumnsSingle" => "Single",
        "NovelColumnsDouble" => "Double",
        "NovelFontSize" => "Font Size",
        "NovelLineHeight" => "Line Height",
        "NovelPadding" => "Padding",
        "NovelConvertSc" => "Trad → Simp",
        "NovelEmptyChapter" => "No text content in this chapter",
        "NovelTapToClose" => "Click anywhere or press Esc to close preview",
        "NovelLoading" => "Loading chapter...",
        "NovelReading" => "Reading",
        "NovelIllustration" => "Illustration",
        "AppTagline" => "Lightweight, high-performance native local comic reader",
        _ => key,
    }
}

pub fn status_series(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("{count} 部漫画"),
        Locale::EnUs => format!("{count} series"),
    }
}

pub fn status_favorites(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("{count} 个收藏"),
        Locale::EnUs => format!("{count} favorites"),
    }
}

pub fn status_found(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("找到 {count} 个系列"),
        Locale::EnUs => format!("{count} series found"),
    }
}

pub fn status_total(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("共 {count} 个"),
        Locale::EnUs => format!("{count} total"),
    }
}

pub fn batch_selected(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("已选择 {count} 项"),
        Locale::EnUs => format!("{count} selected"),
    }
}

pub fn reader_zoom(locale: Locale, percent: u32) -> String {
    match locale {
        Locale::ZhCn => format!("缩放 {percent}%"),
        Locale::EnUs => format!("Zoom {percent}%"),
    }
}

pub fn chapters_count(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("{count} 话"),
        Locale::EnUs => format!("{count} ch"),
    }
}

pub fn novel_chapters_count(locale: Locale, count: usize) -> String {
    match locale {
        Locale::ZhCn => format!("{count} 章"),
        Locale::EnUs => format!("{count} ch"),
    }
}

pub fn novel_char_count(locale: Locale, count: u32) -> String {
    if count == 0 {
        return t(locale, "NovelIllustration").to_owned();
    }
    match locale {
        Locale::ZhCn => {
            if count >= 10_000 {
                format!("{:.1} 万字", count as f64 / 10_000.0)
            } else if count >= 1_000 {
                format!("{:.1} 千字", count as f64 / 1_000.0)
            } else {
                format!("{count} 字")
            }
        }
        Locale::EnUs => {
            if count >= 1_000 {
                format!("{:.1}k chars", count as f64 / 1_000.0)
            } else {
                format!("{count} chars")
            }
        }
    }
}

pub fn novel_progress(char_offset: usize, total_chars: usize) -> Option<String> {
    if total_chars == 0 || char_offset == 0 {
        return None;
    }
    let pct = ((char_offset.saturating_mul(100)) / total_chars).clamp(1, 100);
    Some(format!("{pct}%"))
}

pub fn pages_count(locale: Locale, count: u32) -> String {
    match locale {
        Locale::ZhCn => format!("{count} 页"),
        Locale::EnUs => format!("{count} p"),
    }
}

pub fn page_progress(locale: Locale, current: usize, total: usize) -> String {
    match locale {
        Locale::ZhCn => format!("第 {current} / {total} 页"),
        Locale::EnUs => format!("Page {current} / {total}"),
    }
}

pub fn scan_complete_msg(locale: Locale, added: usize, total: usize) -> String {
    match locale {
        Locale::ZhCn => format!("扫描完成：新增 {added} 部，共 {total} 部"),
        Locale::EnUs => format!("Scan complete: {added} added, {total} total"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_defaults_to_zh_cn_and_parses_codes() {
        assert_eq!(Locale::default(), Locale::ZhCn);
        assert_eq!(Locale::from_code("zh-CN"), Locale::ZhCn);
        assert_eq!(Locale::from_code("en-US"), Locale::EnUs);
        assert_eq!(Locale::from_code("EN"), Locale::EnUs);
        assert_eq!(Locale::from_code("unknown"), Locale::ZhCn);
        assert_eq!(Locale::ZhCn.toggle(), Locale::EnUs);
        assert_eq!(Locale::EnUs.toggle(), Locale::ZhCn);
    }

    #[test]
    fn translates_core_keys_and_formats_counts() {
        assert_eq!(t(Locale::ZhCn, "NavLibrary"), "书库");
        assert_eq!(t(Locale::EnUs, "NavLibrary"), "Library");
        assert_eq!(status_series(Locale::ZhCn, 12), "12 部漫画");
        assert_eq!(status_series(Locale::EnUs, 12), "12 series");
        assert_eq!(batch_selected(Locale::ZhCn, 3), "已选择 3 项");
        assert_eq!(reader_zoom(Locale::EnUs, 125), "Zoom 125%");
        assert_eq!(page_progress(Locale::ZhCn, 2, 18), "第 2 / 18 页");
        assert_eq!(t(Locale::ZhCn, "ReaderJumpConfirm"), "跳转");
        assert_eq!(t(Locale::EnUs, "ReaderJumpConfirm"), "Go");
        assert_eq!(t(Locale::ZhCn, "ErrorDbUnavailable"), "数据库不可用");
        assert_eq!(t(Locale::EnUs, "ErrorDbUnavailable"), "Database unavailable");
        assert_eq!(t(Locale::ZhCn, "AppTagline"), "轻量高性能原生本地漫画与小说阅读器");
        assert_eq!(
            t(Locale::EnUs, "AppTagline"),
            "Lightweight, high-performance native local comic reader"
        );
        assert_eq!(novel_chapters_count(Locale::ZhCn, 52), "52 章");
        assert_eq!(novel_chapters_count(Locale::EnUs, 52), "52 ch");
        assert_eq!(novel_char_count(Locale::ZhCn, 0), "插图");
        assert_eq!(novel_char_count(Locale::ZhCn, 850), "850 字");
        assert_eq!(novel_char_count(Locale::ZhCn, 3200), "3.2 千字");
        assert_eq!(novel_char_count(Locale::ZhCn, 15000), "1.5 万字");
        assert_eq!(novel_char_count(Locale::EnUs, 0), "Illustration");
        assert_eq!(novel_char_count(Locale::EnUs, 2400), "2.4k chars");
        assert_eq!(novel_progress(0, 1000), None);
        assert_eq!(novel_progress(420, 1000), Some("42%".to_owned()));
    }
}
