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

    let sorted = filter_and_sort_series(&items, false, LibraryFilter::All, "", SortKey::Name, true);
    let names: Vec<&str> = sorted.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha", "Vol 2", "Vol 10"]);

    let favs = filter_and_sort_series(&items, true, LibraryFilter::All, "vol", SortKey::Name, true);
    assert_eq!(favs.len(), 1);
    assert_eq!(favs[0].name, "Vol 2");

    let by_status =
        filter_and_sort_series(&items, false, LibraryFilter::All, "", SortKey::Status, true);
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

#[test]
fn copy_import_files_sanitizes_filters_and_handles_collisions() {
    let src_dir = tempfile::tempdir().expect("src tempdir");
    let dst_dir = tempfile::tempdir().expect("dst tempdir");
    let lib_dir = dst_dir.path().join("library");

    let cbz_a = src_dir.path().join("Vol 01.CBZ");
    let epub_a = src_dir.path().join("My..Novel.epub");
    let txt_a = src_dir.path().join("Story.txt");
    let zip_dup_src = src_dir.path().join("Vol 01.zip");
    let ignored_png = src_dir.path().join("cover.png");
    let subdir = src_dir.path().join("folder");
    std::fs::create_dir_all(&subdir).unwrap();
    std::fs::write(&cbz_a, b"cbz-1").unwrap();
    std::fs::write(&epub_a, b"epub-1").unwrap();
    std::fs::write(&txt_a, b"txt-1").unwrap();
    std::fs::write(&zip_dup_src, b"zip-1").unwrap();
    std::fs::write(&ignored_png, b"png").unwrap();

    // First import: 4 supported files imported, 2 unsupported/dir skipped
    let (imported, skipped) = library::copy_import_files_into(
        &[
            cbz_a.clone(),
            epub_a,
            txt_a,
            zip_dup_src,
            ignored_png,
            subdir,
        ],
        &lib_dir,
    )
    .expect("import succeeds");
    assert_eq!(imported, 4);
    assert_eq!(skipped, 2);
    assert!(lib_dir.join("Vol 01.cbz").exists());
    assert!(lib_dir.join("My..Novel.epub").exists());
    assert!(lib_dir.join("Story.txt").exists());
    assert!(lib_dir.join("Vol 01.zip").exists());

    // Second import of same filename resolves collision with ` (1)` suffix
    let (imported2, skipped2) =
        library::copy_import_files_into(std::slice::from_ref(&cbz_a), &lib_dir)
            .expect("collision import succeeds");
    assert_eq!(imported2, 1);
    assert_eq!(skipped2, 0);
    assert!(lib_dir.join("Vol 01 (1).cbz").exists());

    // Importing a file already inside `lib_dir` does not duplicate it
    let existing = lib_dir.join("Vol 01.cbz");
    let (imported3, _) = library::copy_import_files_into(std::slice::from_ref(&existing), &lib_dir)
        .expect("in-place import succeeds");
    assert_eq!(imported3, 1);
    assert!(!lib_dir.join("Vol 01 (2).cbz").exists());
}

#[test]
fn mango_keymap_registry_defaults_reject_f11_detect_conflicts_and_roundtrip_json() {
    use bento::keymap::{
        KeymapRebindError, PersistedKeymap, ShortcutValidationError, actions as keymap_actions,
    };
    use nsh_core::platform::Os;

    let mut reg = build_mango_keymap_registry();
    let os = Os::Windows;

    assert_eq!(
        reg.effective_shortcut(keymap_actions::APP_SETTINGS),
        Some("mod+,")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::SEARCH_FOCUS),
        Some("mod+f")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::APP_REFRESH),
        Some("mod+r")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::NAVIGATION_BACK),
        Some("alt+left")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::WINDOW_FULLSCREEN),
        Some("alt+enter")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::READER_NEXT_PAGE),
        Some("n")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::READER_PREVIOUS_PAGE),
        Some("p")
    );
    assert_eq!(
        reg.effective_shortcut(keymap_actions::READER_TOGGLE_HUD),
        Some("h")
    );

    // F11 is OS-reserved and must be rejected safely.
    assert!(matches!(
        reg.rebind(keymap_actions::WINDOW_FULLSCREEN, "F11", os),
        Err(KeymapRebindError::Validation(
            ShortcutValidationError::Reserved { .. }
        ))
    ));

    // Overlapping Global (`app.settings`) and Page("main") (`search.focus`) conflict cleanly.
    assert!(matches!(
        reg.rebind(keymap_actions::SEARCH_FOCUS, "ctrl+,", os),
        Err(KeymapRebindError::Conflict {
            ref existing_action_id,
            ..
        }) if existing_action_id == keymap_actions::APP_SETTINGS
    ));

    // Reader page scope does NOT conflict with Page("main").
    assert!(
        reg.rebind(keymap_actions::READER_TOGGLE_HUD, "ctrl+f", os)
            .is_ok()
    );

    let json = reg.to_persisted().to_json_string().unwrap();
    let parsed = PersistedKeymap::from_json_str(&json).unwrap();
    let mut restored = build_mango_keymap_registry();
    restored.apply_persisted(&parsed, os);
    assert_eq!(
        restored.effective_shortcut(keymap_actions::READER_TOGGLE_HUD),
        Some("ctrl+f")
    );

    assert!(restored.unbind(keymap_actions::READER_TOGGLE_HUD).is_ok());
    assert_eq!(
        restored.effective_shortcut(keymap_actions::READER_TOGGLE_HUD),
        None
    );
}

#[test]
fn picked_ephemeral_dirs_copy_persistently_and_direct_series_root_scans() {
    let tmp = tempfile::tempdir().unwrap();
    let cache_pick = tmp
        .path()
        .join("nsh-picked-deadbeef")
        .join("0")
        .join("DirectComic");
    std::fs::create_dir_all(&cache_pick).unwrap();
    std::fs::write(cache_pick.join("001.jpg"), b"fakeimg").unwrap();

    assert!(library::is_ephemeral_picker_cache(&cache_pick));
    assert!(!library::is_ephemeral_picker_cache(tmp.path()));

    // Copy ephemeral picked folder persistently into default library dir
    let lib_dir = tmp.path().join("library");
    let copied =
        library::copy_picked_dirs_into(std::slice::from_ref(&cache_pick), &lib_dir).unwrap();
    assert_eq!(copied, 1);
    assert!(lib_dir.join("DirectComic").join("001.jpg").is_file());

    // Scanning either the library dir or the direct comic folder yields the series
    let via_lib = crate::scanner::scan_library(&[lib_dir.to_string_lossy().into_owned()]);
    assert_eq!(via_lib.len(), 1);
    assert_eq!(via_lib[0].name, "DirectComic");

    let direct_scan = crate::scanner::scan_library(&[cache_pick.to_string_lossy().into_owned()]);
    assert_eq!(direct_scan.len(), 1);
    assert_eq!(direct_scan[0].name, "DirectComic");
}

#[test]
fn bounded_src_cache_enforces_byte_budget_lru_and_background_trim() {
    use nsh_core::element::ImageSrc;
    use std::collections::HashSet;

    let mut cache = state::BoundedSrcCache::new(4, 100);
    cache.insert("a".into(), ImageSrc::from("a"), 40);
    cache.insert("b".into(), ImageSrc::from("b"), 40);
    // Touch "a" so "b" becomes least-recently-used.
    assert!(cache.get("a").is_some());
    cache.insert("c".into(), ImageSrc::from("c"), 40);
    assert!(cache.peek("b").is_none(), "LRU entry must be evicted");
    assert!(cache.peek("a").is_some());
    assert!(cache.peek("c").is_some());
    assert_eq!(cache.stats(), (2, 80));

    // A single entry exceeding max_bytes stays resident instead of thrashing.
    cache.insert("huge".into(), ImageSrc::from("huge"), 200);
    assert_eq!(cache.stats(), (1, 200));

    // Background trim keeps visible paths and bounds non-visible entries & bytes.
    let mut bg = state::BoundedSrcCache::new(10, 500);
    for i in 0..8 {
        bg.insert(format!("k{i}"), ImageSrc::from(format!("k{i}")), 20);
    }
    let keep_vis: HashSet<String> = ["k0".to_owned(), "k1".to_owned()].into_iter().collect();
    let evicted = bg.trim_for_background(&keep_vis, 100, 2);
    assert_eq!(evicted, 4);
    assert!(bg.peek("k0").is_some());
    assert!(bg.peek("k1").is_some());
    assert!(bg.peek("k7").is_some());
    assert!(bg.peek("k6").is_some());
    assert!(bg.peek("k2").is_none());
    assert!(state::image_shard_index("any-path") < state::IMAGE_SHARDS);
}
