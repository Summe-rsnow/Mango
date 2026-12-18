//! Local comic & novel library scanner (comic folders, CBZ/ZIP archives, `.epub` & `.txt` novels).

pub mod archive;
pub mod novel;

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::db::models::*;
use crate::db::operations;

fn scan_images(dir: &str) -> Vec<String> {
    let mut images: Vec<String> = walkdir::WalkDir::new(dir)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && archive::is_image(e.path().to_str().unwrap_or("")))
        .map(|e| e.path().to_str().unwrap_or("").to_owned())
        .collect();
    natural_sort_by_key(&mut images, |s| {
        let name = s.rsplit_once(['/', '\\']).map(|x| x.1).unwrap_or(s);
        name.rsplit_once('.').map(|x| x.0).unwrap_or(name)
    });
    images
}

/// Sorts `list` naturally by the string slice extracted via `key`.
pub fn natural_sort_by_key<T, F>(list: &mut [T], key: F)
where
    F: Fn(&T) -> &str,
{
    list.sort_by(|a, b| natural_cmp(key(a), key(b)));
}

/// Natural comparison ordering ASCII digit runs numerically (`2` < `10`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut i = 0;
    let mut j = 0;
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    loop {
        if i >= a_chars.len() && j >= b_chars.len() {
            return Ordering::Equal;
        }
        if i >= a_chars.len() {
            return Ordering::Less;
        }
        if j >= b_chars.len() {
            return Ordering::Greater;
        }

        if a_chars[i].is_ascii_digit() && b_chars[j].is_ascii_digit() {
            let mut na = 0u64;
            let mut nb = 0u64;
            while i < a_chars.len() && a_chars[i].is_ascii_digit() {
                na = na
                    .saturating_mul(10)
                    .saturating_add((a_chars[i] as u64) - ('0' as u64));
                i += 1;
            }
            while j < b_chars.len() && b_chars[j].is_ascii_digit() {
                nb = nb
                    .saturating_mul(10)
                    .saturating_add((b_chars[j] as u64) - ('0' as u64));
                j += 1;
            }
            if na != nb {
                return na.cmp(&nb);
            }
        } else if a_chars[i] != b_chars[j] {
            return a_chars[i].cmp(&b_chars[j]);
        } else {
            i += 1;
            j += 1;
        }
    }
}

fn chapters_to_records(series_path: &str, media_kind: MediaKind) -> Vec<ChapterRecord> {
    let list = match media_kind {
        MediaKind::Comic => scan_series(series_path),
        MediaKind::Novel => scan_novel_series(series_path)
            .map(|n| n.chapters)
            .unwrap_or_default(),
    };
    list.into_iter()
        .map(|c| ChapterRecord {
            name: c.name,
            path: c.path,
            image_count: c.image_count,
            images: c.images,
        })
        .collect()
}

/// Scans a single novel file (`.epub` / `.txt`) or `.txt` folder into [`novel::ScannedNovel`].
pub fn scan_novel_series(path: &str) -> Option<novel::ScannedNovel> {
    let p = Path::new(path);
    if p.is_file() {
        if novel::is_epub(path) {
            return novel::scan_epub_file(path);
        }
        if novel::is_txt(path) {
            return novel::scan_txt_file(path);
        }
        return None;
    }
    if p.is_dir() {
        return novel::scan_txt_folder(path);
    }
    None
}

/// Scans a single series directory (or archive file path) into ordered [`ChapterSummary`] entries.
pub fn scan_series(series_dir: &str) -> Vec<ChapterSummary> {
    let dir = Path::new(series_dir);
    if dir.is_file() && archive::is_archive(series_dir) {
        let images = archive::list_archive_images(series_dir).unwrap_or_default();
        if images.is_empty() {
            return Vec::new();
        }
        let full_paths: Vec<String> = images
            .iter()
            .map(|img| format!("{series_dir}::{img}"))
            .collect();
        let name = dir
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("archive")
            .to_owned();
        return vec![ChapterSummary {
            name,
            path: series_dir.to_owned(),
            image_count: full_paths.len() as u32,
            images: full_paths,
        }];
    }
    if !dir.is_dir() {
        return Vec::new();
    }

    let entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();

    let subdirs: Vec<PathBuf> = entries.iter().filter(|p| p.is_dir()).cloned().collect();

    let archives: Vec<PathBuf> = entries
        .iter()
        .filter(|p| p.is_file() && archive::is_archive(p.to_str().unwrap_or("")))
        .cloned()
        .collect();

    if !subdirs.is_empty() || !archives.is_empty() {
        let mut chapters: Vec<ChapterSummary> = Vec::new();

        for sub in &subdirs {
            let images = scan_images(sub.to_str().unwrap_or(""));
            if images.is_empty() {
                continue;
            }
            chapters.push(ChapterSummary {
                name: sub
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned(),
                path: sub.to_str().unwrap_or("").to_owned(),
                image_count: images.len() as u32,
                images,
            });
        }

        for arch in &archives {
            let arch_str = arch.to_str().unwrap_or("").to_owned();
            let images = archive::list_archive_images(&arch_str).unwrap_or_default();
            if images.is_empty() {
                continue;
            }
            let full_paths: Vec<String> = images
                .iter()
                .map(|img| format!("{arch_str}::{img}"))
                .collect();
            chapters.push(ChapterSummary {
                name: arch
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or("archive")
                    .to_owned(),
                path: arch_str,
                image_count: full_paths.len() as u32,
                images: full_paths,
            });
        }

        natural_sort_by_key(&mut chapters, |c| &c.name);
        chapters
    } else {
        let images = scan_images(series_dir);
        if images.is_empty() {
            return Vec::new();
        }
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_owned();
        vec![ChapterSummary {
            name,
            path: series_dir.to_owned(),
            image_count: images.len() as u32,
            images,
        }]
    }
}

/// Scans all `root_dirs` for comic series directories and local novel files/folders.
pub fn scan_library(root_dirs: &[String]) -> Vec<SeriesSummary> {
    let mut result = Vec::new();
    for root in root_dirs {
        let root_path = Path::new(root);
        if !root_path.is_dir() {
            continue;
        }
        let entries = match std::fs::read_dir(root_path) {
            Ok(e) => e,
            Err(e) => {
                log::warn!("cannot read root dir {root}: {e}");
                continue;
            }
        };
        let count_before_root = result.len();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(path_str) = path.to_str().map(str::to_owned) else {
                log::warn!("non-UTF-8 path skipped");
                continue;
            };
            if path.is_file() {
                if novel::is_novel_file(&path_str) {
                    if let Some(scanned) = scan_novel_series(&path_str)
                        && !scanned.chapters.is_empty()
                    {
                        result.push(SeriesSummary {
                            path: path_str,
                            name: scanned.name,
                            chapter_count: scanned.chapters.len(),
                            cover_path: scanned.cover_path,
                            is_favorite: false,
                            status: ReadingStatus::None,
                            summary: scanned.summary,
                            media_kind: MediaKind::Novel,
                        });
                    }
                } else if archive::is_archive(&path_str) {
                    let chapters = scan_series(&path_str);
                    if !chapters.is_empty() {
                        let cover = chapters.first().and_then(|c| c.images.first().cloned());
                        let name = path
                            .file_stem()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_owned();
                        result.push(SeriesSummary {
                            path: path_str,
                            name,
                            chapter_count: chapters.len(),
                            cover_path: cover,
                            is_favorite: false,
                            status: ReadingStatus::None,
                            summary: None,
                            media_kind: MediaKind::Comic,
                        });
                    }
                }
                continue;
            }
            if !path.is_dir() {
                continue;
            }
            let chapters = scan_series(&path_str);
            if !chapters.is_empty() {
                let cover = chapters.first().and_then(|c| c.images.first().cloned());
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                result.push(SeriesSummary {
                    path: path_str,
                    name,
                    chapter_count: chapters.len(),
                    cover_path: cover,
                    is_favorite: false,
                    status: ReadingStatus::None,
                    summary: None,
                    media_kind: MediaKind::Comic,
                });
                continue;
            }
            if let Some(scanned) = novel::scan_txt_folder(&path_str)
                && !scanned.chapters.is_empty()
            {
                result.push(SeriesSummary {
                    path: path_str,
                    name: scanned.name,
                    chapter_count: scanned.chapters.len(),
                    cover_path: scanned.cover_path,
                    is_favorite: false,
                    status: ReadingStatus::None,
                    summary: scanned.summary,
                    media_kind: MediaKind::Novel,
                });
            }
        }
        // Fallback when user selects a single comic or txt-novel series directory directly as a root dir.
        if result.len() == count_before_root {
            let direct_images = scan_images(root);
            if !direct_images.is_empty() {
                let name = root_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(root)
                    .to_owned();
                let cover = direct_images.first().cloned();
                result.push(SeriesSummary {
                    path: root.to_owned(),
                    name,
                    chapter_count: 1,
                    cover_path: cover,
                    is_favorite: false,
                    status: ReadingStatus::None,
                    summary: None,
                    media_kind: MediaKind::Comic,
                });
            } else if let Some(scanned) = novel::scan_txt_folder(root)
                && !scanned.chapters.is_empty()
            {
                result.push(SeriesSummary {
                    path: root.to_owned(),
                    name: scanned.name,
                    chapter_count: scanned.chapters.len(),
                    cover_path: scanned.cover_path,
                    is_favorite: false,
                    status: ReadingStatus::None,
                    summary: scanned.summary,
                    media_kind: MediaKind::Novel,
                });
            }
        }
    }
    log::info!("library scan complete: {} items", result.len());
    result
}

/// Merges freshly scanned series into `db`, preserving user metadata and custom covers
/// while dropping series that are no longer present in the scanned root directories.
pub fn merge_into_db(
    db: &redb::Database,
    scanned: Vec<SeriesSummary>,
) -> Result<ScanResult, String> {
    let existing = operations::get_all_series(db)?;
    let mut existing_map: HashMap<String, SeriesRecord> =
        existing.into_iter().map(|s| (s.path.clone(), s)).collect();

    let mut new_records: Vec<SeriesRecord> = Vec::with_capacity(scanned.len());
    let mut seen: HashSet<String> = HashSet::with_capacity(scanned.len());
    let mut added = 0;

    for s in &scanned {
        if !seen.insert(s.path.clone()) {
            continue;
        }
        let chapters = chapters_to_records(&s.path, s.media_kind);
        if let Some(mut existing) = existing_map.remove(&s.path) {
            let keep_custom = existing
                .cover_path
                .as_deref()
                .is_some_and(|p| p.contains("::") || Path::new(p).exists());
            if !keep_custom && s.cover_path.is_some() {
                existing.cover_path = s.cover_path.clone();
            }
            existing.media_kind = s.media_kind;
            existing.chapters = chapters;
            existing.last_scanned = chrono::Utc::now().to_rfc3339();
            new_records.push(existing);
        } else {
            let epub_meta = if s.media_kind == MediaKind::Novel && novel::is_epub(&s.path) {
                novel::scan_epub_file(&s.path)
            } else {
                None
            };
            new_records.push(SeriesRecord {
                path: s.path.clone(),
                name: s.name.clone(),
                author: epub_meta.as_ref().and_then(|m| m.author.clone()),
                language: None,
                r#type: if s.media_kind == MediaKind::Novel {
                    Some("Novel".to_owned())
                } else {
                    None
                },
                tags: Vec::new(),
                summary: s
                    .summary
                    .clone()
                    .or_else(|| epub_meta.and_then(|m| m.summary)),
                cover_path: s.cover_path.clone(),
                status: ReadingStatus::None,
                is_favorite: false,
                chapters,
                last_scanned: chrono::Utc::now().to_rfc3339(),
                media_kind: s.media_kind,
            });
            added += 1;
        }
    }

    operations::replace_all_series(db, &new_records)?;
    let _ = operations::cleanup_stale_last_read(db);
    log::info!(
        "merged scan results: added={added}, total={}",
        new_records.len()
    );
    Ok(ScanResult {
        added,
        total_series: new_records.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_at;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn create_cbz(path: &Path, files: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        for (name, data) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn natural_cmp_orders_numbers_numerically() {
        let mut names = vec!["10.png", "2.png", "1.png", "20.png"];
        natural_sort_by_key(&mut names, |s| s);
        assert_eq!(names, vec!["1.png", "2.png", "10.png", "20.png"]);
    }

    #[test]
    fn scans_flat_folder_and_mixed_cbz_and_merges_db() {
        let root = tempdir().unwrap();

        // Flat single-chapter series
        let flat = root.path().join("OneShot");
        std::fs::create_dir_all(&flat).unwrap();
        std::fs::write(flat.join("2.png"), b"img2").unwrap();
        std::fs::write(flat.join("10.png"), b"img10").unwrap();
        std::fs::write(flat.join("1.png"), b"img1").unwrap();

        // Mixed folder + CBZ series
        let mixed = root.path().join("MixedSeries");
        let ch1 = mixed.join("Ch 1");
        std::fs::create_dir_all(&ch1).unwrap();
        std::fs::write(ch1.join("01.jpg"), b"jpg1").unwrap();
        create_cbz(
            &mixed.join("Ch 2.cbz"),
            &[
                ("02.png", b"p2"),
                ("01.png", b"p1"),
                ("__MACOSX/._01.png", b"x"),
            ],
        );

        let scanned = scan_library(&[root.path().to_string_lossy().into_owned()]);
        assert_eq!(scanned.len(), 2);

        let flat_chapters = scan_series(&flat.to_string_lossy());
        assert_eq!(flat_chapters.len(), 1);
        assert_eq!(flat_chapters[0].image_count, 3);
        assert!(flat_chapters[0].images[0].ends_with("1.png"));
        assert!(flat_chapters[0].images[2].ends_with("10.png"));

        let mixed_chapters = scan_series(&mixed.to_string_lossy());
        assert_eq!(mixed_chapters.len(), 2);
        assert_eq!(mixed_chapters[0].name, "Ch 1");
        assert_eq!(mixed_chapters[1].name, "Ch 2");
        assert_eq!(mixed_chapters[1].image_count, 2);
        assert!(mixed_chapters[1].images[0].ends_with("::01.png"));
        assert!(mixed_chapters[1].images[1].ends_with("::02.png"));

        let db = open_at(&root.path().join("test.redb")).unwrap();
        let res = merge_into_db(&db, scanned).unwrap();
        assert_eq!(res.added, 2);
        assert_eq!(res.total_series, 2);
    }

    #[test]
    fn removing_root_prunes_series_and_preserves_remaining_metadata() {
        let tmp = tempdir().unwrap();
        let root_a = tmp.path().join("RootA");
        let root_b = tmp.path().join("RootB");
        let s_a = root_a.join("MangaA");
        let s_b = root_b.join("MangaB");
        std::fs::create_dir_all(&s_a).unwrap();
        std::fs::create_dir_all(&s_b).unwrap();
        std::fs::write(s_a.join("1.png"), b"a1").unwrap();
        std::fs::write(s_b.join("1.png"), b"b1").unwrap();

        let root_a_str = root_a.to_string_lossy().into_owned();
        let root_b_str = root_b.to_string_lossy().into_owned();
        let s_a_str = s_a.to_string_lossy().into_owned();
        let s_b_str = s_b.to_string_lossy().into_owned();

        let db = open_at(&tmp.path().join("test.redb")).unwrap();
        let scanned_both = scan_library(&[root_a_str.clone(), root_b_str.clone()]);
        assert_eq!(scanned_both.len(), 2);
        merge_into_db(&db, scanned_both).unwrap();

        operations::update_series(&db, &s_b_str, |s| {
            s.is_favorite = true;
            s.name = "Custom B".to_owned();
        })
        .unwrap();
        operations::save_reading_progress(
            &db,
            &ReadingProgress {
                series_path: s_a_str.clone(),
                chapter_path: s_a_str.clone(),
                page_index: 0,
                updated_at: "2026-11-27T00:00:00Z".to_owned(),
            },
            false,
        )
        .unwrap();

        // Remove RootA: MangaA and its last_read_series pointer are pruned, while MangaB metadata stays intact.
        let removed =
            operations::prune_series_outside_roots(&db, std::slice::from_ref(&root_b_str)).unwrap();
        assert_eq!(removed, 1);
        let remaining = operations::get_all_series(&db).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].path, s_b_str);
        assert_eq!(remaining[0].name, "Custom B");
        assert!(remaining[0].is_favorite);
        assert!(operations::get_last_read_series(&db).unwrap().is_none());

        // Rescanning only RootB via merge_into_db keeps Custom B and drops anything outside RootB.
        let scanned_b = scan_library(&[root_b_str]);
        let res = merge_into_db(&db, scanned_b).unwrap();
        assert_eq!(res.total_series, 1);
        assert_eq!(
            operations::get_series(&db, &s_b_str).unwrap().name,
            "Custom B"
        );

        // Removing all roots empties SERIES_TABLE cleanly.
        let removed_all = operations::prune_series_outside_roots(&db, &[]).unwrap();
        assert_eq!(removed_all, 1);
        assert!(operations::get_all_series(&db).unwrap().is_empty());
    }
}
