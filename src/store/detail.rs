//! Series detail, Quick Edit modal, Cover Picker modal, and §06 Shared Element (`X`) state.

use std::sync::Arc;
use std::time::Duration;

use bento::motion::is_reduced_motion;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::db::models::{ReadingProgress, SeriesDetail};
use crate::db::operations;
use crate::i18n;
use crate::scanner;

use super::library::filtered_series;
use super::notices;
use super::state::{image_src_for, is_image_failed, request_image, *};

pub fn collection_scope_name(is_favorites: bool) -> &'static str {
    if is_favorites { "favorites" } else { "library" }
}

pub fn shared_cover_key(scope: &str, series_path: &str) -> String {
    format!("mango:cover:{scope}:{series_path}")
}

pub fn set_grid_viewport_metrics(
    is_favorites: bool,
    scroll_y: f32,
    viewport_h: f32,
    cols: usize,
    card_h: f32,
    gap: f32,
    banner_offset: f32,
) {
    let next = GridViewportMetrics {
        scroll_y: scroll_y.max(0.0),
        viewport_h: viewport_h.max(0.0),
        cols: cols.max(1),
        card_h: card_h.max(1.0),
        gap: gap.max(0.0),
        banner_offset: banner_offset.max(0.0),
    };
    if is_favorites {
        favorites_grid_metrics_sig().set(FavoritesGridMetricsState(next));
    } else {
        library_grid_metrics_sig().set(LibraryGridMetricsState(next));
    }
}

pub fn is_grid_card_visible(is_favorites: bool, index: usize) -> bool {
    let m = if is_favorites {
        favorites_grid_metrics_sig().get_untracked().0
    } else {
        library_grid_metrics_sig().get_untracked().0
    };
    if m.viewport_h <= 1.0 {
        return m.scroll_y <= 1.0;
    }
    let cols = m.cols.max(1);
    let row = index / cols;
    let item_top = m.banner_offset + (row as f32) * (m.card_h + m.gap);
    let item_bottom = item_top + m.card_h;
    item_bottom > m.scroll_y + 4.0 && item_top < m.scroll_y + m.viewport_h - 4.0
}

pub(super) fn plan_and_begin_detail_transition(
    series_path: &str,
    cover_path: Option<&str>,
    trigger: DetailTrigger,
) {
    let prev_gen = detail_transition_sig().with_untracked(|s| s.0.generation);
    let next_gen = prev_gen.wrapping_add(1);

    let (kind, fallback, shared_key, scope, in_flight) = match trigger {
        DetailTrigger::NonGrid => {
            if is_reduced_motion() {
                (
                    DetailTransitionKind::Instant,
                    DetailTransitionFallback::ReducedMotion,
                    None,
                    String::new(),
                    false,
                )
            } else {
                (
                    DetailTransitionKind::Navigation,
                    DetailTransitionFallback::NonGridTrigger,
                    None,
                    String::new(),
                    false,
                )
            }
        }
        DetailTrigger::GridCard {
            is_favorites,
            index,
        } => {
            let scope_str = collection_scope_name(is_favorites).to_owned();
            let list = untracked(|| filtered_series(is_favorites));
            let dup_count = list.iter().filter(|s| s.path == series_path).count();
            let cover_ok = cover_path
                .filter(|p| !p.trim().is_empty())
                .is_some_and(|p| !FAILED_IMAGES.lock().contains(p));
            let visible = is_grid_card_visible(is_favorites, index);

            if is_reduced_motion() {
                (
                    DetailTransitionKind::Instant,
                    DetailTransitionFallback::ReducedMotion,
                    None,
                    scope_str,
                    false,
                )
            } else if dup_count > 1 {
                (
                    DetailTransitionKind::Navigation,
                    DetailTransitionFallback::DuplicateId,
                    None,
                    scope_str,
                    false,
                )
            } else if !cover_ok {
                (
                    DetailTransitionKind::Navigation,
                    DetailTransitionFallback::ImageFailed,
                    None,
                    scope_str,
                    false,
                )
            } else if !visible {
                (
                    DetailTransitionKind::Navigation,
                    DetailTransitionFallback::SourceOffscreen,
                    None,
                    scope_str,
                    false,
                )
            } else {
                (
                    DetailTransitionKind::SharedElement,
                    DetailTransitionFallback::None,
                    Some(shared_cover_key(&scope_str, series_path)),
                    scope_str,
                    true,
                )
            }
        }
    };

    let next_telemetry = DetailTransitionTelemetry {
        kind,
        fallback,
        back_kind: DetailTransitionKind::Instant,
        back_fallback: DetailTransitionFallback::None,
        shared_key,
        scope,
        series_path: series_path.to_owned(),
        in_flight,
        suppress_return_shared: false,
        generation: next_gen,
    };
    *LAST_DETAIL_TELEMETRY.lock() = next_telemetry.clone();
    detail_transition_sig().set(DetailTransitionState(next_telemetry));

    if in_flight {
        set_timeout_root(Duration::from_millis(310), move || {
            {
                let mut guard = LAST_DETAIL_TELEMETRY.lock();
                if guard.generation == next_gen {
                    guard.in_flight = false;
                }
            }
            detail_transition_sig().update(|s| {
                if s.0.generation == next_gen {
                    s.0.in_flight = false;
                }
            });
        });
    }
}

pub(super) fn plan_back_from_detail_transition(target_is_favorites: bool) {
    let cur = detail_transition_sig().with_untracked(|s| s.0.clone());
    let next_gen = cur.generation.wrapping_add(1);
    let detail_now = detail_sig().with_untracked(|d| d.0.clone());
    let target_scope = collection_scope_name(target_is_favorites);

    if is_reduced_motion() {
        let next_telemetry = DetailTransitionTelemetry {
            kind: cur.kind,
            fallback: cur.fallback,
            back_kind: DetailTransitionKind::Instant,
            back_fallback: DetailTransitionFallback::ReducedMotion,
            shared_key: None,
            scope: target_scope.to_owned(),
            series_path: cur.series_path,
            in_flight: false,
            suppress_return_shared: true,
            generation: next_gen,
        };
        *LAST_DETAIL_TELEMETRY.lock() = next_telemetry.clone();
        detail_transition_sig().set(DetailTransitionState(next_telemetry));
        return;
    }

    if cur.in_flight && cur.kind == DetailTransitionKind::SharedElement {
        let next_telemetry = DetailTransitionTelemetry {
            kind: cur.kind,
            fallback: cur.fallback,
            back_kind: DetailTransitionKind::Navigation,
            back_fallback: DetailTransitionFallback::Interrupted,
            shared_key: None,
            scope: target_scope.to_owned(),
            series_path: cur.series_path,
            in_flight: false,
            suppress_return_shared: true,
            generation: next_gen,
        };
        *LAST_DETAIL_TELEMETRY.lock() = next_telemetry.clone();
        detail_transition_sig().set(DetailTransitionState(next_telemetry));
        return;
    }

    let Some(detail_rec) = detail_now else {
        let next_telemetry = DetailTransitionTelemetry {
            kind: cur.kind,
            fallback: cur.fallback,
            back_kind: DetailTransitionKind::Navigation,
            back_fallback: DetailTransitionFallback::SourceOffscreen,
            shared_key: None,
            scope: target_scope.to_owned(),
            series_path: cur.series_path,
            in_flight: false,
            suppress_return_shared: true,
            generation: next_gen,
        };
        *LAST_DETAIL_TELEMETRY.lock() = next_telemetry.clone();
        detail_transition_sig().set(DetailTransitionState(next_telemetry));
        return;
    };

    let list = untracked(|| filtered_series(target_is_favorites));
    let matches: Vec<usize> = list
        .iter()
        .enumerate()
        .filter(|(_, s)| s.path == detail_rec.path)
        .map(|(idx, _)| idx)
        .collect();
    let cover_ok = detail_rec
        .cover_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .is_some_and(|p| !FAILED_IMAGES.lock().contains(p));

    let (back_kind, back_fallback, shared_key, suppress) =
        if cur.kind != DetailTransitionKind::SharedElement || cur.scope != target_scope {
            (
                DetailTransitionKind::Navigation,
                if cur.fallback == DetailTransitionFallback::None {
                    DetailTransitionFallback::NonGridTrigger
                } else {
                    cur.fallback
                },
                None,
                true,
            )
        } else if matches.len() > 1 {
            (
                DetailTransitionKind::Navigation,
                DetailTransitionFallback::DuplicateId,
                None,
                true,
            )
        } else if !cover_ok {
            (
                DetailTransitionKind::Navigation,
                DetailTransitionFallback::ImageFailed,
                None,
                true,
            )
        } else if matches
            .first()
            .is_none_or(|&idx| !is_grid_card_visible(target_is_favorites, idx))
        {
            (
                DetailTransitionKind::Navigation,
                DetailTransitionFallback::SourceOffscreen,
                None,
                true,
            )
        } else {
            (
                DetailTransitionKind::SharedElement,
                DetailTransitionFallback::None,
                Some(shared_cover_key(target_scope, &detail_rec.path)),
                false,
            )
        };

    let next_telemetry = DetailTransitionTelemetry {
        kind: cur.kind,
        fallback: cur.fallback,
        back_kind,
        back_fallback,
        shared_key,
        scope: target_scope.to_owned(),
        series_path: detail_rec.path,
        in_flight: false,
        suppress_return_shared: suppress,
        generation: next_gen,
    };
    *LAST_DETAIL_TELEMETRY.lock() = next_telemetry.clone();
    detail_transition_sig().set(DetailTransitionState(next_telemetry));
}

/// Returns `true` while the grid card cover for `(scope, series_path)` is lifted into Detail.
pub fn is_shared_cover_lifted(scope: &str, series_path: &str) -> bool {
    if !matches!(route_sig().get().0, Route::Detail(_)) {
        return false;
    }
    detail_transition_sig().with(|s| {
        s.0.kind == DetailTransitionKind::SharedElement
            && s.0.scope == scope
            && s.0.series_path == series_path
            && s.0.shared_key.is_some()
    })
}

/// Computes the scoped `View::shared_element` key for a collection card cover,
/// automatically returning `None` under `is_reduced_motion()`, duplicate IDs,
/// failed cover loads, or mid-flight back-interrupt suppression.
pub fn card_shared_element_key(
    is_favorites: bool,
    series_path: &str,
    cover_path: Option<&str>,
    duplicate_count: usize,
) -> Option<Arc<str>> {
    if is_reduced_motion() || duplicate_count > 1 || series_path.is_empty() {
        return None;
    }
    let cover = cover_path.filter(|p| !p.trim().is_empty())?;
    if is_image_failed(cover) {
        return None;
    }
    let scope = collection_scope_name(is_favorites);
    let suppressed = detail_transition_sig().with(|s| {
        s.0.suppress_return_shared && s.0.scope == scope && s.0.series_path == series_path
    });
    if suppressed {
        return None;
    }
    Some(Arc::from(shared_cover_key(scope, series_path)))
}

/// Computes the `View::shared_element` key for the Detail hero cover.
pub fn detail_shared_element_key() -> Option<Arc<str>> {
    if is_reduced_motion() {
        return None;
    }
    detail_transition_sig().with(|s| {
        if s.0.kind == DetailTransitionKind::SharedElement {
            s.0.shared_key.as_deref().map(Arc::from)
        } else {
            None
        }
    })
}

pub fn detail_transition_kind() -> DetailTransitionKind {
    if is_reduced_motion() {
        return DetailTransitionKind::Instant;
    }
    detail_transition_sig().with(|s| s.0.kind)
}

pub fn detail_transition_telemetry() -> DetailTransitionTelemetry {
    LAST_DETAIL_TELEMETRY.lock().clone()
}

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
    if current_db().is_none() {
        let loc = locale_sig().get_untracked().0;
        return Err(i18n::t(loc, "ErrorDbUnavailable").to_owned());
    }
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

    // Apply optimistic state updates immediately and persist via the serialized background queue
    // so UI frames never block on redb fsyncs and queued favorite/status toggles are never clobbered.
    batch(|| {
        all_series_sig().update(|s| {
            if let Some(item) = s.0.iter_mut().find(|x| x.path == path) {
                item.name = final_name.clone();
                item.summary = summary.clone();
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && det.path == path
            {
                det.name = final_name.clone();
                det.author = author.clone();
                det.language = language.clone();
                det.r#type = r#type.clone();
                det.tags = tags.clone();
                det.summary = summary.clone();
            }
        });
    });
    enqueue_series_op(SeriesWriteOp::UpdateMeta {
        path,
        name: final_name,
        author,
        language,
        r#type,
        tags,
        summary,
    });
    let loc = locale_sig().get_untracked().0;
    notices().notify_ok(i18n::t(loc, "NoticeSaved"));
    Ok(())
}

pub fn set_series_cover(path: String, cover_path: String) -> Result<(), String> {
    if current_db().is_none() {
        let loc = locale_sig().get_untracked().0;
        return Err(i18n::t(loc, "ErrorDbUnavailable").to_owned());
    }
    batch(|| {
        all_series_sig().update(|s| {
            if let Some(item) = s.0.iter_mut().find(|x| x.path == path) {
                item.cover_path = Some(cover_path.clone());
            }
        });
        detail_sig().update(|d| {
            if let Some(ref mut det) = d.0
                && det.path == path
            {
                det.cover_path = Some(cover_path.clone());
            }
        });
    });
    enqueue_series_op(SeriesWriteOp::SetCover {
        path,
        cover_path: cover_path.clone(),
    });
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
    let target = series_path.to_owned();
    batch(|| {
        cover_picker_target_sig().set(CoverPickerTargetState(Some(target.clone())));
        cover_candidates_sig().set(CoverCandidatesState(Vec::new()));
        cover_picker_open_sig().set(CoverPickerOpenState(true));
    });
    let Some(db_arc) = current_db() else {
        return;
    };
    spawn_root(async move {
        let req_path = target.clone();
        let candidates = blocking(move || {
            let chapters: Vec<(String, Vec<String>)> = {
                let db_guard = db_arc.lock();
                operations::get_series(&db_guard, &req_path)
                    .map(|rec| {
                        rec.chapters
                            .into_iter()
                            .take(3)
                            .map(|ch| (ch.path, ch.images))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            // Scan chapter folders/archives outside `db_arc.lock()`.
            let mut found: Vec<String> = Vec::new();
            for (ch_path, ch_imgs) in chapters {
                let imgs = if ch_imgs.is_empty() {
                    scanner::scan_series(&ch_path)
                        .into_iter()
                        .flat_map(|c| c.images)
                        .collect()
                } else {
                    ch_imgs
                };
                for img in imgs.into_iter().take(6) {
                    if !found.contains(&img) {
                        found.push(img);
                    }
                }
            }
            found
        })
        .await;
        if let Ok(found) = candidates
            && cover_picker_target_sig().get_untracked().0.as_deref() == Some(target.as_str())
        {
            for path in found.iter().take(12) {
                request_image(path);
            }
            cover_candidates_sig().set(CoverCandidatesState(found));
        }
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
