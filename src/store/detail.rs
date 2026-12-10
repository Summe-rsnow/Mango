//! Series detail, Quick Edit modal, and Cover Picker modal state & commands.

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::db::models::{ReadingProgress, SeriesDetail};
use crate::db::operations;
use crate::i18n;
use crate::scanner;

use super::notices;
use super::state::{image_src_for, request_image, *};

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
