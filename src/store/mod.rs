//! Centralized reactive store for Mango.
//!
//! All `Signal`s are strictly private to this module (zero `pub Signal`).
//! Views and dialogs read state through tracked getter functions and mutate
//! state exclusively through command functions exported here.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bento::shell::{NoticeCenter, ThemeMode};
use bento::updater::{check_latest_release, UpdateStatus};
use bento::{set_bento_locale, AppMeta, BentoLocale};
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;
use parking_lot::Mutex;
use redb::Database;

use crate::db::models::{
    AppSettings, ChapterSummary, FitMode, MediaKind, PageLayout, ReadingMode, ReadingProgress,
    ReadingStatus, SeriesDetail, SeriesRecord, SeriesSummary, SortKey,
};
use crate::db::{self, operations};
use crate::i18n::{self, Locale};
use crate::image_loader;
use crate::novel::{NovelBlock, NovelColumns, NovelPageMode, NovelThemePreset};
use crate::scanner;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Library,
    Favorites,
    Detail(String),
    Reader {
        series_path: String,
        chapter_path: String,
    },
    NovelReader {
        series_path: String,
        chapter_path: String,
    },
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Comics,
    Novels,
    WantToRead,
    Completed,
    OnHold,
    Favorites,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinueReadingInfo {
    pub series_path: String,
    pub series_name: String,
    pub chapter_path: String,
    pub chapter_name: String,
    pub page_index: u32,
    pub image_count: u32,
    pub media_kind: MediaKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditDraft {
    pub path: String,
    pub name: String,
    pub author: String,
    pub language: String,
    pub r#type: String,
    pub tags: Vec<String>,
    pub summary: String,
}

#[derive(Clone, Default)]
struct DbHandle(Option<Arc<Mutex<Database>>>);

impl PartialEq for DbHandle {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

#[derive(Default, Clone, PartialEq)]
struct RootOwnerState(Option<Owner>);

#[derive(Default, Clone, PartialEq)]
struct ActiveRoute(Route);

#[derive(Default, Clone, PartialEq)]
struct LastCollectionRoute(Route);

#[derive(Default, Clone, PartialEq)]
struct AllSeriesState(Vec<SeriesSummary>);

#[derive(Default, Clone, PartialEq)]
struct ScanningState(bool);

#[derive(Default, Clone, PartialEq)]
struct SearchQueryState(String);

#[derive(Default, Clone, PartialEq)]
struct FilterState(LibraryFilter);

#[derive(Default, Clone, PartialEq)]
struct SelectModeState(bool);

#[derive(Default, Clone, PartialEq)]
struct SelectedPathsState(Vec<String>);

#[derive(Default, Clone, PartialEq)]
struct SettingsState(AppSettings);

#[derive(Default, Clone, PartialEq)]
struct LocaleState(Locale);

#[derive(Default, Clone, PartialEq)]
struct LastReadLibraryState(Option<ContinueReadingInfo>);

#[derive(Default, Clone, PartialEq)]
struct LastReadFavoriteState(Option<ContinueReadingInfo>);

#[derive(Default, Clone, PartialEq)]
struct DetailState(Option<SeriesDetail>);

#[derive(Default, Clone, PartialEq)]
struct DetailProgressState(Option<ReadingProgress>);

#[derive(Default, Clone, PartialEq)]
struct DetailEditModeState(bool);

#[derive(Default, Clone, PartialEq)]
struct QuickEditOpenState(bool);

#[derive(Default, Clone, PartialEq)]
struct QuickEditDraftState(EditDraft);

#[derive(Default, Clone, PartialEq)]
struct CoverPickerOpenState(bool);

#[derive(Default, Clone, PartialEq)]
struct CoverPickerTargetState(Option<String>);

#[derive(Default, Clone, PartialEq)]
struct CoverCandidatesState(Vec<String>);

#[derive(Default, Clone, PartialEq)]
struct ImageCacheState(HashMap<String, ImageSrc>);

#[derive(Default, Clone, PartialEq)]
struct ReaderSeriesState(String);

#[derive(Default, Clone, PartialEq)]
struct ReaderChapterState(String);

#[derive(Default, Clone, PartialEq)]
struct ReaderChaptersState(Vec<ChapterSummary>);

#[derive(Default, Clone, PartialEq)]
struct ReaderChapterIdxState(usize);

#[derive(Default, Clone, PartialEq)]
struct ReaderImagesState(Vec<String>);

#[derive(Default, Clone, PartialEq)]
struct ReaderLoadingState(bool);

#[derive(Default, Clone, PartialEq)]
struct ReaderPageState(usize);

#[derive(Clone, PartialEq)]
struct ReaderZoomState(f32);

impl Default for ReaderZoomState {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Default, Clone, PartialEq)]
struct ReaderPanState((f32, f32));

#[derive(Default, Clone, PartialEq)]
struct ReaderHudVisibleState(bool);

#[derive(Default, Clone, PartialEq)]
struct ReaderQuickSettingsState(bool);

#[derive(Default, Clone, PartialEq)]
struct ReaderChapterPickerState(bool);

#[derive(Default, Clone, PartialEq)]
struct ReaderPageJumpOpenState(bool);

#[derive(Default, Clone, PartialEq)]
struct ReaderPageJumpDraftState(String);

#[derive(Default, Clone, PartialEq)]
struct ReaderSaveSeqState(u64);

#[derive(Default, Clone, PartialEq)]
struct NovelBlocksState(Vec<NovelBlock>);

#[derive(Default, Clone, PartialEq)]
struct NovelCharOffsetState(usize);

#[derive(Default, Clone, PartialEq)]
struct NovelErrorState(Option<String>);

#[derive(Default, Clone, PartialEq)]
struct AboutOpenState(bool);

#[derive(Default, Clone, PartialEq)]
struct UpdateCheckState(UpdateStatus);

static IN_FLIGHT_IMAGES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

// ── Private signal accessors ────────────────────────────────────────────────

fn root_owner_sig() -> Signal<RootOwnerState> {
    global::<RootOwnerState>()
}
fn db_sig() -> Signal<DbHandle> {
    global::<DbHandle>()
}
fn route_sig() -> Signal<ActiveRoute> {
    global::<ActiveRoute>()
}
fn last_collection_sig() -> Signal<LastCollectionRoute> {
    global::<LastCollectionRoute>()
}
fn all_series_sig() -> Signal<AllSeriesState> {
    global::<AllSeriesState>()
}
fn scanning_sig() -> Signal<ScanningState> {
    global::<ScanningState>()
}
fn search_query_sig() -> Signal<SearchQueryState> {
    global::<SearchQueryState>()
}
fn filter_sig() -> Signal<FilterState> {
    global::<FilterState>()
}
fn select_mode_sig() -> Signal<SelectModeState> {
    global::<SelectModeState>()
}
fn selected_paths_sig() -> Signal<SelectedPathsState> {
    global::<SelectedPathsState>()
}
fn settings_sig() -> Signal<SettingsState> {
    global::<SettingsState>()
}
fn locale_sig() -> Signal<LocaleState> {
    global::<LocaleState>()
}
fn last_read_lib_sig() -> Signal<LastReadLibraryState> {
    global::<LastReadLibraryState>()
}
fn last_read_fav_sig() -> Signal<LastReadFavoriteState> {
    global::<LastReadFavoriteState>()
}
fn detail_sig() -> Signal<DetailState> {
    global::<DetailState>()
}
fn detail_progress_sig() -> Signal<DetailProgressState> {
    global::<DetailProgressState>()
}
fn detail_edit_mode_sig() -> Signal<DetailEditModeState> {
    global::<DetailEditModeState>()
}
fn quick_edit_open_sig() -> Signal<QuickEditOpenState> {
    global::<QuickEditOpenState>()
}
fn quick_edit_draft_sig() -> Signal<QuickEditDraftState> {
    global::<QuickEditDraftState>()
}
fn cover_picker_open_sig() -> Signal<CoverPickerOpenState> {
    global::<CoverPickerOpenState>()
}
fn cover_picker_target_sig() -> Signal<CoverPickerTargetState> {
    global::<CoverPickerTargetState>()
}
fn cover_candidates_sig() -> Signal<CoverCandidatesState> {
    global::<CoverCandidatesState>()
}
fn image_cache_sig() -> Signal<ImageCacheState> {
    global::<ImageCacheState>()
}
fn reader_series_sig() -> Signal<ReaderSeriesState> {
    global::<ReaderSeriesState>()
}
fn reader_chapter_sig() -> Signal<ReaderChapterState> {
    global::<ReaderChapterState>()
}
fn reader_chapters_sig() -> Signal<ReaderChaptersState> {
    global::<ReaderChaptersState>()
}
fn reader_chapter_idx_sig() -> Signal<ReaderChapterIdxState> {
    global::<ReaderChapterIdxState>()
}
fn reader_images_sig() -> Signal<ReaderImagesState> {
    global::<ReaderImagesState>()
}
fn reader_loading_sig() -> Signal<ReaderLoadingState> {
    global::<ReaderLoadingState>()
}
fn reader_page_sig() -> Signal<ReaderPageState> {
    global::<ReaderPageState>()
}
fn reader_zoom_sig() -> Signal<ReaderZoomState> {
    global::<ReaderZoomState>()
}
fn reader_pan_sig() -> Signal<ReaderPanState> {
    global::<ReaderPanState>()
}
fn reader_hud_sig() -> Signal<ReaderHudVisibleState> {
    global::<ReaderHudVisibleState>()
}
fn reader_qs_sig() -> Signal<ReaderQuickSettingsState> {
    global::<ReaderQuickSettingsState>()
}
fn reader_cp_sig() -> Signal<ReaderChapterPickerState> {
    global::<ReaderChapterPickerState>()
}
fn reader_pj_sig() -> Signal<ReaderPageJumpOpenState> {
    global::<ReaderPageJumpOpenState>()
}
fn reader_pj_draft_sig() -> Signal<ReaderPageJumpDraftState> {
    global::<ReaderPageJumpDraftState>()
}
fn reader_save_seq_sig() -> Signal<ReaderSaveSeqState> {
    global::<ReaderSaveSeqState>()
}
fn about_open_sig() -> Signal<AboutOpenState> {
    global::<AboutOpenState>()
}
fn update_status_sig() -> Signal<UpdateCheckState> {
    global::<UpdateCheckState>()
}

// ── Internal helpers ────────────────────────────────────────────────────────

fn current_db() -> Option<Arc<Mutex<Database>>> {
    db_sig().with_untracked(|h| h.0.clone())
}

fn root_owner() -> Owner {
    root_owner_sig()
        .get_untracked()
        .0
        .filter(|o| o.is_live())
        .unwrap_or_else(Owner::detached)
}

fn spawn_root<T: 'static>(future: impl std::future::Future<Output = T> + 'static) -> Spawned<T> {
    root_owner().run(|| spawn(future))
}

fn set_timeout_root(delay: Duration, f: impl FnOnce() + 'static) {
    root_owner().run(|| {
        let _ = set_timeout(delay, f);
    });
}

struct InFlightGuard(String);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        IN_FLIGHT_IMAGES.lock().remove(&self.0);
    }
}

fn novel_blocks_sig() -> Signal<NovelBlocksState> {
    global::<NovelBlocksState>()
}
fn novel_char_offset_sig() -> Signal<NovelCharOffsetState> {
    global::<NovelCharOffsetState>()
}
fn novel_error_sig() -> Signal<NovelErrorState> {
    global::<NovelErrorState>()
}

fn to_summary(r: &SeriesRecord) -> SeriesSummary {
    SeriesSummary {
        path: r.path.clone(),
        name: r.name.clone(),
        chapter_count: r.chapters.len(),
        cover_path: r.cover_path.clone(),
        is_favorite: r.is_favorite,
        status: r.status,
        summary: r.summary.clone(),
        media_kind: r.media_kind,
    }
}

fn to_detail(r: SeriesRecord) -> SeriesDetail {
    let is_novel = r.media_kind == MediaKind::Novel;
    let chapters: Vec<ChapterSummary> = r
        .chapters
        .into_iter()
        .map(|c| {
            let images = if !is_novel && c.images.is_empty() {
                scanner::scan_series(&c.path)
                    .into_iter()
                    .flat_map(|s| s.images)
                    .collect()
            } else {
                c.images
            };
            let image_count = if !is_novel && c.image_count == 0 {
                images.len() as u32
            } else {
                c.image_count
            };
            ChapterSummary {
                name: c.name,
                path: c.path,
                images,
                image_count,
            }
        })
        .collect();
    SeriesDetail {
        path: r.path,
        name: r.name,
        author: r.author,
        language: r.language,
        r#type: r.r#type,
        tags: r.tags,
        summary: r.summary,
        cover_path: r.cover_path,
        status: r.status,
        is_favorite: r.is_favorite,
        chapters,
        media_kind: r.media_kind,
    }
}

fn build_continue_info(db: &Database, series_path: &str) -> Option<ContinueReadingInfo> {
    let prog = operations::get_reading_progress(db, series_path).ok()??;
    let rec = operations::get_series(db, series_path)?;
    let ch = rec.chapters.iter().find(|c| c.path == prog.chapter_path);
    Some(ContinueReadingInfo {
        series_path: rec.path,
        series_name: rec.name,
        chapter_path: prog.chapter_path,
        chapter_name: ch.map(|c| c.name.clone()).unwrap_or_default(),
        page_index: prog.page_index,
        image_count: ch.map(|c| c.image_count).unwrap_or(0),
        media_kind: rec.media_kind,
    })
}

fn reload_from_db_handle(db: &Database) {
    let series = operations::get_all_series(db)
        .unwrap_or_default()
        .iter()
        .map(to_summary)
        .collect::<Vec<_>>();
    let lib_last = operations::get_last_read_series(db)
        .ok()
        .flatten()
        .and_then(|p| build_continue_info(db, &p));
    let fav_last = operations::get_last_read_favorite(db)
        .ok()
        .flatten()
        .and_then(|p| build_continue_info(db, &p));

    let current_detail_path = detail_sig().with_untracked(|d| d.0.as_ref().map(|x| x.path.clone()));
    let refreshed_detail = current_detail_path
        .as_deref()
        .and_then(|p| operations::get_series(db, p))
        .map(to_detail);
    let refreshed_prog = current_detail_path
        .as_deref()
        .and_then(|p| operations::get_reading_progress(db, p).ok().flatten());

    batch(|| {
        all_series_sig().set(AllSeriesState(series));
        last_read_lib_sig().set(LastReadLibraryState(lib_last));
        last_read_fav_sig().set(LastReadFavoriteState(fav_last));
        if current_detail_path.is_some() {
            detail_sig().set(DetailState(refreshed_detail));
            detail_progress_sig().set(DetailProgressState(refreshed_prog));
        }
    });
}

fn persist_settings(settings: &AppSettings) {
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    if let Err(err) = operations::save_settings(&db_guard, settings) {
        log::warn!("Failed to save settings: {err}");
    }
}

fn update_settings_and_persist(f: impl FnOnce(&mut AppSettings)) {
    let mut next = settings_sig().get_untracked().0;
    f(&mut next);
    settings_sig().set(SettingsState(next.clone()));
    persist_settings(&next);
}

fn status_rank(status: ReadingStatus) -> u8 {
    match status {
        ReadingStatus::WantToRead => 0,
        ReadingStatus::OnHold => 1,
        ReadingStatus::Completed => 2,
        ReadingStatus::None => 3,
    }
}

/// Pure filter/search/sort helper used by [`filtered_series`] and unit tests.
pub fn filter_and_sort_series(
    items: &[SeriesSummary],
    favorites_only: bool,
    filter: LibraryFilter,
    query: &str,
    sort_key: SortKey,
    sort_asc: bool,
) -> Vec<SeriesSummary> {
    let q = query.trim().to_lowercase();
    let mut list: Vec<SeriesSummary> = items
        .iter()
        .filter(|s| !favorites_only || s.is_favorite)
        .filter(|s| match filter {
            LibraryFilter::All => true,
            LibraryFilter::Comics => s.media_kind == MediaKind::Comic,
            LibraryFilter::Novels => s.media_kind == MediaKind::Novel,
            LibraryFilter::WantToRead => s.status == ReadingStatus::WantToRead,
            LibraryFilter::Completed => s.status == ReadingStatus::Completed,
            LibraryFilter::OnHold => s.status == ReadingStatus::OnHold,
            LibraryFilter::Favorites => s.is_favorite,
        })
        .filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q))
        .cloned()
        .collect();

    list.sort_by(|a, b| {
        let ord = match sort_key {
            SortKey::Name => {
                let na = a.name.to_lowercase();
                let nb = b.name.to_lowercase();
                scanner::natural_cmp(&na, &nb)
            }
            SortKey::Status => status_rank(a.status)
                .cmp(&status_rank(b.status))
                .then_with(|| {
                    let na = a.name.to_lowercase();
                    let nb = b.name.to_lowercase();
                    scanner::natural_cmp(&na, &nb)
                }),
        };
        if sort_asc { ord } else { ord.reverse() }
    });
    list
}

/// Pure zoom clamping helper (`0.25..=5.0`).
pub fn clamp_zoom(scale: f32) -> f32 {
    if !scale.is_finite() {
        return 1.0;
    }
    scale.clamp(0.25, 5.0)
}

/// Pure total-page helper for Single vs Double page layout.
pub fn compute_total_pages(image_count: usize, is_double: bool) -> usize {
    if image_count == 0 {
        0
    } else if is_double {
        image_count.div_ceil(2)
    } else {
        image_count
    }
}

/// Pure 1-based page number display helper for Single vs Double page layout.
pub fn compute_display_page(page_index: usize, image_count: usize, is_double: bool) -> usize {
    if image_count == 0 {
        0
    } else if is_double {
        (page_index / 2) + 1
    } else {
        page_index + 1
    }
}

/// Resolves a 1-based page jump input string into a clamped 0-based page index,
/// aligning to spread start (`even` index) when `is_double` is active.
pub fn resolve_jump_page_index(
    raw: &str,
    total_images: usize,
    is_double: bool,
) -> Option<usize> {
    if total_images == 0 {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = match trimmed.parse::<usize>() {
        Ok(n) => n,
        Err(e) if *e.kind() == std::num::IntErrorKind::PosOverflow => total_images,
        Err(_) => return None,
    };
    let page_1based = parsed.clamp(1, total_images);
    let idx = page_1based - 1;
    Some(if is_double { idx & !1 } else { idx })
}

// ── Initialization & Notices ────────────────────────────────────────────────

/// Initializes the store with a database at `db_path` (or the default `%LOCALAPPDATA%\Mango\mango.redb`).
pub fn init_with_db_path(db_path: Option<PathBuf>) {
    let capture_owner = Owner::current();
    root_owner_sig().set(RootOwnerState(Some(capture_owner)));
    let opened = match db_path {
        Some(p) => db::open_at(&p),
        None => db::open_default(),
    };
    match opened {
        Ok(database) => {
            let loaded_settings = operations::get_settings(&database).unwrap_or_default();
            let loc = Locale::from_code(&loaded_settings.language);
            let arc = Arc::new(Mutex::new(database));
            batch(|| {
                db_sig().set(DbHandle(Some(Arc::clone(&arc))));
                settings_sig().set(SettingsState(loaded_settings.clone()));
                locale_sig().set(LocaleState(loc));
                set_bento_locale(BentoLocale::from_code(loc.as_code()));
                last_collection_sig().set(LastCollectionRoute(Route::Library));
            });
            loaded_settings.theme.apply();
            if !loaded_settings.accent_color.is_empty()
                && !loaded_settings.accent_color.eq_ignore_ascii_case("default")
            {
                let _ = bento::theme_accent::apply_accent_theme(
                    crate::MANGO_THEME_JSON,
                    &loaded_settings.accent_color,
                );
            }
            let guard = arc.lock();
            reload_from_db_handle(&guard);
        }
        Err(err) => {
            log::error!("Failed to initialize Mango database: {err}");
            notices().notify_bad(err);
        }
    }
}

/// Standard desktop startup initialization: opens default DB and scans configured directories.
pub fn load() {
    init_with_db_path(None);
    if !settings_sig().get_untracked().0.comic_root_dirs.is_empty() {
        scan_library();
    }
}

/// Global floating toast notice controller.
pub fn notices() -> NoticeCenter {
    NoticeCenter::global()
}

// ── Navigation ──────────────────────────────────────────────────────────────

pub fn route() -> Route {
    route_sig().get().0
}

pub fn navigate(next: Route) {
    if matches!(next, Route::Library | Route::Favorites) {
        last_collection_sig().set(LastCollectionRoute(next.clone()));
    }
    if matches!(
        route_sig().get_untracked().0,
        Route::Reader { .. } | Route::NovelReader { .. }
    ) && !matches!(next, Route::Reader { .. } | Route::NovelReader { .. })
    {
        reader_flush_progress();
    }
    route_sig().set(ActiveRoute(next));
}

pub fn open_detail(series_path: String) {
    detail_edit_mode_sig().set(DetailEditModeState(false));
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let detail = operations::get_series(&db_guard, &series_path).map(to_detail);
        let prog = operations::get_reading_progress(&db_guard, &series_path)
            .ok()
            .flatten();
        batch(|| {
            detail_sig().set(DetailState(detail));
            detail_progress_sig().set(DetailProgressState(prog));
        });
    }
    navigate(Route::Detail(series_path));
}

/// Opens a series: jumps straight to Reader when `auto_read_single` is enabled and there is 1 chapter.
pub fn open_series(series_path: String) {
    let auto_single = settings_sig().get_untracked().0.auto_read_single;
    if auto_single && let Some(db_arc) = current_db() {
        let maybe_chapter = {
            let db_guard = db_arc.lock();
            operations::get_series(&db_guard, &series_path).and_then(|rec| {
                if rec.chapters.len() == 1 {
                    Some(rec.chapters[0].path.clone())
                } else {
                    None
                }
            })
        };
        if let Some(ch_path) = maybe_chapter {
            open_reader(series_path, ch_path);
            return;
        }
    }
    open_detail(series_path);
}

pub fn active_tab_route() -> Route {
    match route_sig().get().0 {
        Route::Detail(_) | Route::Reader { .. } | Route::NovelReader { .. } => {
            last_collection_sig().get().0
        }
        other => other,
    }
}

pub fn go_back_from_detail() {
    let prev = last_collection_sig().get_untracked().0;
    let target = match prev {
        Route::Favorites => Route::Favorites,
        _ => Route::Library,
    };
    navigate(target);
}

pub fn go_back_from_reader() {
    reader_flush_progress();
    let sr_path = reader_series_sig().get_untracked().0;
    if sr_path.is_empty() {
        navigate(Route::Library);
    } else {
        open_detail(sr_path);
    }
}

// ── Library & Favorites ─────────────────────────────────────────────────────

pub fn all_series() -> Vec<SeriesSummary> {
    all_series_sig().get().0
}

pub fn filtered_series(favorites_only: bool) -> Vec<SeriesSummary> {
    let items = all_series_sig().get().0;
    let filter = filter_sig().get().0;
    let query = search_query_sig().get().0;
    let st = settings_sig().get().0;
    filter_and_sort_series(&items, favorites_only, filter, &query, st.sort_key, st.sort_asc)
}

pub fn total_series_count() -> usize {
    all_series_sig().with(|s| s.0.len())
}

pub fn favorites_count() -> usize {
    all_series_sig().with(|s| s.0.iter().filter(|x| x.is_favorite).count())
}

pub fn is_scanning() -> bool {
    scanning_sig().get().0
}

pub fn scan_library() {
    if scanning_sig().get_untracked().0 {
        return;
    }
    let Some(db_arc) = current_db() else {
        return;
    };
    let dirs = settings_sig().get_untracked().0.comic_root_dirs;
    let loc = locale_sig().get_untracked().0;
    scanning_sig().set(ScanningState(true));

    spawn_root(async move {
        let outcome = blocking(move || -> Result<crate::db::models::ScanResult, String> {
            let scanned = scanner::scan_library(&dirs);
            let db_guard = db_arc.lock();
            let res = scanner::merge_into_db(&db_guard, scanned)?;
            let _ = operations::prune_missing(&db_guard);
            Ok(res)
        })
        .await;

        scanning_sig().set(ScanningState(false));
        match outcome {
            Ok(Ok(res)) => {
                refresh_series();
                notices().notify_ok(i18n::scan_complete_msg(loc, res.added, res.total_series));
            }
            Ok(Err(err)) => {
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
            Err(err) => {
                notices().notify_bad(format!("{}: {err}", i18n::t(loc, "NoticeScanFailed")));
            }
        }
    });
}

pub fn refresh_series() {
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    reload_from_db_handle(&db_guard);
}

pub fn search_query() -> String {
    search_query_sig().get().0
}

pub fn set_search_query(query: impl Into<String>) {
    search_query_sig().set(SearchQueryState(query.into()));
}

pub fn status_filter() -> LibraryFilter {
    filter_sig().get().0
}

pub fn set_status_filter(filter: LibraryFilter) {
    filter_sig().set(FilterState(filter));
}

pub fn sort_key() -> SortKey {
    settings_sig().get().0.sort_key
}

pub fn sort_asc() -> bool {
    settings_sig().get().0.sort_asc
}

pub fn toggle_sort(key: SortKey) {
    update_settings_and_persist(|s| {
        if s.sort_key == key {
            s.sort_asc = !s.sort_asc;
        } else {
            s.sort_key = key;
            s.sort_asc = true;
        }
    });
}

pub fn select_mode() -> bool {
    select_mode_sig().get().0
}

pub fn toggle_select_mode() {
    let next = !select_mode_sig().get_untracked().0;
    batch(|| {
        select_mode_sig().set(SelectModeState(next));
        if !next {
            selected_paths_sig().set(SelectedPathsState(Vec::new()));
        }
    });
}

pub fn exit_select_mode() {
    batch(|| {
        select_mode_sig().set(SelectModeState(false));
        selected_paths_sig().set(SelectedPathsState(Vec::new()));
    });
}

pub fn selected_paths() -> Vec<String> {
    selected_paths_sig().get().0
}

pub fn selected_count() -> usize {
    selected_paths_sig().with(|s| s.0.len())
}

pub fn is_selected(path: &str) -> bool {
    selected_paths_sig().with(|s| s.0.iter().any(|p| p == path))
}

pub fn toggle_selected(path: &str) {
    selected_paths_sig().update(|s| {
        if let Some(pos) = s.0.iter().position(|p| p == path) {
            s.0.remove(pos);
        } else {
            s.0.push(path.to_owned());
        }
    });
}

pub fn clear_selection() {
    selected_paths_sig().set(SelectedPathsState(Vec::new()));
}

pub fn batch_toggle_favorite() {
    let paths = selected_paths_sig().get_untracked().0;
    if paths.is_empty() {
        return;
    }
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let all_fav = paths.iter().all(|p| {
            operations::get_series(&db_guard, p)
                .map(|s| s.is_favorite)
                .unwrap_or(false)
        });
        let _ = operations::batch_update(&db_guard, &paths, |s| s.is_favorite = !all_fav);
        reload_from_db_handle(&db_guard);
    }
    exit_select_mode();
}

pub fn batch_set_status(status: ReadingStatus) {
    let paths = selected_paths_sig().get_untracked().0;
    if paths.is_empty() {
        return;
    }
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::batch_update(&db_guard, &paths, |s| s.status = status);
        reload_from_db_handle(&db_guard);
    }
    exit_select_mode();
}

pub fn toggle_favorite(path: &str) {
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::update_series(&db_guard, path, |s| s.is_favorite = !s.is_favorite);
        reload_from_db_handle(&db_guard);
    }
}

pub fn set_series_status(path: &str, status: ReadingStatus) {
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        let _ = operations::update_series(&db_guard, path, |s| s.status = status);
        reload_from_db_handle(&db_guard);
    }
}

pub fn last_read_summary(favorites_only: bool) -> Option<ContinueReadingInfo> {
    if favorites_only {
        last_read_fav_sig().get().0
    } else {
        last_read_lib_sig().get().0
    }
}

// ── Detail ──────────────────────────────────────────────────────────────────

pub fn detail() -> Option<SeriesDetail> {
    detail_sig().get().0
}

pub fn detail_progress() -> Option<ReadingProgress> {
    detail_progress_sig().get().0
}

pub fn detail_edit_mode() -> bool {
    detail_edit_mode_sig().get().0
}

pub fn set_detail_edit_mode(open: bool) {
    detail_edit_mode_sig().set(DetailEditModeState(open));
}

pub fn toggle_detail_edit_mode() {
    let next = !detail_edit_mode_sig().get_untracked().0;
    detail_edit_mode_sig().set(DetailEditModeState(next));
}

pub fn update_series_meta(
    path: String,
    name: String,
    author: Option<String>,
    language: Option<String>,
    r#type: Option<String>,
    tags: Vec<String>,
    summary: Option<String>,
) -> Result<(), String> {
    let Some(db_arc) = current_db() else {
        let loc = locale_sig().get_untracked().0;
        return Err(i18n::t(loc, "ErrorDbUnavailable").to_owned());
    };
    let clean_name = name.trim().to_owned();
    let final_name = if clean_name.is_empty() {
        path.rsplit_once(['/', '\\'])
            .map(|(_, n)| n.to_owned())
            .unwrap_or_else(|| path.clone())
    } else {
        clean_name
    };
    let clean_opt = |opt: Option<String>| -> Option<String> {
        opt.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
    };
    let author = clean_opt(author);
    let language = clean_opt(language);
    let r#type = clean_opt(r#type);
    let summary = clean_opt(summary);

    {
        let db_guard = db_arc.lock();
        operations::update_series(&db_guard, &path, |s| {
            s.name = final_name.clone();
            s.author = author.clone();
            s.language = language.clone();
            s.r#type = r#type.clone();
            s.tags = tags.clone();
            s.summary = summary.clone();
        })?;
        reload_from_db_handle(&db_guard);
    }
    let loc = locale_sig().get_untracked().0;
    notices().notify_ok(i18n::t(loc, "NoticeSaved"));
    Ok(())
}

pub fn set_series_cover(path: String, cover_path: String) -> Result<(), String> {
    let Some(db_arc) = current_db() else {
        let loc = locale_sig().get_untracked().0;
        return Err(i18n::t(loc, "ErrorDbUnavailable").to_owned());
    };
    {
        let db_guard = db_arc.lock();
        operations::update_series(&db_guard, &path, |s| s.cover_path = Some(cover_path.clone()))?;
        reload_from_db_handle(&db_guard);
    }
    request_image(&cover_path);
    Ok(())
}

// ── Quick Edit Modal ────────────────────────────────────────────────────────

pub fn quick_edit_open() -> bool {
    quick_edit_open_sig().get().0
}

pub fn quick_edit_draft() -> EditDraft {
    quick_edit_draft_sig().get().0
}

pub fn open_quick_edit(path: &str) {
    let Some(db_arc) = current_db() else {
        return;
    };
    let rec = {
        let db_guard = db_arc.lock();
        operations::get_series(&db_guard, path)
    };
    if let Some(r) = rec {
        let draft = EditDraft {
            path: r.path,
            name: r.name,
            author: r.author.unwrap_or_default(),
            language: r.language.unwrap_or_default(),
            r#type: r.r#type.unwrap_or_default(),
            tags: r.tags,
            summary: r.summary.unwrap_or_default(),
        };
        batch(|| {
            quick_edit_draft_sig().set(QuickEditDraftState(draft));
            quick_edit_open_sig().set(QuickEditOpenState(true));
        });
    }
}

pub fn close_quick_edit() {
    quick_edit_open_sig().set(QuickEditOpenState(false));
}

pub fn set_quick_edit_name(v: impl Into<String>) {
    quick_edit_draft_sig().update(|d| d.0.name = v.into());
}
pub fn set_quick_edit_author(v: impl Into<String>) {
    quick_edit_draft_sig().update(|d| d.0.author = v.into());
}
pub fn set_quick_edit_language(v: impl Into<String>) {
    quick_edit_draft_sig().update(|d| d.0.language = v.into());
}
pub fn set_quick_edit_type(v: impl Into<String>) {
    quick_edit_draft_sig().update(|d| d.0.r#type = v.into());
}
pub fn set_quick_edit_tags(tags: Vec<String>) {
    quick_edit_draft_sig().update(|d| d.0.tags = tags);
}
pub fn set_quick_edit_summary(v: impl Into<String>) {
    quick_edit_draft_sig().update(|d| d.0.summary = v.into());
}

pub fn save_quick_edit() {
    let d = quick_edit_draft_sig().get_untracked().0;
    if d.path.is_empty() {
        close_quick_edit();
        return;
    }
    if let Err(err) = update_series_meta(
        d.path,
        d.name,
        Some(d.author),
        Some(d.language),
        Some(d.r#type),
        d.tags,
        Some(d.summary),
    ) {
        notices().notify_bad(err);
    } else {
        close_quick_edit();
    }
}

// ── Cover Picker Modal ──────────────────────────────────────────────────────

pub fn cover_picker_open() -> bool {
    cover_picker_open_sig().get().0
}

pub fn cover_picker_target_path() -> Option<String> {
    cover_picker_target_sig().get().0
}

pub fn cover_candidates() -> Vec<String> {
    cover_candidates_sig().get().0
}

pub fn open_cover_picker(series_path: &str) {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(db_arc) = current_db() {
        let db_guard = db_arc.lock();
        if let Some(rec) = operations::get_series(&db_guard, series_path) {
            for ch in rec.chapters.iter().take(3) {
                let imgs = if ch.images.is_empty() {
                    scanner::scan_series(&ch.path)
                        .into_iter()
                        .flat_map(|c| c.images)
                        .collect()
                } else {
                    ch.images.clone()
                };
                for img in imgs.into_iter().take(6) {
                    if !candidates.contains(&img) {
                        candidates.push(img);
                    }
                }
            }
        }
    }
    for path in candidates.iter().take(12) {
        request_image(path);
    }
    batch(|| {
        cover_picker_target_sig().set(CoverPickerTargetState(Some(series_path.to_owned())));
        cover_candidates_sig().set(CoverCandidatesState(candidates));
        cover_picker_open_sig().set(CoverPickerOpenState(true));
    });
}

pub fn close_cover_picker() {
    cover_picker_open_sig().set(CoverPickerOpenState(false));
}

pub fn cover_candidate_src(img_path: &str) -> Option<ImageSrc> {
    image_src_for(img_path)
}

pub fn pick_cover(cover_path: &str) {
    let Some(target) = cover_picker_target_sig().get_untracked().0 else {
        close_cover_picker();
        return;
    };
    if let Err(err) = set_series_cover(target, cover_path.to_owned()) {
        notices().notify_bad(err);
    }
    close_cover_picker();
}

// ── Async Image Source Resolution ───────────────────────────────────────────

/// Tracked lookup for any resolved cover, thumbnail, or reader page [`ImageSrc`].
pub fn image_src_for(path: &str) -> Option<ImageSrc> {
    image_cache_sig().with(|m| m.0.get(path).cloned())
}

/// Requests asynchronous resolution of `path` into [`image_src_for`] if not already cached or in flight.
pub fn request_image(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    if image_cache_sig().with_untracked(|m| m.0.contains_key(path)) {
        return;
    }
    {
        let mut inflight = IN_FLIGHT_IMAGES.lock();
        if !inflight.insert(path.to_owned()) {
            return;
        }
    }
    let key = path.to_owned();
    spawn_root(async move {
        let _guard = InFlightGuard(key.clone());
        let key_bg = key.clone();
        let res = blocking(move || image_loader::load_image_src(&key_bg)).await;
        if let Ok(Ok(src)) = res {
            image_cache_sig().update(|cache| {
                if cache.0.len() > 512 {
                    cache.0.clear();
                }
                cache.0.insert(key, src);
            });
        }
    });
}

// ── Reader ──────────────────────────────────────────────────────────────────

pub fn open_reader(series_path: String, chapter_path: String) {
    let is_novel = current_db()
        .and_then(|db_arc| operations::get_series(&db_arc.lock(), &series_path))
        .is_some_and(|r| r.media_kind == MediaKind::Novel)
        || scanner::novel::is_novel_file(&series_path)
        || chapter_path.contains("::epub::")
        || chapter_path.contains("::txt::")
        || scanner::novel::is_txt(&chapter_path);

    if is_novel {
        open_novel_reader(series_path, chapter_path);
        return;
    }

    if matches!(
        route_sig().get_untracked().0,
        Route::Reader { .. } | Route::NovelReader { .. }
    ) {
        reader_flush_progress();
    }
    batch(|| {
        reader_series_sig().set(ReaderSeriesState(series_path.clone()));
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        reader_loading_sig().set(ReaderLoadingState(true));
        reader_images_sig().set(ReaderImagesState(Vec::new()));
        reader_page_sig().set(ReaderPageState(0));
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
        reader_hud_sig().set(ReaderHudVisibleState(true));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_pj_draft_sig().set(ReaderPageJumpDraftState(String::new()));
    });
    navigate(Route::Reader {
        series_path: series_path.clone(),
        chapter_path: chapter_path.clone(),
    });
    load_reader_chapter(series_path, chapter_path, true);
}

fn load_reader_chapter(series_path: String, chapter_path: String, restore_progress: bool) {
    let Some(db_arc) = current_db() else {
        reader_loading_sig().set(ReaderLoadingState(false));
        return;
    };

    reader_loading_sig().set(ReaderLoadingState(true));
    let sr_clone = series_path.clone();
    let ch_clone = chapter_path.clone();

    spawn_root(async move {
        let data = blocking(move || {
            let db_guard = db_arc.lock();
            let rec = operations::get_series(&db_guard, &sr_clone);
            let mut chapters: Vec<ChapterSummary> = rec
                .as_ref()
                .map(|r| {
                    r.chapters
                        .iter()
                        .map(|c| ChapterSummary {
                            name: c.name.clone(),
                            path: c.path.clone(),
                            images: c.images.clone(),
                            image_count: c.image_count,
                        })
                        .collect()
                })
                .unwrap_or_default();

            if chapters.is_empty() && !sr_clone.is_empty() {
                chapters = scanner::scan_series(&sr_clone);
            }

            let mut images = chapters
                .iter()
                .find(|c| c.path == ch_clone)
                .map(|c| c.images.clone())
                .unwrap_or_default();

            if images.is_empty() {
                images = scanner::scan_series(&ch_clone)
                    .into_iter()
                    .flat_map(|c| c.images)
                    .collect();
            }

            let start_page = if restore_progress && !sr_clone.is_empty() {
                operations::get_reading_progress(&db_guard, &sr_clone)
                    .ok()
                    .flatten()
                    .filter(|p| p.chapter_path == ch_clone)
                    .map(|p| (p.page_index as usize).min(images.len().saturating_sub(1)))
                    .unwrap_or(0)
            } else {
                0
            };

            (chapters, images, start_page)
        })
        .await;

        // Ignore stale result if user navigated away.
        if reader_chapter_sig().get_untracked().0 != chapter_path {
            return;
        }

        if let Ok((chapters, images, start_page)) = data {
            let ch_idx = chapters
                .iter()
                .position(|c| c.path == chapter_path)
                .unwrap_or(0);
            batch(|| {
                reader_chapters_sig().set(ReaderChaptersState(chapters));
                reader_chapter_idx_sig().set(ReaderChapterIdxState(ch_idx));
                reader_images_sig().set(ReaderImagesState(images));
                reader_page_sig().set(ReaderPageState(start_page));
                reader_loading_sig().set(ReaderLoadingState(false));
            });
            preload_reader_window(start_page);
        } else {
            reader_loading_sig().set(ReaderLoadingState(false));
        }
    });
}

fn preload_reader_window(start_page: usize) {
    let images = reader_images_sig().get_untracked().0;
    if images.is_empty() {
        return;
    }
    let is_double = reader_is_double_untracked();
    let end = (start_page + if is_double { 6 } else { 5 }).min(images.len());
    for img in images.iter().take(end).skip(start_page) {
        request_image(img);
    }
}

fn reader_is_double_untracked() -> bool {
    let st = settings_sig().get_untracked().0;
    st.reading_mode == ReadingMode::PageFlip && st.layout == PageLayout::Double
}

fn schedule_debounced_progress_save() {
    let next_seq = reader_save_seq_sig().get_untracked().0.wrapping_add(1);
    reader_save_seq_sig().set(ReaderSaveSeqState(next_seq));
    set_timeout_root(Duration::from_millis(500), move || {
        if reader_save_seq_sig().get_untracked().0 == next_seq {
            reader_flush_progress();
        }
    });
}

pub fn reader_flush_progress() {
    let series_path = reader_series_sig().get_untracked().0;
    let chapter_path = reader_chapter_sig().get_untracked().0;
    if series_path.is_empty() || chapter_path.is_empty() {
        return;
    }
    let page = reader_page_sig().get_untracked().0 as u32;
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    let is_fav = operations::get_series(&db_guard, &series_path)
        .map(|s| s.is_favorite)
        .unwrap_or(false);
    let prog = ReadingProgress {
        series_path: series_path.clone(),
        chapter_path,
        page_index: page,
        updated_at: chrono::Utc::now().to_rfc3339(),
    };
    if let Err(err) = operations::save_reading_progress(&db_guard, &prog, is_fav) {
        log::warn!("Failed to save reading progress: {err}");
    } else {
        let lib_last = operations::get_last_read_series(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        let fav_last = operations::get_last_read_favorite(&db_guard)
            .ok()
            .flatten()
            .and_then(|p| build_continue_info(&db_guard, &p));
        batch(|| {
            last_read_lib_sig().set(LastReadLibraryState(lib_last));
            last_read_fav_sig().set(LastReadFavoriteState(fav_last));
        });
    }
}

pub fn reader_series_path() -> String {
    reader_series_sig().get().0
}

pub fn reader_chapter_path() -> String {
    reader_chapter_sig().get().0
}

pub fn reader_chapters() -> Vec<ChapterSummary> {
    reader_chapters_sig().get().0
}

pub fn reader_chapter_index() -> usize {
    reader_chapter_idx_sig().get().0
}

pub fn reader_current_chapter_name() -> String {
    let idx = reader_chapter_idx_sig().get().0;
    reader_chapters_sig().with(|chs| {
        chs.0
            .get(idx)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    })
}

pub fn reader_has_prev_chapter() -> bool {
    reader_chapter_idx_sig().get().0 > 0
}

pub fn reader_has_next_chapter() -> bool {
    let idx = reader_chapter_idx_sig().get().0;
    let len = reader_chapters_sig().with(|c| c.0.len());
    idx + 1 < len
}

pub fn reader_images() -> Vec<String> {
    reader_images_sig().get().0
}

pub fn reader_image_count() -> usize {
    reader_images_sig().with(|imgs| imgs.0.len())
}

pub fn reader_loading() -> bool {
    reader_loading_sig().get().0
}

pub fn reader_page() -> usize {
    reader_page_sig().get().0
}

pub fn reader_total_pages() -> usize {
    compute_total_pages(reader_image_count(), reader_is_double())
}

pub fn reader_display_page() -> usize {
    compute_display_page(reader_page(), reader_image_count(), reader_is_double())
}

pub fn reader_image_src(index: usize) -> Option<ImageSrc> {
    let path = reader_images_sig().with(|imgs| imgs.0.get(index).cloned())?;
    image_src_for(&path)
}

pub fn reader_zoom() -> f32 {
    reader_zoom_sig().get().0
}

pub fn reader_pan() -> (f32, f32) {
    reader_pan_sig().get().0
}

pub fn reader_hud_visible() -> bool {
    reader_hud_sig().get().0
        || reader_qs_sig().get().0
        || reader_cp_sig().get().0
        || reader_pj_sig().get().0
}

pub fn set_reader_hud_visible(visible: bool) {
    reader_hud_sig().set(ReaderHudVisibleState(visible));
}

pub fn toggle_reader_hud() {
    if reader_qs_sig().get_untracked().0
        || reader_cp_sig().get_untracked().0
        || reader_pj_sig().get_untracked().0
    {
        close_reader_popovers();
        return;
    }
    let next = !reader_hud_sig().get_untracked().0;
    reader_hud_sig().set(ReaderHudVisibleState(next));
}

pub fn reader_quick_settings_open() -> bool {
    reader_qs_sig().get().0
}

pub fn set_reader_quick_settings_open(open: bool) {
    batch(|| {
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_qs_sig().set(ReaderQuickSettingsState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
        }
    });
}

pub fn toggle_reader_quick_settings() {
    let next = !reader_qs_sig().get_untracked().0;
    set_reader_quick_settings_open(next);
}

pub fn reader_chapter_picker_open() -> bool {
    reader_cp_sig().get().0
}

pub fn set_reader_chapter_picker_open(open: bool) {
    batch(|| {
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_cp_sig().set(ReaderChapterPickerState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
        }
    });
}

pub fn toggle_reader_chapter_picker() {
    let next = !reader_cp_sig().get_untracked().0;
    set_reader_chapter_picker_open(next);
}

pub fn reader_page_jump_open() -> bool {
    reader_pj_sig().get().0
}

pub fn reader_page_jump_draft() -> String {
    reader_pj_draft_sig().get().0
}

pub fn set_reader_page_jump_draft(draft: impl Into<String>) {
    reader_pj_draft_sig().set(ReaderPageJumpDraftState(draft.into()));
}

pub fn set_reader_page_jump_open(open: bool) {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let cur = reader_page_sig().get_untracked().0;
    batch(|| {
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(open));
        if open {
            reader_hud_sig().set(ReaderHudVisibleState(true));
            let initial = if total == 0 {
                String::new()
            } else {
                (cur + 1).min(total).to_string()
            };
            reader_pj_draft_sig().set(ReaderPageJumpDraftState(initial));
        }
    });
}

pub fn reader_jump_to_page_str(raw: &str) -> Option<usize> {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let target = resolve_jump_page_index(raw, total, reader_is_double_untracked());
    reader_pj_sig().set(ReaderPageJumpOpenState(false));
    if let Some(idx) = target {
        reader_set_page(idx);
    }
    target
}

pub fn close_reader_popovers() -> bool {
    let qs = reader_qs_sig().get_untracked().0;
    let cp = reader_cp_sig().get_untracked().0;
    let pj = reader_pj_sig().get_untracked().0;
    if qs || cp || pj {
        batch(|| {
            reader_qs_sig().set(ReaderQuickSettingsState(false));
            reader_cp_sig().set(ReaderChapterPickerState(false));
            reader_pj_sig().set(ReaderPageJumpOpenState(false));
        });
        true
    } else {
        false
    }
}

pub fn reader_mode() -> ReadingMode {
    settings_sig().get().0.reading_mode
}

pub fn reader_layout() -> PageLayout {
    settings_sig().get().0.layout
}

pub fn reader_fit_mode() -> FitMode {
    settings_sig().get().0.fit_mode
}

pub fn reader_rtl() -> bool {
    settings_sig().get().0.rtl
}

pub fn reader_is_scroll() -> bool {
    settings_sig().get().0.reading_mode == ReadingMode::Scroll
}

pub fn reader_is_double() -> bool {
    let st = settings_sig().get().0;
    st.reading_mode == ReadingMode::PageFlip && st.layout == PageLayout::Double
}

pub fn reader_set_page(page: usize) {
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    if total == 0 {
        return;
    }
    let clamped = page.min(total - 1);
    reader_page_sig().set(ReaderPageState(clamped));
    preload_reader_window(clamped);
    schedule_debounced_progress_save();
}

fn reader_prev_page_raw() {
    let cur = reader_page_sig().get_untracked().0;
    let step = if reader_is_double_untracked() { 2 } else { 1 };
    if cur > 0 {
        reader_set_page(cur.saturating_sub(step));
    } else if reader_chapter_idx_sig().get_untracked().0 > 0 {
        reader_prev_chapter();
    }
}

fn reader_next_page_raw() {
    let cur = reader_page_sig().get_untracked().0;
    let total = reader_images_sig().with_untracked(|imgs| imgs.0.len());
    let is_double = reader_is_double_untracked();
    let step = if is_double { 2 } else { 1 };
    let at_last = if is_double {
        cur + 2 >= total
    } else {
        cur + 1 >= total
    };
    if at_last {
        let idx = reader_chapter_idx_sig().get_untracked().0;
        let len = reader_chapters_sig().with_untracked(|c| c.0.len());
        if idx + 1 < len {
            reader_next_chapter();
        }
    } else if cur + step < total {
        reader_set_page(cur + step);
    }
}

pub fn reader_prev_page() {
    if settings_sig().get_untracked().0.rtl {
        reader_next_page_raw();
    } else {
        reader_prev_page_raw();
    }
}

pub fn reader_next_page() {
    if settings_sig().get_untracked().0.rtl {
        reader_prev_page_raw();
    } else {
        reader_next_page_raw();
    }
}

pub fn reader_go_to_chapter(index: usize) {
    let chapters = reader_chapters_sig().get_untracked().0;
    let Some(ch) = chapters.get(index).cloned() else {
        return;
    };
    reader_flush_progress();
    let series_path = reader_series_sig().get_untracked().0;
    batch(|| {
        reader_cp_sig().set(ReaderChapterPickerState(false));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_pj_sig().set(ReaderPageJumpOpenState(false));
        reader_pj_draft_sig().set(ReaderPageJumpDraftState(String::new()));
        reader_chapter_sig().set(ReaderChapterState(ch.path.clone()));
        reader_chapter_idx_sig().set(ReaderChapterIdxState(index));
        reader_images_sig().set(ReaderImagesState(Vec::new()));
        reader_page_sig().set(ReaderPageState(0));
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
        route_sig().set(ActiveRoute(Route::Reader {
            series_path: series_path.clone(),
            chapter_path: ch.path.clone(),
        }));
    });
    load_reader_chapter(series_path, ch.path, false);
}

pub fn reader_prev_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx > 0 {
        reader_go_to_chapter(idx - 1);
    }
}

pub fn reader_next_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    let len = reader_chapters_sig().with_untracked(|c| c.0.len());
    if idx + 1 < len {
        reader_go_to_chapter(idx + 1);
    }
}

pub fn reader_set_zoom(scale: f32) {
    reader_zoom_sig().set(ReaderZoomState(clamp_zoom(scale)));
}

pub fn reader_zoom_by(delta: f32) {
    let cur = reader_zoom_sig().get_untracked().0;
    reader_set_zoom(cur + delta);
}

pub fn reader_reset_zoom() {
    batch(|| {
        reader_zoom_sig().set(ReaderZoomState(1.0));
        reader_pan_sig().set(ReaderPanState((0.0, 0.0)));
    });
}

pub fn reader_set_pan(x: f32, y: f32) {
    reader_pan_sig().set(ReaderPanState((x, y)));
}

pub fn reader_pan_by(dx: f32, dy: f32) {
    let (x, y) = reader_pan_sig().get_untracked().0;
    reader_pan_sig().set(ReaderPanState((x + dx, y + dy)));
}

pub fn reader_set_mode(mode: ReadingMode) {
    set_reading_mode(mode);
}

pub fn reader_set_layout(layout: PageLayout) {
    set_page_layout(layout);
    let page = reader_page_sig().get_untracked().0;
    preload_reader_window(page);
}

pub fn reader_set_fit_mode(fit: FitMode) {
    set_fit_mode(fit);
}

pub fn reader_toggle_rtl() {
    let next = !settings_sig().get_untracked().0.rtl;
    set_rtl(next);
}

// ── Settings, Locale, Theme, About ──────────────────────────────────────────

pub fn settings() -> AppSettings {
    settings_sig().get().0
}

pub fn locale() -> Locale {
    locale_sig().get().0
}

pub fn set_locale(next: Locale) {
    locale_sig().set(LocaleState(next));
    set_bento_locale(BentoLocale::from_code(next.as_code()));
    update_settings_and_persist(|s| s.language = next.as_code().to_owned());
}

pub fn toggle_locale() {
    let next = locale_sig().get_untracked().0.toggle();
    set_locale(next);
}

pub fn theme_mode() -> ThemeMode {
    settings_sig().get().0.theme
}

pub fn set_theme_mode(mode: ThemeMode) {
    mode.apply();
    update_settings_and_persist(|s| s.theme = mode);
}

pub fn accent_color() -> String {
    settings_sig().get().0.accent_color
}

pub fn set_accent_color(accent: String) {
    let trimmed = accent.trim().to_owned();
    if trimmed.is_empty() {
        return;
    }
    let resolved = if trimmed.eq_ignore_ascii_case("default") {
        "default".to_owned()
    } else if bento::theme_accent::resolve_accent_hex(&trimmed).is_some() {
        trimmed
    } else {
        return;
    };
    update_settings_and_persist(|s| s.accent_color = resolved.clone());
    let _ = bento::theme_accent::apply_accent_theme(crate::MANGO_THEME_JSON, &resolved);
}

pub fn reader_show_status_bar() -> bool {
    settings_sig().get().0.reader_show_status_bar
}

pub fn set_reader_show_status_bar(visible: bool) {
    update_settings_and_persist(|s| s.reader_show_status_bar = visible);
}

pub fn close_behavior() -> crate::db::models::CloseBehavior {
    settings_sig().get().0.close_behavior
}

pub fn close_behavior_untracked() -> crate::db::models::CloseBehavior {
    settings_sig().get_untracked().0.close_behavior
}

pub fn set_close_behavior(behavior: crate::db::models::CloseBehavior) {
    update_settings_and_persist(|s| s.close_behavior = behavior);
}

pub fn set_reading_mode(mode: ReadingMode) {
    update_settings_and_persist(|s| s.reading_mode = mode);
}

pub fn set_page_layout(layout: PageLayout) {
    update_settings_and_persist(|s| s.layout = layout);
}

pub fn set_fit_mode(fit_mode: FitMode) {
    update_settings_and_persist(|s| s.fit_mode = fit_mode);
}

pub fn set_rtl(rtl: bool) {
    update_settings_and_persist(|s| s.rtl = rtl);
}

pub fn set_auto_read_single(enabled: bool) {
    update_settings_and_persist(|s| s.auto_read_single = enabled);
}

pub fn add_root_dir(dir: String) {
    let trimmed = dir.trim().to_owned();
    if trimmed.is_empty() {
        return;
    }
    let mut added = false;
    update_settings_and_persist(|s| {
        if !s.comic_root_dirs.contains(&trimmed) {
            s.comic_root_dirs.push(trimmed);
            added = true;
        }
    });
    if added {
        let loc = locale_sig().get_untracked().0;
        notices().notify_ok(i18n::t(loc, "NoticeDirAdded"));
        scan_library();
    }
}

pub fn remove_root_dir(dir: &str) {
    let mut removed = false;
    let mut remaining_dirs: Vec<String> = Vec::new();
    update_settings_and_persist(|s| {
        let before = s.comic_root_dirs.len();
        s.comic_root_dirs.retain(|d| d != dir);
        removed = s.comic_root_dirs.len() != before;
        remaining_dirs = s.comic_root_dirs.clone();
    });
    if removed {
        if let Some(db_arc) = current_db() {
            let db_guard = db_arc.lock();
            let _ = operations::prune_series_outside_roots(&db_guard, &remaining_dirs);
            reload_from_db_handle(&db_guard);
        }
        let valid_paths: std::collections::HashSet<String> = all_series_sig()
            .with_untracked(|list| list.0.iter().map(|s| s.path.clone()).collect());
        selected_paths_sig().update(|sel| sel.0.retain(|p| valid_paths.contains(p)));
        let active_series = match route_sig().get_untracked().0 {
            Route::Detail(p) => Some(p),
            Route::Reader { series_path, .. } | Route::NovelReader { series_path, .. } => {
                Some(series_path)
            }
            _ => None,
        };
        if let Some(p) = active_series
            && !valid_paths.contains(&p)
        {
            batch(|| {
                detail_sig().set(DetailState(None));
                detail_progress_sig().set(DetailProgressState(None));
            });
            navigate(Route::Library);
        }
        let loc = locale_sig().get_untracked().0;
        notices().notify_info(i18n::t(loc, "NoticeDirRemoved"));
    }
}

// ── Novel Reader ────────────────────────────────────────────────────────────

pub fn novel_blocks() -> Vec<NovelBlock> {
    novel_blocks_sig().get().0
}

pub fn novel_char_offset() -> usize {
    novel_char_offset_sig().get().0
}

pub fn novel_error() -> Option<String> {
    novel_error_sig().get().0
}

pub fn set_novel_page_mode(mode: NovelPageMode) {
    update_settings_and_persist(|s| s.novel_page_mode = mode);
}

pub fn set_novel_theme(preset: NovelThemePreset) {
    update_settings_and_persist(|s| s.novel_theme = preset);
}

pub fn set_novel_columns(cols: NovelColumns) {
    update_settings_and_persist(|s| s.novel_columns = cols);
}

pub fn set_novel_font_size(size: u32) {
    update_settings_and_persist(|s| s.novel_font_size = size.clamp(10, 40));
}

pub fn set_novel_line_height_pct(pct: u32) {
    update_settings_and_persist(|s| s.novel_line_height_pct = pct.clamp(110, 300));
}

pub fn set_novel_padding(pad: u32) {
    update_settings_and_persist(|s| s.novel_padding = pad.clamp(4, 320));
}

pub fn set_novel_vertical_padding(pad: u32) {
    update_settings_and_persist(|s| s.novel_vertical_padding = pad.clamp(4, 80));
}

pub fn set_novel_paragraph_spacing(gap: u32) {
    update_settings_and_persist(|s| s.novel_paragraph_spacing = gap.clamp(0, 36));
}

pub fn set_novel_convert_sc(enabled: bool) {
    update_settings_and_persist(|s| s.novel_convert_sc = enabled);
}

fn sanitize_filename_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "page".to_owned()
    } else {
        trimmed.chars().take(60).collect()
    }
}

fn image_ext_from_bytes(bytes: &[u8]) -> &'static str {
    match image_loader::mime_from_bytes(bytes) {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/avif" => "avif",
        _ => "jpg",
    }
}

/// Saves the comic page at `page_idx` (disk file or CBZ/ZIP archive entry) via a Save dialog.
pub fn save_reader_page_image(page_idx: usize) {
    let Some(img_path) = reader_images_sig().with_untracked(|imgs| imgs.0.get(page_idx).cloned())
    else {
        return;
    };
    let series_name = detail_sig()
        .with_untracked(|d| d.0.as_ref().map(|s| s.name.clone()))
        .unwrap_or_else(|| {
            let sp = reader_series_sig().get_untracked().0;
            std::path::Path::new(&sp)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "mango".to_owned())
        });
    let ch_name = reader_current_chapter_name();
    let is_zh = locale_sig().get_untracked().0 == Locale::ZhCn;

    spawn_root(async move {
        let path_bg = img_path.clone();
        let bytes_res = blocking(move || image_loader::read_image_bytes(&path_bg)).await;
        let bytes = match bytes_res {
            Ok(Ok(b)) if !b.is_empty() => b,
            Ok(Err(e)) => {
                notices().notify_bad(if is_zh {
                    format!("读取图片失败：{e}")
                } else {
                    format!("Failed to read image: {e}")
                });
                return;
            }
            _ => {
                notices().notify_bad(if is_zh {
                    "图片尚未加载完成"
                } else {
                    "Image not loaded yet"
                });
                return;
            }
        };

        let ext = image_ext_from_bytes(&bytes);
        let safe_series = sanitize_filename_segment(&series_name);
        let safe_ch = sanitize_filename_segment(&ch_name);
        let filename = format!("{safe_series}_{safe_ch}_p{:03}.{ext}", page_idx + 1);

        let dialog = nsh_core::file_dialog::SaveDialog::new()
            .file_name(&filename)
            .filter(nsh_core::file_dialog::FileFilter::new(
                "Image",
                [ext, "jpg", "png", "webp"],
            ));
        match pick_save_path(dialog).await {
            Ok(Some(dest)) => match std::fs::write(&dest, &bytes) {
                Ok(()) => notices().notify_ok(if is_zh {
                    format!("已保存到 {}", dest.display())
                } else {
                    format!("Saved to {}", dest.display())
                }),
                Err(e) => notices().notify_bad(if is_zh {
                    format!("保存失败：{e}")
                } else {
                    format!("Save failed: {e}")
                }),
            },
            Ok(None) => {}
            Err(e) => notices().notify_bad(if is_zh {
                format!("无法打开保存对话框：{e}")
            } else {
                format!("Save dialog failed: {e}")
            }),
        }
    });
}

pub fn open_novel_reader(series_path: String, chapter_path: String) {
    if matches!(
        route_sig().get_untracked().0,
        Route::Reader { .. } | Route::NovelReader { .. }
    ) {
        reader_flush_progress();
    }
    batch(|| {
        reader_series_sig().set(ReaderSeriesState(series_path.clone()));
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        reader_loading_sig().set(ReaderLoadingState(true));
        novel_blocks_sig().set(NovelBlocksState(Vec::new()));
        novel_char_offset_sig().set(NovelCharOffsetState(0));
        novel_error_sig().set(NovelErrorState(None));
        reader_hud_sig().set(ReaderHudVisibleState(true));
        reader_qs_sig().set(ReaderQuickSettingsState(false));
        reader_cp_sig().set(ReaderChapterPickerState(false));
    });
    navigate(Route::NovelReader {
        series_path: series_path.clone(),
        chapter_path: chapter_path.clone(),
    });
    load_novel_chapter_async(series_path, chapter_path, true);
}

pub fn switch_novel_chapter(chapter_path: String) {
    let series_path = reader_series_sig().get_untracked().0;
    if series_path.is_empty() {
        return;
    }
    reader_flush_progress();
    batch(|| {
        reader_chapter_sig().set(ReaderChapterState(chapter_path.clone()));
        novel_char_offset_sig().set(NovelCharOffsetState(0));
        reader_cp_sig().set(ReaderChapterPickerState(false));
        route_sig().set(ActiveRoute(Route::NovelReader {
            series_path: series_path.clone(),
            chapter_path: chapter_path.clone(),
        }));
    });
    load_novel_chapter_async(series_path, chapter_path, false);
}

pub fn novel_prev_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    if idx == 0 {
        return;
    }
    let next_ch = reader_chapters_sig()
        .with_untracked(|c| c.0.get(idx - 1).map(|ch| ch.path.clone()));
    if let Some(p) = next_ch {
        switch_novel_chapter(p);
    }
}

pub fn novel_next_chapter() {
    let idx = reader_chapter_idx_sig().get_untracked().0;
    let next_ch = reader_chapters_sig()
        .with_untracked(|c| c.0.get(idx + 1).map(|ch| ch.path.clone()));
    if let Some(p) = next_ch {
        switch_novel_chapter(p);
    }
}

pub fn set_novel_char_offset(offset: usize) {
    novel_char_offset_sig().set(NovelCharOffsetState(offset));
    reader_page_sig().set(ReaderPageState(offset));
    schedule_debounced_progress_save();
}

fn load_novel_chapter_async(series_path: String, chapter_path: String, restore_progress: bool) {
    let Some(db_arc) = current_db() else {
        reader_loading_sig().set(ReaderLoadingState(false));
        return;
    };
    reader_loading_sig().set(ReaderLoadingState(true));
    novel_error_sig().set(NovelErrorState(None));
    let sr_clone = series_path.clone();
    let ch_clone = chapter_path.clone();

    spawn_root(async move {
        let data = blocking(move || {
            let db_guard = db_arc.lock();
            let rec = operations::get_series(&db_guard, &sr_clone);
            let chapters: Vec<ChapterSummary> = rec
                .as_ref()
                .map(|r| {
                    r.chapters
                        .iter()
                        .map(|c| ChapterSummary {
                            name: c.name.clone(),
                            path: c.path.clone(),
                            images: c.images.clone(),
                            image_count: c.image_count,
                        })
                        .collect()
                })
                .unwrap_or_default();

            let start_offset = if restore_progress && !sr_clone.is_empty() {
                operations::get_reading_progress(&db_guard, &sr_clone)
                    .ok()
                    .flatten()
                    .filter(|p| p.chapter_path == ch_clone)
                    .map(|p| p.page_index as usize)
                    .unwrap_or(0)
            } else {
                0
            };
            drop(db_guard);

            let blocks_res = scanner::novel::load_novel_chapter(&ch_clone);
            (chapters, blocks_res, start_offset)
        })
        .await;

        if reader_chapter_sig().get_untracked().0 != chapter_path {
            return;
        }

        let Ok((chapters, blocks_res, start_offset)) = data else {
            reader_loading_sig().set(ReaderLoadingState(false));
            return;
        };
        let idx = chapters
            .iter()
            .position(|c| c.path == chapter_path)
            .unwrap_or(0);

        match blocks_res {
            Ok(blocks) => {
                // Preload any inline EPUB illustrations so they render crisply immediately.
                for b in &blocks {
                    if let NovelBlock::Illustration { src, .. } = b {
                        request_image(src);
                    }
                }
                batch(|| {
                    reader_chapters_sig().set(ReaderChaptersState(chapters));
                    reader_chapter_idx_sig().set(ReaderChapterIdxState(idx));
                    novel_blocks_sig().set(NovelBlocksState(blocks));
                    novel_char_offset_sig().set(NovelCharOffsetState(start_offset));
                    reader_page_sig().set(ReaderPageState(start_offset));
                    novel_error_sig().set(NovelErrorState(None));
                    reader_loading_sig().set(ReaderLoadingState(false));
                });
                reader_flush_progress();
            }
            Err(err) => {
                batch(|| {
                    reader_chapters_sig().set(ReaderChaptersState(chapters));
                    reader_chapter_idx_sig().set(ReaderChapterIdxState(idx));
                    novel_blocks_sig().set(NovelBlocksState(Vec::new()));
                    novel_error_sig().set(NovelErrorState(Some(err)));
                    reader_loading_sig().set(ReaderLoadingState(false));
                });
            }
        }
    });
}

pub fn about_open() -> bool {
    about_open_sig().get().0
}

pub fn set_about_open(open: bool) {
    about_open_sig().set(AboutOpenState(open));
}

pub fn update_status() -> UpdateStatus {
    update_status_sig().get().0
}

pub fn check_for_updates(meta: AppMeta) {
    if matches!(update_status_sig().get_untracked().0, UpdateStatus::Checking) {
        return;
    }
    update_status_sig().set(UpdateCheckState(UpdateStatus::Checking));
    spawn_root(async move {
        let result = check_latest_release(meta, None).await;
        update_status_sig().set(UpdateCheckState(UpdateStatus::from(result)));
    });
}

/// Dismisses the topmost modal or reader popover (for Escape key).
pub fn dismiss_top_overlay() -> bool {
    if cover_picker_open_sig().get_untracked().0 {
        close_cover_picker();
        return true;
    }
    if quick_edit_open_sig().get_untracked().0 {
        close_quick_edit();
        return true;
    }
    if about_open_sig().get_untracked().0 {
        set_about_open(false);
        return true;
    }
    if close_reader_popovers() {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_series() -> Vec<SeriesSummary> {
        vec![
            SeriesSummary {
                path: "/c/10".into(),
                name: "Vol 10".into(),
                chapter_count: 1,
                cover_path: None,
                is_favorite: false,
                status: ReadingStatus::Completed,
                summary: None,
                media_kind: MediaKind::Comic,
            },
            SeriesSummary {
                path: "/c/2".into(),
                name: "Vol 2".into(),
                chapter_count: 5,
                cover_path: None,
                is_favorite: true,
                status: ReadingStatus::WantToRead,
                summary: None,
                media_kind: MediaKind::Comic,
            },
            SeriesSummary {
                path: "/c/1".into(),
                name: "Alpha".into(),
                chapter_count: 3,
                cover_path: None,
                is_favorite: true,
                status: ReadingStatus::OnHold,
                summary: None,
                media_kind: MediaKind::Comic,
            },
        ]
    }

    #[test]
    fn filters_searches_and_sorts_naturally() {
        let items = sample_series();

        let sorted = filter_and_sort_series(
            &items,
            false,
            LibraryFilter::All,
            "",
            SortKey::Name,
            true,
        );
        let names: Vec<&str> = sorted.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Vol 2", "Vol 10"]);

        let favs = filter_and_sort_series(
            &items,
            true,
            LibraryFilter::All,
            "vol",
            SortKey::Name,
            true,
        );
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].name, "Vol 2");

        let by_status = filter_and_sort_series(
            &items,
            false,
            LibraryFilter::All,
            "",
            SortKey::Status,
            true,
        );
        assert_eq!(by_status[0].status, ReadingStatus::WantToRead);
        assert_eq!(by_status[1].status, ReadingStatus::OnHold);
        assert_eq!(by_status[2].status, ReadingStatus::Completed);
    }

    #[test]
    fn zoom_and_page_math_clamp_correctly() {
        assert_eq!(clamp_zoom(0.1), 0.25);
        assert_eq!(clamp_zoom(7.0), 5.0);
        assert_eq!(clamp_zoom(f32::NAN), 1.0);
        assert_eq!(clamp_zoom(1.5), 1.5);

        assert_eq!(compute_total_pages(5, false), 5);
        assert_eq!(compute_total_pages(5, true), 3);
        assert_eq!(compute_total_pages(0, true), 0);
        assert_eq!(compute_display_page(2, 5, true), 2);
        assert_eq!(compute_display_page(2, 5, false), 3);

        assert_eq!(resolve_jump_page_index("1", 4, false), Some(0));
        assert_eq!(resolve_jump_page_index("3", 4, false), Some(2));
        assert_eq!(resolve_jump_page_index("0", 4, false), Some(0));
        assert_eq!(resolve_jump_page_index("99", 4, false), Some(3));
        assert_eq!(resolve_jump_page_index("99999999999999999999999", 4, false), Some(3));
        assert_eq!(resolve_jump_page_index("4", 4, true), Some(2));
        assert_eq!(resolve_jump_page_index("2", 4, true), Some(0));
        assert_eq!(resolve_jump_page_index("", 4, false), None);
        assert_eq!(resolve_jump_page_index("abc", 4, false), None);
        assert_eq!(resolve_jump_page_index("2", 0, false), None);
    }
}
