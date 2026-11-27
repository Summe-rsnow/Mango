//! Database tables and domain data models.

pub use bento::shell::ThemeMode;
use redb::TableDefinition;
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FitMode {
    #[default]
    Width,
    Height,
    Best,
    Actual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReadingMode {
    #[default]
    Scroll,
    PageFlip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageLayout {
    #[default]
    Single,
    Double,
}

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
    pub auto_read_single: bool,
    pub sort_key: SortKey,
    pub sort_asc: bool,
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
            auto_read_single: false,
            sort_key: SortKey::Name,
            sort_asc: true,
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
