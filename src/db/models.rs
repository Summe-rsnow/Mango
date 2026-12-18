//! Database tables and domain data models.

pub use bento::motion::MotionPreference;
pub use bento::shell::{CloseBehavior, ThemeMode};
pub use mochi::ReaderOrientationLock;
pub use mochi::novel::{NovelColumns, NovelPageMode, NovelThemePreset};
use redb::TableDefinition;
use serde::{Deserialize, Serialize};

/// Distinguishes local comic series from local novel books (`.epub` / `.txt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MediaKind {
    #[default]
    Comic,
    Novel,
}

/// Series table: key = `series_path`, value = bincode-encoded [`SeriesRecord`].
pub const SERIES_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("series");

/// Settings & progress table: key = setting or `progress:<series_path>`, value = JSON.
pub const SETTINGS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("settings");

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesRecord {
    pub path: String,
    pub name: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub r#type: Option<String>,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub cover_path: Option<String>,
    pub status: ReadingStatus,
    pub is_favorite: bool,
    pub chapters: Vec<ChapterRecord>,
    pub last_scanned: String,
    #[serde(default)]
    pub media_kind: MediaKind,
}

/// Legacy v1.1.1 bincode layout (before `media_kind` was added) for lossless migration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesRecordV1 {
    pub path: String,
    pub name: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub r#type: Option<String>,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub cover_path: Option<String>,
    pub status: ReadingStatus,
    pub is_favorite: bool,
    pub chapters: Vec<ChapterRecord>,
    pub last_scanned: String,
}

impl From<SeriesRecordV1> for SeriesRecord {
    fn from(v: SeriesRecordV1) -> Self {
        Self {
            path: v.path,
            name: v.name,
            author: v.author,
            language: v.language,
            r#type: v.r#type,
            tags: v.tags,
            summary: v.summary,
            cover_path: v.cover_path,
            status: v.status,
            is_favorite: v.is_favorite,
            chapters: v.chapters,
            last_scanned: v.last_scanned,
            media_kind: MediaKind::Comic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterRecord {
    pub name: String,
    pub path: String,
    pub image_count: u32,
    #[serde(default)]
    pub images: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReadingStatus {
    #[default]
    None,
    WantToRead,
    Completed,
    OnHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortKey {
    #[default]
    Name,
    Status,
}

pub use mochi::models::{FitMode, PageLayout, ReadingMode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub reading_mode: ReadingMode,
    pub layout: PageLayout,
    pub comic_root_dirs: Vec<String>,
    pub fit_mode: FitMode,
    pub rtl: bool,
    pub language: String,
    pub theme: ThemeMode,
    pub accent_color: String,
    pub reader_show_status_bar: bool,
    pub manga_scroll_gap: bool,
    pub close_behavior: CloseBehavior,
    pub auto_read_single: bool,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub novel_page_mode: NovelPageMode,
    pub novel_theme: NovelThemePreset,
    pub novel_font_size: u32,
    pub novel_line_height_pct: u32,
    pub novel_padding: u32,
    pub novel_vertical_padding: u32,
    pub novel_paragraph_spacing: u32,
    pub novel_columns: NovelColumns,
    pub novel_convert_sc: bool,
    pub motion_preference: MotionPreference,
    pub card_size: bento::responsive::CardSize,
    pub haptics_enabled: bool,
    pub reader_orientation_lock: ReaderOrientationLock,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            reading_mode: ReadingMode::Scroll,
            layout: PageLayout::Single,
            comic_root_dirs: Vec::new(),
            fit_mode: FitMode::Width,
            rtl: false,
            language: "zh-CN".to_owned(),
            theme: ThemeMode::System,
            accent_color: "default".to_owned(),
            reader_show_status_bar: true,
            manga_scroll_gap: true,
            close_behavior: CloseBehavior::Ask,
            auto_read_single: false,
            sort_key: SortKey::Name,
            sort_asc: true,
            novel_page_mode: NovelPageMode::Slide,
            novel_theme: NovelThemePreset::Sepia,
            novel_font_size: 19,
            novel_line_height_pct: 180,
            novel_padding: 48,
            novel_vertical_padding: 12,
            novel_paragraph_spacing: 12,
            novel_columns: NovelColumns::Single,
            novel_convert_sc: false,
            motion_preference: MotionPreference::default(),
            card_size: bento::responsive::CardSize::Large,
            haptics_enabled: false,
            reader_orientation_lock: ReaderOrientationLock::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesSummary {
    pub path: String,
    pub name: String,
    pub chapter_count: usize,
    pub cover_path: Option<String>,
    pub is_favorite: bool,
    pub status: ReadingStatus,
    pub summary: Option<String>,
    #[serde(default)]
    pub media_kind: MediaKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterSummary {
    pub name: String,
    pub path: String,
    pub images: Vec<String>,
    pub image_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesDetail {
    pub path: String,
    pub name: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub r#type: Option<String>,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub cover_path: Option<String>,
    pub status: ReadingStatus,
    pub is_favorite: bool,
    pub chapters: Vec<ChapterSummary>,
    #[serde(default)]
    pub media_kind: MediaKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanResult {
    pub added: usize,
    pub total_series: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadingProgress {
    pub series_path: String,
    pub chapter_path: String,
    pub page_index: u32,
    pub updated_at: String,
}
