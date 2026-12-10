use super::reader::last_page_index;
use super::*;
use crate::db::models::{AppSettings, MediaKind, ReadingStatus, SeriesSummary, SortKey};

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
    assert_eq!(
        resolve_jump_page_index("99999999999999999999999", 4, false),
        Some(3)
    );
    assert_eq!(resolve_jump_page_index("4", 4, true), Some(2));
    assert_eq!(resolve_jump_page_index("2", 4, true), Some(0));
    assert_eq!(resolve_jump_page_index("", 4, false), None);
    assert_eq!(resolve_jump_page_index("abc", 4, false), None);
    assert_eq!(resolve_jump_page_index("2", 0, false), None);
}

#[test]
fn last_page_index_aligns_for_single_and_double_spreads_and_scroll_gap_defaults_true() {
    assert_eq!(last_page_index(0, false), 0);
    assert_eq!(last_page_index(0, true), 0);
    assert_eq!(last_page_index(4, false), 3);
    assert_eq!(last_page_index(4, true), 2);
    assert_eq!(last_page_index(5, false), 4);
    assert_eq!(last_page_index(5, true), 4);

    let defaults = AppSettings::default();
    assert!(defaults.manga_scroll_gap);
}
