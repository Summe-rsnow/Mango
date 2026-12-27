//! Private reactive signals, shared domain types, and internal DB/runtime helpers.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use crate::SyncMutex as Mutex;
use bento::ui::ActionSheetItem;
use bento::updater::UpdateStatus;
use mochi::ChapterRequestGate;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;
use redb::Database;

use crate::db::models::{
    AppSettings, ChapterSummary, MediaKind, ReadingProgress, SeriesDetail, SeriesRecord,
    SeriesSummary,
};
use crate::db::operations;
use crate::i18n::Locale;
use crate::novel::NovelBlock;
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

impl Route {
    /// Whether this route is a fullscreen immersive reader.
    pub fn is_reader(&self) -> bool {
        matches!(self, Self::Reader { .. } | Self::NovelReader { .. })
    }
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
pub(super) struct DbHandle(pub(super) Option<Arc<Mutex<Database>>>);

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
pub(super) struct RootOwnerState(pub(super) Option<Owner>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ActiveRoute(pub(super) Route);
#[derive(Default, Clone, PartialEq)]
pub(super) struct LastCollectionRoute(pub(super) Route);
#[derive(Default, Clone, PartialEq)]
pub(super) struct AllSeriesState(pub(super) Vec<SeriesSummary>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ScanningState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct SearchQueryState(pub(super) String);
#[derive(Default, Clone, PartialEq)]
pub(super) struct FilterState(pub(super) LibraryFilter);
#[derive(Default, Clone, PartialEq)]
pub(super) struct SelectModeState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct SelectedPathsState(pub(super) Vec<String>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct SettingsState(pub(super) AppSettings);
#[derive(Default, Clone, PartialEq)]
pub(super) struct LocaleState(pub(super) Locale);
#[derive(Default, Clone, PartialEq)]
pub(super) struct LastReadLibraryState(pub(super) Option<ContinueReadingInfo>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct LastReadFavoriteState(pub(super) Option<ContinueReadingInfo>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct DetailState(pub(super) Option<SeriesDetail>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct DetailProgressState(pub(super) Option<ReadingProgress>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct DetailEditModeState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct QuickEditOpenState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct QuickEditDraftState(pub(super) EditDraft);
#[derive(Default, Clone, PartialEq)]
pub(super) struct CoverPickerOpenState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct CoverPickerTargetState(pub(super) Option<String>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct CoverCandidatesState(pub(super) Vec<String>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ImageCacheState(pub(super) HashMap<String, ImageSrc>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderSeriesState(pub(super) String);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderChapterState(pub(super) String);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderChaptersState(pub(super) Vec<ChapterSummary>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderChapterIdxState(pub(super) usize);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderImagesState(pub(super) Vec<String>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderLoadingState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderPageState(pub(super) usize);

#[derive(Clone, PartialEq)]
pub(super) struct ReaderZoomState(pub(super) f32);

impl Default for ReaderZoomState {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderPanState(pub(super) (f32, f32));
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderHudVisibleState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderQuickSettingsState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderChapterPickerState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderPageJumpOpenState(pub(super) bool);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderPageJumpDraftState(pub(super) String);
#[derive(Default, Clone, PartialEq)]
pub(super) struct ReaderSaveSeqState(pub(super) u64);
#[derive(Default, Clone, PartialEq)]
pub(super) struct NovelBlocksState(pub(super) Vec<NovelBlock>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct NovelCharOffsetState(pub(super) usize);
#[derive(Default, Clone, PartialEq)]
pub(super) struct NovelErrorState(pub(super) Option<String>);
#[derive(Default, Clone, PartialEq)]
pub(super) struct AboutOpenState(pub(super) bool);

#[derive(Clone, PartialEq)]
pub(super) struct MobileBottomBarVisibleState(pub(super) bool);
impl Default for MobileBottomBarVisibleState {
    fn default() -> Self {
        Self(true)
    }
}

/// Payload rendered by the global mobile bottom action sheet (`bento::ui::action_sheet`).
#[derive(Clone)]
pub struct MobileActionSheetPayload {
    pub id: u64,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub items: Rc<dyn Fn() -> Vec<ActionSheetItem>>,
}

impl PartialEq for MobileActionSheetPayload {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct MobileActionSheetState(pub(super) Option<MobileActionSheetPayload>);

#[derive(Default, Clone, PartialEq)]
pub(super) struct FilterSheetOpenState(pub(super) bool);

#[derive(Default, Clone, PartialEq)]
pub(super) struct DetailMenuSheetOpenState(pub(super) bool);

#[derive(Default, Clone, PartialEq)]
pub(super) struct ConfirmRemoveDirState(pub(super) Option<String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailTransitionKind {
    #[default]
    Instant,
    Navigation,
    SharedElement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailTransitionFallback {
    #[default]
    None,
    ReducedMotion,
    SourceOffscreen,
    DuplicateId,
    ImageFailed,
    NonGridTrigger,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTrigger {
    GridCard { is_favorites: bool, index: usize },
    NonGrid,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailTransitionTelemetry {
    pub kind: DetailTransitionKind,
    pub fallback: DetailTransitionFallback,
    pub back_kind: DetailTransitionKind,
    pub back_fallback: DetailTransitionFallback,
    pub shared_key: Option<String>,
    pub scope: String,
    pub series_path: String,
    pub in_flight: bool,
    pub suppress_return_shared: bool,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GridViewportMetrics {
    pub scroll_y: f32,
    pub viewport_h: f32,
    pub cols: usize,
    pub card_h: f32,
    pub gap: f32,
    pub banner_offset: f32,
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct DetailTransitionState(pub(super) DetailTransitionTelemetry);

#[derive(Default, Clone, PartialEq)]
pub(super) struct LibraryGridMetricsState(pub(super) GridViewportMetrics);

#[derive(Default, Clone, PartialEq)]
pub(super) struct FavoritesGridMetricsState(pub(super) GridViewportMetrics);

#[derive(Default, Clone, PartialEq)]
pub(super) struct FailedImagesVersionState(pub(super) u64);
#[derive(Default, Clone, PartialEq)]
pub(super) struct SearchFocusSeqState(pub(super) u64);

pub(super) static IN_FLIGHT_IMAGES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
pub(super) static FAILED_IMAGES: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
pub(super) static LAST_DETAIL_TELEMETRY: LazyLock<Mutex<DetailTransitionTelemetry>> =
    LazyLock::new(|| Mutex::new(DetailTransitionTelemetry::default()));
pub(super) static CHAPTER_GATE: LazyLock<ChapterRequestGate> =
    LazyLock::new(ChapterRequestGate::new);
pub(super) static READER_PREFETCH_PAUSED: AtomicBool = AtomicBool::new(false);
pub(super) static READER_VISIBLE_PATHS: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
pub(super) static HOOK_CHAPTER_CHANGES: AtomicU64 = AtomicU64::new(0);
pub(super) static HOOK_STALE_CANCELS: AtomicU64 = AtomicU64::new(0);
pub(super) static HOOK_PRIORITIZE_CALLS: AtomicU64 = AtomicU64::new(0);
pub(super) static HOOK_PREFETCH_PAUSE_EVENTS: AtomicU64 = AtomicU64::new(0);
pub(super) static HOOK_BACKGROUND_TRIMS: AtomicU64 = AtomicU64::new(0);
pub(super) static HOOK_LAST_PRIORITIZED: LazyLock<Mutex<Vec<usize>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

// ── Private signal accessors (strictly pub(super)) ──────────────────────────

pub(super) fn root_owner_sig() -> Signal<RootOwnerState> {
    global::<RootOwnerState>()
}
pub(super) fn db_sig() -> Signal<DbHandle> {
    global::<DbHandle>()
}
pub(super) fn route_sig() -> Signal<ActiveRoute> {
    global::<ActiveRoute>()
}
pub(super) fn last_collection_sig() -> Signal<LastCollectionRoute> {
    global::<LastCollectionRoute>()
}
pub(super) fn all_series_sig() -> Signal<AllSeriesState> {
    global::<AllSeriesState>()
}
pub(super) fn scanning_sig() -> Signal<ScanningState> {
    global::<ScanningState>()
}
pub(super) fn search_query_sig() -> Signal<SearchQueryState> {
    global::<SearchQueryState>()
}
pub(super) fn filter_sig() -> Signal<FilterState> {
    global::<FilterState>()
}
pub(super) fn select_mode_sig() -> Signal<SelectModeState> {
    global::<SelectModeState>()
}
pub(super) fn selected_paths_sig() -> Signal<SelectedPathsState> {
    global::<SelectedPathsState>()
}
pub(super) fn settings_sig() -> Signal<SettingsState> {
    global::<SettingsState>()
}
pub(super) fn locale_sig() -> Signal<LocaleState> {
    global::<LocaleState>()
}
pub(super) fn last_read_lib_sig() -> Signal<LastReadLibraryState> {
    global::<LastReadLibraryState>()
}
pub(super) fn last_read_fav_sig() -> Signal<LastReadFavoriteState> {
    global::<LastReadFavoriteState>()
}
pub(super) fn detail_sig() -> Signal<DetailState> {
    global::<DetailState>()
}
pub(super) fn detail_progress_sig() -> Signal<DetailProgressState> {
    global::<DetailProgressState>()
}
pub(super) fn detail_edit_mode_sig() -> Signal<DetailEditModeState> {
    global::<DetailEditModeState>()
}
pub(super) fn quick_edit_open_sig() -> Signal<QuickEditOpenState> {
    global::<QuickEditOpenState>()
}
pub(super) fn quick_edit_draft_sig() -> Signal<QuickEditDraftState> {
    global::<QuickEditDraftState>()
}
pub(super) fn cover_picker_open_sig() -> Signal<CoverPickerOpenState> {
    global::<CoverPickerOpenState>()
}
pub(super) fn cover_picker_target_sig() -> Signal<CoverPickerTargetState> {
    global::<CoverPickerTargetState>()
}
pub(super) fn cover_candidates_sig() -> Signal<CoverCandidatesState> {
    global::<CoverCandidatesState>()
}
pub(super) fn image_cache_sig() -> Signal<ImageCacheState> {
    global::<ImageCacheState>()
}
pub(super) fn reader_series_sig() -> Signal<ReaderSeriesState> {
    global::<ReaderSeriesState>()
}
pub(super) fn reader_chapter_sig() -> Signal<ReaderChapterState> {
    global::<ReaderChapterState>()
}
pub(super) fn reader_chapters_sig() -> Signal<ReaderChaptersState> {
    global::<ReaderChaptersState>()
}
pub(super) fn reader_chapter_idx_sig() -> Signal<ReaderChapterIdxState> {
    global::<ReaderChapterIdxState>()
}
pub(super) fn reader_images_sig() -> Signal<ReaderImagesState> {
    global::<ReaderImagesState>()
}
pub(super) fn reader_loading_sig() -> Signal<ReaderLoadingState> {
    global::<ReaderLoadingState>()
}
pub(super) fn reader_page_sig() -> Signal<ReaderPageState> {
    global::<ReaderPageState>()
}
pub(super) fn reader_zoom_sig() -> Signal<ReaderZoomState> {
    global::<ReaderZoomState>()
}
pub(super) fn reader_pan_sig() -> Signal<ReaderPanState> {
    global::<ReaderPanState>()
}
pub(super) fn reader_hud_sig() -> Signal<ReaderHudVisibleState> {
    global::<ReaderHudVisibleState>()
}
pub(super) fn reader_qs_sig() -> Signal<ReaderQuickSettingsState> {
    global::<ReaderQuickSettingsState>()
}
pub(super) fn reader_cp_sig() -> Signal<ReaderChapterPickerState> {
    global::<ReaderChapterPickerState>()
}
pub(super) fn reader_pj_sig() -> Signal<ReaderPageJumpOpenState> {
    global::<ReaderPageJumpOpenState>()
}
pub(super) fn reader_pj_draft_sig() -> Signal<ReaderPageJumpDraftState> {
    global::<ReaderPageJumpDraftState>()
}
pub(super) fn reader_save_seq_sig() -> Signal<ReaderSaveSeqState> {
    global::<ReaderSaveSeqState>()
}
pub(super) fn novel_blocks_sig() -> Signal<NovelBlocksState> {
    global::<NovelBlocksState>()
}
pub(super) fn novel_char_offset_sig() -> Signal<NovelCharOffsetState> {
    global::<NovelCharOffsetState>()
}
pub(super) fn novel_error_sig() -> Signal<NovelErrorState> {
    global::<NovelErrorState>()
}
pub(super) fn about_open_sig() -> Signal<AboutOpenState> {
    global::<AboutOpenState>()
}
pub(super) fn update_status_sig() -> Signal<UpdateStatus> {
    global::<UpdateStatus>()
}
pub(super) fn mobile_bottom_bar_visible_sig() -> Signal<MobileBottomBarVisibleState> {
    global::<MobileBottomBarVisibleState>()
}
pub(super) fn mobile_action_sheet_sig() -> Signal<MobileActionSheetState> {
    global::<MobileActionSheetState>()
}
pub(super) fn filter_sheet_open_sig() -> Signal<FilterSheetOpenState> {
    global::<FilterSheetOpenState>()
}
pub(super) fn detail_menu_sheet_open_sig() -> Signal<DetailMenuSheetOpenState> {
    global::<DetailMenuSheetOpenState>()
}
pub(super) fn confirm_remove_dir_sig() -> Signal<ConfirmRemoveDirState> {
    global::<ConfirmRemoveDirState>()
}
pub(super) fn failed_images_ver_sig() -> Signal<FailedImagesVersionState> {
    global::<FailedImagesVersionState>()
}
pub(super) fn search_focus_seq_sig() -> Signal<SearchFocusSeqState> {
    global::<SearchFocusSeqState>()
}
pub(super) fn detail_transition_sig() -> Signal<DetailTransitionState> {
    global::<DetailTransitionState>()
}
pub(super) fn library_grid_metrics_sig() -> Signal<LibraryGridMetricsState> {
    global::<LibraryGridMetricsState>()
}
pub(super) fn favorites_grid_metrics_sig() -> Signal<FavoritesGridMetricsState> {
    global::<FavoritesGridMetricsState>()
}

// ── Internal helpers ────────────────────────────────────────────────────────

pub(super) fn current_db() -> Option<Arc<Mutex<Database>>> {
    db_sig().with_untracked(|h| h.0.clone())
}

pub(super) fn root_owner() -> Owner {
    root_owner_sig()
        .get_untracked()
        .0
        .filter(|o| o.is_live())
        .unwrap_or_else(Owner::detached)
}

pub(super) fn spawn_root<T: 'static>(
    future: impl std::future::Future<Output = T> + 'static,
) -> Spawned<T> {
    root_owner().run(|| spawn(future))
}

pub(super) fn set_timeout_root(delay: Duration, f: impl FnOnce() + 'static) {
    root_owner().run(|| {
        std::mem::drop(set_timeout(delay, f));
    });
}

pub(super) struct InFlightGuard(pub(super) String);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        IN_FLIGHT_IMAGES.lock().remove(&self.0);
    }
}

pub(super) fn to_summary(r: &SeriesRecord) -> SeriesSummary {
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

pub(super) fn to_detail(r: SeriesRecord) -> SeriesDetail {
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

pub(super) fn build_continue_info(db: &Database, series_path: &str) -> Option<ContinueReadingInfo> {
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

pub(super) struct DbSnapshot {
    series: Vec<SeriesSummary>,
    lib_last: Option<ContinueReadingInfo>,
    fav_last: Option<ContinueReadingInfo>,
    current_detail_path: Option<String>,
    refreshed_detail: Option<SeriesDetail>,
    refreshed_prog: Option<ReadingProgress>,
}

pub(super) fn current_detail_path_untracked() -> Option<String> {
    detail_sig().with_untracked(|d| d.0.as_ref().map(|x| x.path.clone()))
}

pub(super) fn load_snapshot_from_db(
    db: &Database,
    current_detail_path: Option<String>,
) -> DbSnapshot {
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
    let refreshed_detail = current_detail_path
        .as_deref()
        .and_then(|p| operations::get_series(db, p))
        .map(to_detail);
    let refreshed_prog = current_detail_path
        .as_deref()
        .and_then(|p| operations::get_reading_progress(db, p).ok().flatten());
    DbSnapshot {
        series,
        lib_last,
        fav_last,
        current_detail_path,
        refreshed_detail,
        refreshed_prog,
    }
}

pub(super) fn apply_snapshot(snap: DbSnapshot) {
    batch(|| {
        all_series_sig().set(AllSeriesState(snap.series));
        last_read_lib_sig().set(LastReadLibraryState(snap.lib_last));
        last_read_fav_sig().set(LastReadFavoriteState(snap.fav_last));
        if snap.current_detail_path.is_some()
            && current_detail_path_untracked() == snap.current_detail_path
        {
            detail_sig().set(DetailState(snap.refreshed_detail));
            detail_progress_sig().set(DetailProgressState(snap.refreshed_prog));
        }
    });
}

pub(super) fn reload_from_db_handle(db: &Database) {
    let detail_path = current_detail_path_untracked();
    apply_snapshot(load_snapshot_from_db(db, detail_path));
}

pub(super) fn persist_settings(settings: &AppSettings) {
    let Some(db_arc) = current_db() else {
        return;
    };
    let db_guard = db_arc.lock();
    if let Err(err) = operations::save_settings(&db_guard, settings) {
        log::warn!("Failed to save settings: {err}");
    }
}

pub(super) fn update_settings_and_persist(f: impl FnOnce(&mut AppSettings)) {
    let mut next = settings_sig().get_untracked().0;
    f(&mut next);
    settings_sig().set(SettingsState(next.clone()));
    persist_settings(&next);
}

/// Marks `path` as failed to decode/load so shared-element transitions fall back cleanly to `N`.
pub fn mark_image_failed(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    let inserted = FAILED_IMAGES.lock().insert(path.to_owned());
    if inserted {
        failed_images_ver_sig().update(|v| v.0 = v.0.wrapping_add(1));
    }
}

/// Clears a previous load failure marker for `path`.
pub fn clear_image_failed(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    let removed = FAILED_IMAGES.lock().remove(path);
    if removed {
        failed_images_ver_sig().update(|v| v.0 = v.0.wrapping_add(1));
    }
}

/// Reactively returns `true` when `path` failed to load.
pub fn is_image_failed(path: &str) -> bool {
    let _ = failed_images_ver_sig().get();
    FAILED_IMAGES.lock().contains(path)
}

/// Tracked lookup for any resolved cover, thumbnail, or reader page [`ImageSrc`].
pub fn image_src_for(path: &str) -> Option<ImageSrc> {
    image_cache_sig().with(|m| m.0.get(path).cloned())
}

/// Requests asynchronous resolution of `path` into [`image_src_for`] if not already cached or in flight.
pub fn request_image(path: &str) {
    request_image_internal(path, None);
}

/// Requests asynchronous resolution of a reader page/illustration image gated by [`CHAPTER_GATE`].
pub fn request_reader_image(path: &str) {
    let is_visible = READER_VISIBLE_PATHS.lock().contains(path);
    if READER_PREFETCH_PAUSED.load(Ordering::Acquire) && !is_visible {
        return;
    }
    let token = CHAPTER_GATE.current();
    request_image_internal(path, Some(token));
}

fn request_image_internal(path: &str, chapter_token: Option<u64>) {
    if path.trim().is_empty() {
        return;
    }
    if image_cache_sig().with_untracked(|m| m.0.contains_key(path)) {
        return;
    }
    if let Some(tok) = chapter_token
        && !CHAPTER_GATE.is_current(tok)
    {
        HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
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
        if let Some(tok) = chapter_token
            && !CHAPTER_GATE.is_current(tok)
        {
            HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let key_bg = key.clone();
        let res = blocking(move || {
            if let Some(tok) = chapter_token
                && !CHAPTER_GATE.is_current(tok)
            {
                return Err("cancelled by chapter gate".to_owned());
            }
            crate::image_loader::load_image_src(&key_bg)
        })
        .await;
        if let Some(tok) = chapter_token
            && !CHAPTER_GATE.is_current(tok)
        {
            HOOK_STALE_CANCELS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        match res {
            Ok(Ok(src)) => {
                clear_image_failed(&key);
                image_cache_sig().update(|cache| {
                    if cache.0.len() > 512 {
                        cache.0.clear();
                    }
                    cache.0.insert(key, src);
                });
            }
            Ok(Err(_)) if chapter_token.is_none() => {
                mark_image_failed(&key);
            }
            _ => {}
        }
    });
}
