//! End-to-end Headless UI integration tests for Mango 1.1.1.
//!
//! Covers:
//! - App shell, title bar, sidebar navigation (`漫画库`, `收藏`, `设置`), About dialog, and theme switching
//! - Live `zh-CN` <-> `en-US` locale switching across shell, sidebar, and settings
//! - Library scanning (folder-based chapters and `.cbz` archives with valid generated PNGs)
//! - Search, status/favorite filtering, context-menu favorite toggle, and batch status/favorite updates
//! - Series Detail navigation, inline metadata & tag editing, and `mango.redb` persistence across restart
//! - Immersive Reader (Scroll / PageFlip, Single / Double spread, RTL, zoom, page navigation,
//!   progress persistence, and Library Continue Reading banner)

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nsh_app_mango::{shell, store};
use nsh_base::theme;
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

struct TestLaunchConfig {
    db_path: PathBuf,
    root_dir: Option<String>,
}

static TEST_INIT_LOCK: Mutex<()> = Mutex::new(());
static PENDING_LAUNCH: Mutex<Option<TestLaunchConfig>> = Mutex::new(None);
static LAST_BACK_HANDLED: AtomicBool = AtomicBool::new(false);

struct TestApp {
    app: Headless,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl std::ops::Deref for TestApp {
    type Target = Headless;

    fn deref(&self) -> &Self::Target {
        &self.app
    }
}

impl std::ops::DerefMut for TestApp {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.app
    }
}

#[component]
fn IsolatedMangoApp() -> impl IntoElement {
    let cfg = PENDING_LAUNCH
        .lock()
        .unwrap()
        .take()
        .expect("PENDING_LAUNCH must be set before starting IsolatedMangoApp");
    store::init_with_db_path(Some(cfg.db_path));

    let root_dir = cfg.root_dir;
    let content = move || {
        let root_for_press = root_dir.clone();
        view()
            .flex_1()
            .relative()
            .bg(move || {
                if matches!(store::route(), store::Route::Reader { .. }) {
                    AdaptiveColor::from(bento::ui::color("reader-canvas").dark)
                } else {
                    theme().background
                }
            })
            .text_color(move || theme().foreground)
            .child(shell::screen())
            .child(
                view()
                    .test_id("test-add-root")
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(move || {
                        if let Some(dir) = root_for_press.clone() {
                            store::add_root_dir(dir);
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-mobile-back")
                    .absolute()
                    .top(px(0.0))
                    .left(px(2.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        let handled = store::handle_mobile_back();
                        LAST_BACK_HANDLED.store(handled, Ordering::SeqCst);
                    }),
            )
            .child(
                view()
                    .test_id("test-fail-alpha-cover")
                    .absolute()
                    .top(px(0.0))
                    .left(px(4.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        if let Some(cover) = store::all_series()
                            .into_iter()
                            .find(|s| s.name == "Alpha Manga")
                            .and_then(|s| s.cover_path)
                        {
                            store::mark_image_failed(&cover);
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-clear-alpha-cover")
                    .absolute()
                    .top(px(0.0))
                    .left(px(6.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        if let Some(cover) = store::all_series()
                            .into_iter()
                            .find(|s| s.name == "Alpha Manga")
                            .and_then(|s| s.cover_path)
                        {
                            store::clear_image_failed(&cover);
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-inject-dup-beta")
                    .absolute()
                    .top(px(0.0))
                    .left(px(8.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        if let Some(beta) = store::all_series()
                            .into_iter()
                            .find(|s| s.name == "Beta Archive")
                        {
                            store::push_test_series_summary(beta);
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-open-offscreen-alpha")
                    .absolute()
                    .top(px(0.0))
                    .left(px(10.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        if let Some(alpha) = store::all_series()
                            .into_iter()
                            .find(|s| s.name == "Alpha Manga")
                        {
                            store::set_grid_viewport_metrics(
                                false, 900.0, 400.0, 4, 284.0, 12.0, 0.0,
                            );
                            if !store::is_grid_card_visible(false, 0) {
                                store::open_series_from_grid(false, alpha.path, 0);
                            }
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-remove-first-root")
                    .absolute()
                    .top(px(0.0))
                    .left(px(16.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        if let Some(root) = store::settings().comic_root_dirs.first().cloned() {
                            store::remove_root_dir(&root);
                        }
                    }),
            )
            .child(
                view()
                    .test_id("test-verify-odd-double-resume")
                    .absolute()
                    .top(px(0.0))
                    .left(px(18.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        store::reader_set_mode(nsh_app_mango::db::models::ReadingMode::PageFlip);
                        store::reader_set_layout(nsh_app_mango::db::models::PageLayout::Single);
                        store::set_rtl(false);
                        store::reader_set_page(3);
                        store::reader_set_layout(nsh_app_mango::db::models::PageLayout::Double);
                        assert_eq!(store::reader_page(), 2);
                        // Force odd index directly via page jump-style state through Single -> next on 5-page mock?
                        // Wait: Vol 01 has 4 pages (0..=3); confirm Single->Double aligns 3->2 cleanly.
                        assert_eq!(store::reader_display_page(), 2);
                    }),
            )
            .child(
                view()
                    .test_id("test-sim-reduce-on")
                    .absolute()
                    .top(px(0.0))
                    .left(px(12.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        bento::motion::set_simulated_reduce_motion(true);
                    }),
            )
            .child(
                view()
                    .test_id("test-sim-reduce-off")
                    .absolute()
                    .top(px(0.0))
                    .left(px(14.0))
                    .w(px(1.0))
                    .h(px(1.0))
                    .opacity(0.0)
                    .on_press(|| {
                        bento::motion::set_simulated_reduce_motion(false);
                    }),
            )
    };
    if bento::shell::is_mobile_platform() {
        content().into_element()
    } else {
        bento::shell::desktop_window("Mango", 900.0, 600.0, 48.0, content).into_element()
    }
}

fn start_isolated(db_path: PathBuf, root_dir: Option<String>) -> Result<TestApp, String> {
    start_isolated_with_clock(
        Os::Windows,
        Idiom::Desktop,
        1040.0,
        680.0,
        db_path,
        root_dir,
        "Mango",
        false,
    )
}

fn start_isolated_manual_clock(
    db_path: PathBuf,
    root_dir: Option<String>,
) -> Result<TestApp, String> {
    start_isolated_with_clock(
        Os::Windows,
        Idiom::Desktop,
        1040.0,
        680.0,
        db_path,
        root_dir,
        "Mango",
        true,
    )
}

fn start_isolated_with(
    os: Os,
    idiom: Idiom,
    width: f32,
    height: f32,
    db_path: PathBuf,
    root_dir: Option<String>,
    wait_label: &str,
) -> Result<TestApp, String> {
    start_isolated_with_clock(
        os, idiom, width, height, db_path, root_dir, wait_label, false,
    )
}

#[allow(clippy::too_many_arguments)]
fn start_isolated_with_clock(
    os: Os,
    idiom: Idiom,
    width: f32,
    height: f32,
    db_path: PathBuf,
    root_dir: Option<String>,
    wait_label: &str,
    manual_clock: bool,
) -> Result<TestApp, String> {
    let guard = TEST_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    *PENDING_LAUNCH.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(TestLaunchConfig { db_path, root_dir });
    LAST_BACK_HANDLED.store(false, Ordering::SeqCst);

    let tokens =
        nsh_base::tokens_of(Some(include_str!("../theme.json"))).map_err(|e| e.to_string())?;
    let mut cfg = EngineConfig::new(Root::of::<IsolatedMangoApp>().tokens(tokens));
    cfg.viewport = Size::new(Points(width), Points(height));
    cfg.environment.os = os;
    cfg.environment.idiom = idiom;
    if manual_clock {
        cfg.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    }
    let mut app = Headless::start(cfg).map_err(|e| e.to_string())?;
    app.wait_for(wait_label)?;
    Ok(TestApp { app, _guard: guard })
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(&chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Generates a valid 2x2 RGB PNG image payload without external image encoder crates.
fn make_valid_png(rgb: [u8; 3]) -> Vec<u8> {
    let width = 2u32;
    let height = 2u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    push_png_chunk(&mut out, *b"IHDR", &ihdr);

    let mut raw = Vec::new();
    for _ in 0..height {
        raw.push(0); // filter type 0
        raw.extend(std::iter::repeat_n(rgb, width as usize).flatten());
    }

    let len = raw.len() as u16;
    let mut zlib = Vec::with_capacity(raw.len() + 11);
    zlib.extend_from_slice(&[0x78, 0x01, 0x01]);
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    push_png_chunk(&mut out, *b"IDAT", &zlib);

    push_png_chunk(&mut out, *b"IEND", &[]);
    out
}

fn write_cbz(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let file = std::fs::File::create(path).expect("create cbz");
    let mut zip = zip::ZipWriter::new(file);
    for (name, bytes) in entries {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("start zip entry");
        zip.write_all(bytes).expect("write zip entry");
    }
    zip.finish().expect("finish cbz");
}

struct TempLibrary {
    _dir: TempDir,
    db_path: PathBuf,
    root_dir: PathBuf,
}

fn create_temp_library() -> TempLibrary {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("mango.redb");
    let root_dir = dir.path().join("comics");
    std::fs::create_dir_all(&root_dir).expect("create comics root");

    // 1. Folder-based series with 2 chapters
    let alpha_ch1 = root_dir.join("Alpha Manga").join("Ch 01");
    let alpha_ch2 = root_dir.join("Alpha Manga").join("Ch 02");
    std::fs::create_dir_all(&alpha_ch1).unwrap();
    std::fs::create_dir_all(&alpha_ch2).unwrap();
    std::fs::write(alpha_ch1.join("01.png"), make_valid_png([220, 40, 40])).unwrap();
    std::fs::write(alpha_ch1.join("02.png"), make_valid_png([40, 220, 40])).unwrap();
    std::fs::write(alpha_ch2.join("01.png"), make_valid_png([40, 40, 220])).unwrap();
    std::fs::write(alpha_ch2.join("02.png"), make_valid_png([220, 220, 40])).unwrap();

    // 2. CBZ archive series with 2 chapters (4 pages in Vol 01, 2 pages in Vol 02)
    let beta_dir = root_dir.join("Beta Archive");
    std::fs::create_dir_all(&beta_dir).unwrap();
    write_cbz(
        &beta_dir.join("Vol 01.cbz"),
        &[
            ("01.png", make_valid_png([10, 100, 200])),
            ("02.png", make_valid_png([20, 120, 210])),
            ("03.png", make_valid_png([30, 140, 220])),
            ("04.png", make_valid_png([40, 160, 230])),
        ],
    );
    write_cbz(
        &beta_dir.join("Vol 02.cbz"),
        &[
            ("01.png", make_valid_png([200, 100, 10])),
            ("02.png", make_valid_png([210, 120, 20])),
        ],
    );

    TempLibrary {
        _dir: dir,
        db_path,
        root_dir,
    }
}

fn reveal_reader_hud(app: &mut Headless) -> Result<(), String> {
    let hud_visible = |screen: &nsh_testing::Screen| {
        screen.matches("label:阅读器设置") == Ok(true)
            || screen.matches("label:Reader Settings") == Ok(true)
    };
    if hud_visible(app.screen()) {
        return Ok(());
    }
    let nodes = app.screen().layout_nodes();
    // Try pressing a reader page row (Scroll mode) or the center 50% canvas zone (PageFlip mode).
    let mut candidates: Vec<_> = nodes
        .iter()
        .filter(|n| {
            let w = n.bounds.size.width.0;
            let h = n.bounds.size.height.0;
            w > 400.0 && h > 1.0
        })
        .map(|n| n.id)
        .collect();
    candidates.reverse();

    for id in candidates {
        if app.press(&format!("view:{id}")).is_ok() && hud_visible(app.screen()) {
            return Ok(());
        }
    }
    Err("could not reveal reader HUD via press on reader canvas".to_owned())
}

#[test]
fn shell_sidebar_locale_switch_theme_and_about_dialog() -> Result<(), String> {
    let lib = create_temp_library();
    let mut app = start_isolated(lib.db_path.clone(), None)?;

    // Verify Mango v1.1.0 shell, title bar, and Chinese sidebar labels
    assert!(app.screen().shows("Mango"));
    assert!(app.screen().shows(concat!("v", env!("CARGO_PKG_VERSION"))));
    assert!(app.screen().shows("漫画系列"));
    assert!(app.screen().shows("书库"));
    assert!(app.screen().shows("收藏"));
    assert!(app.screen().shows("设置"));
    assert!(app.screen().shows("尚未配置漫画目录"));

    // Open About dialog from brand pill and close it
    app.press("label:关于 Mango")?;
    app.wait_for("开源协议")?;
    assert!(app.screen().shows("Summe-rsnow/Mango"));
    assert!(app.screen().shows("打开发布页 (GitHub Releases)"));
    assert!(app.screen().shows(concat!("v", env!("CARGO_PKG_VERSION"))));
    app.press("关闭")?;
    app.wait_for_gone("打开发布页 (GitHub Releases)", Duration::from_secs(2))?;

    // Switch themes
    app.press("label:深色模式")?;
    app.press("label:浅色模式")?;
    app.press("label:跟随系统")?;

    // Navigate sidebar to Favorites & Settings
    app.press("label:收藏")?;
    app.wait_for("暂无收藏漫画")?;
    app.press("label:设置")?;
    app.wait_for("尚未添加漫画目录")?;
    assert!(app.screen().shows("阅读模式"));
    assert!(app.screen().shows("漫画目录"));

    // Switch language to en-US in Settings and verify live updates across settings, sidebar, shell, and About dialog
    app.press("English")?;
    app.wait_for("Settings")?;
    assert!(app.screen().shows("Reading Mode"));
    assert!(app.screen().shows("PageFlip"));
    assert!(app.screen().shows("Page Layout"));
    assert!(app.screen().shows("Fit Mode"));
    assert!(app.screen().shows("Right-to-left (RTL)"));
    assert!(app.screen().shows("Auto-read single chapter"));
    assert!(app.screen().shows("Comic Directories"));
    assert!(app.screen().shows("Add Directory..."));
    assert!(app.screen().shows("Library"));
    assert!(app.screen().shows("Favorites"));
    assert!(app.screen().shows("Language"));

    // Verify Bento title-bar theme buttons and About dialog translate live into English
    app.press("label:Dark >> nth=0")?;
    app.press("label:Light >> nth=0")?;
    app.press("label:System >> nth=0")?;
    app.press("label:About")?;
    app.wait_for("Open GitHub Releases")?;
    assert!(
        app.screen()
            .shows("Lightweight, high-performance native local comic reader")
    );
    assert!(app.screen().shows("Version"));
    assert!(app.screen().shows("License"));
    assert!(app.screen().shows("Repository"));
    assert!(!app.screen().shows("打开发布页 (GitHub Releases)"));
    assert!(!app.screen().shows("轻量高性能原生本地漫画与小说阅读器"));
    app.press("Close")?;
    app.wait_for_gone("Close", Duration::from_secs(2))?;

    app.press("label:Library")?;
    app.wait_for("Comic Series")?;
    assert!(app.screen().shows("No comic directories configured"));

    // Switch back to zh-CN via sidebar language button and verify About dialog flips back too
    app.press("label:Language")?;
    app.wait_for("漫画系列")?;
    assert!(app.screen().shows("书库"));
    assert!(app.screen().shows("收藏"));
    assert!(app.screen().shows("设置"));
    assert!(app.screen().shows("尚未配置漫画目录"));
    app.press("label:关于")?;
    app.wait_for("打开发布页 (GitHub Releases)")?;
    assert!(app.screen().shows("轻量高性能原生本地漫画与小说阅读器"));
    app.press("关闭")?;
    app.wait_for_gone("打开发布页 (GitHub Releases)", Duration::from_secs(2))?;

    Ok(())
}

#[test]
fn library_scan_search_filter_favorite_batch_and_detail_persistence() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    // Add temp library root directory and wait for async scan (folder + CBZ series)
    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Beta Archive")?;
    assert!(app.screen().shows("2 部漫画"));
    assert!(app.screen().shows("2 话"));

    // Search filters visible cards and clears back to full list
    app.type_text("label:搜索漫画...", "Beta")?;
    app.wait_for_gone("Alpha Manga", Duration::from_secs(2))?;
    assert!(app.screen().shows("Beta Archive"));
    assert!(app.screen().shows("1 部漫画"));

    app.press("label:清空搜索")?;
    app.wait_for("Alpha Manga")?;
    assert!(app.screen().shows("2 部漫画"));

    // Context menu: toggle favorite & set status on Alpha Manga
    app.right_click("label:Alpha Manga")?;
    app.wait_for("编辑信息...")?;
    app.press("role:menuitem[收藏]")?;
    app.wait_for_gone("编辑信息...", Duration::from_secs(2))?;

    app.right_click("label:Alpha Manga")?;
    app.wait_for("编辑信息...")?;
    app.press("待看 >> nth=1")?;
    app.wait_for_gone("编辑信息...", Duration::from_secs(2))?;
    app.wait_for("待看")?;

    // Filter by status ("待看") and by Favorites chip
    app.press("待看 >> nth=0")?;
    app.wait_for_gone("Beta Archive", Duration::from_secs(2))?;
    assert!(app.screen().shows("Alpha Manga"));

    app.press("role:button[收藏] >> nth=1")?;
    assert!(app.screen().shows("Alpha Manga"));
    assert!(!app.screen().shows("Beta Archive"));

    app.press("全部")?;
    app.wait_for("Beta Archive")?;

    // Batch selection: select both series and batch update status to Completed ("看完")
    app.press("选择")?;
    app.wait_for("退出选择")?;
    app.press("label:Alpha Manga")?;
    app.press("label:Beta Archive")?;
    app.wait_for("已选择 2 项")?;
    app.press("设置状态")?;
    app.wait_for("未设置")?;
    app.press("看完 >> nth=1")?;
    app.wait_for_gone("已选择 2 项", Duration::from_secs(2))?;

    app.press("看完 >> nth=0")?;
    assert!(app.screen().shows("2 部漫画"));
    assert!(app.screen().shows("Alpha Manga"));
    assert!(app.screen().shows("Beta Archive"));
    app.press("全部")?;

    // Navigate to Series Detail for Alpha Manga, open overflow menu -> edit metadata & tags, and save
    app.press("label:Alpha Manga")?;
    app.wait_for("label:更多操作")?;
    assert!(app.screen().shows("Ch 01"));
    assert!(app.screen().shows("Ch 02"));

    app.press("label:更多操作")?;
    app.wait_for("编辑")?;
    app.press("编辑")?;
    app.wait_for("保存")?;
    app.clear("label:名称")?;
    app.type_text("label:名称", "Alpha Manga Revised")?;
    app.type_text("label:作者", "Katsuhiro")?;
    app.type_text("label:语言", "ja-JP")?;
    app.type_text("label:类型", "Manga")?;
    app.type_text("输入标签后按回车或逗号...", "Action")?;
    app.submit("Action")?;
    app.type_text("输入标签后按回车或逗号...", "SciFi")?;
    app.submit("SciFi")?;
    app.type_text("label:简介", "Classic cyberpunk series")?;
    app.press("保存")?;

    app.wait_for("Alpha Manga Revised")?;
    assert!(app.screen().shows("Katsuhiro"));
    assert!(app.screen().shows("Action"));
    assert!(app.screen().shows("SciFi"));
    assert!(app.screen().shows("Classic cyberpunk series"));

    // Restart app against the same isolated mango.redb and verify persistence
    drop(app);
    let mut restarted = start_isolated(lib.db_path.clone(), None)?;
    restarted.wait_for("Alpha Manga Revised")?;
    restarted.press("label:Alpha Manga Revised")?;
    restarted.wait_for("Katsuhiro")?;
    assert!(restarted.screen().shows("Action"));
    assert!(restarted.screen().shows("SciFi"));
    assert!(restarted.screen().shows("Classic cyberpunk series"));

    Ok(())
}

#[test]
fn reader_modes_rtl_navigation_progress_save_and_continue_reading_banner() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;

    // Open Beta Archive detail and launch Vol 01 (.cbz) in Reader
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;

    // HUD should be visible immediately on Reader entry (1 / 4), and image node must have non-zero size
    app.wait_for("1 / 4")?;
    let has_visible_scroll_img = app.screen().layout_nodes().iter().any(|n| {
        matches!(n.kind, nsh_core::ViewKind::Image)
            && n.bounds.size.width.0 > 100.0
            && n.bounds.size.height.0 > 100.0
    });
    assert!(
        has_visible_scroll_img,
        "Scroll mode reader image collapsed to zero size!"
    );

    // Open Quick Settings popover: switch Scroll -> PageFlip, Single -> Double, and toggle RTL
    app.press("label:阅读器设置")?;
    app.wait_for("阅读模式")?;
    app.press("翻页")?;
    app.wait_for("页面布局")?;
    let has_visible_pageflip_img = app.screen().layout_nodes().iter().any(|n| {
        matches!(n.kind, nsh_core::ViewKind::Image)
            && n.bounds.size.width.0 > 100.0
            && n.bounds.size.height.0 > 100.0
    });
    assert!(
        has_visible_pageflip_img,
        "PageFlip mode reader image collapsed to zero size!"
    );
    app.press("双页")?;
    app.wait_for("1-2 / 4")?;

    app.press("label:从右到左")?;

    // Close Quick Settings popover with Escape, then navigate pages in RTL Double PageFlip mode:
    // pressing Left in RTL advances to pages 3-4 / 4
    app.press_key("escape")?;
    app.wait_for_gone("页面布局", Duration::from_secs(2))?;
    app.press_key("left")?;
    app.wait_for("3-4 / 4")?;

    // Switch back to Single page so saved page_index=2 displays cleanly as Page 3 / 4, then zoom
    app.press("label:阅读器设置")?;
    app.wait_for("单页")?;
    app.press("单页")?;
    app.wait_for("3 / 4")?;
    app.press("label:放大")?;
    app.wait_for("125%")?;

    // Close popover, exit Reader -> flushes progress to mango.redb -> return to Library
    app.press_key("escape")?;
    app.wait_for_gone("单页", Duration::from_secs(2))?;
    app.press("label:返回")?;
    app.wait_for("继续阅读")?;
    assert!(app.screen().shows("Vol 01 · 第 3 / 4 页"));

    app.press("返回")?;
    app.wait_for("Beta Archive")?;
    assert!(app.screen().shows("Vol 01 · 第 3 / 4 页"));

    // Clicking Continue Reading in Library resumes Reader at saved progress (page 3 / 4)
    app.press("继续阅读")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    reveal_reader_hud(&mut app)?;
    app.wait_for("3 / 4")?;

    Ok(())
}

#[test]
fn removing_root_dir_in_settings_removes_series_from_library() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    assert!(app.screen().shows("Beta Archive"));

    // Navigate to Settings and remove the configured root directory via confirmation dialog
    app.press("label:设置")?;
    app.wait_for("移除")?;
    app.press("移除")?;
    app.wait_for("移除漫画目录")?;
    app.press("取消")?;
    app.wait_for_gone("移除漫画目录", Duration::from_secs(2))?;
    assert!(!app.screen().shows("尚未添加漫画目录"));

    app.press("label:移除")?;
    app.wait_for("移除漫画目录")?;
    app.press("text:移除")?;
    app.wait_for_gone("移除漫画目录", Duration::from_secs(2))?;
    app.wait_for("尚未添加漫画目录")?;

    // Return to Library: removed root's series must be gone and empty state restored
    app.press("label:书库")?;
    app.wait_for("尚未配置漫画目录")?;
    assert!(!app.screen().shows("Alpha Manga"));
    assert!(!app.screen().shows("Beta Archive"));

    Ok(())
}

#[test]
fn reader_page_jump_scroll_pageflip_double_clamp_and_cancel() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    // Scroll mode: click center page indicator -> type 3 -> Enter -> jumps to 3 / 4
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "3")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    app.wait_for("3 / 4")?;

    // Out-of-range high (99) via confirm button clamps cleanly to 4 / 4
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "99")?;
    app.press("id:reader-page-jump-confirm")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    app.wait_for("4 / 4")?;

    // Out-of-range low (0) via Enter clamps cleanly to 1 / 4
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "0")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    app.wait_for("1 / 4")?;

    // Escape cancels page jump without changing page or exiting Reader
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "2")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    assert!(app.screen().shows("1 / 4"));
    assert!(app.screen().matches("id:reader-canvas")?);

    // Double spread PageFlip: jumping to page 4 aligns to spread 3-4 / 4, then Left returns to 1-2 / 4
    app.press("label:阅读器设置")?;
    app.wait_for("阅读模式")?;
    app.press("翻页")?;
    app.wait_for("双页")?;
    app.press("双页")?;
    app.wait_for("1-2 / 4")?;
    app.press_key("escape")?;
    app.wait_for_gone("双页", Duration::from_secs(2))?;

    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "4")?;
    app.press_key("enter")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    app.wait_for("3-4 / 4")?;

    app.press_key("left")?;
    app.wait_for("1-2 / 4")?;

    // Back to Single + zoomed to 125%: typing "10" in jump input must NOT trigger '0' zoom reset
    app.press("label:阅读器设置")?;
    app.wait_for("单页")?;
    app.press("单页")?;
    app.wait_for("1 / 4")?;
    app.press("label:放大")?;
    app.wait_for("125%")?;
    app.press_key("escape")?;
    app.wait_for_gone("单页", Duration::from_secs(2))?;

    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-input")?;
    app.type_text("id:reader-page-jump-input", "10")?;
    assert_eq!(
        app.screen().input_text("id:reader-page-jump-input")?,
        Some("10")
    );
    app.press_key("enter")?;
    app.wait_for_gone("id:reader-page-jump-input", Duration::from_secs(2))?;
    app.wait_for("4 / 4")?;

    // Zoom stayed at 125% while typing '0' inside input, and '0' outside input resets it to 100%
    app.press("label:阅读器设置")?;
    app.wait_for("125%")?;
    app.press_key("escape")?;
    app.wait_for_gone("125%", Duration::from_secs(2))?;
    app.press_key("0")?;
    app.press("label:阅读器设置")?;
    app.wait_for("100%")?;

    Ok(())
}

#[test]
fn reader_stays_dark_when_outer_theme_is_light() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    // Switch outer Mango theme to explicit Light appearance
    app.set_environment("light color scheme", |env| {
        env.color_scheme = nsh_engine::ColorScheme::Light;
    })?;
    app.press("label:浅色模式")?;

    // Confirm outer Library shell is genuinely in Light mode (#1f1f1f foreground H1)
    assert_eq!(
        app.screen().span_style("text:漫画系列 >> nth=1")?.color.0,
        0x1f1f_1fff
    );

    // Load series and open Reader
    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    // Canvas, top bar, bottom pill, and page text stay dark (Mochi v1.1.0 reader_dark/reader_color)
    assert_eq!(
        app.screen()
            .view_style("id:reader-canvas")?
            .and_then(|s| s.background_color),
        Some(0x090b_10ff)
    );
    assert_eq!(
        app.screen()
            .view_style("id:reader-hud-top")?
            .and_then(|s| s.background_color),
        Some(0x1116_20e6)
    );
    assert_eq!(
        app.screen()
            .view_style("id:reader-hud-bottom")?
            .and_then(|s| s.background_color),
        Some(0x1116_20e6)
    );
    assert_eq!(
        app.screen()
            .span_style("id:reader-hud-bottom >> text:1 / 4")?
            .color
            .0,
        0xf1f5_f9ff
    );

    // Quick Settings popover & segmented items stay dark
    app.press("label:阅读器设置")?;
    app.wait_for("id:reader-quick-settings-popup")?;
    assert_eq!(
        app.screen()
            .span_style("id:reader-quick-settings-popup >> text:阅读器设置")?
            .color
            .0,
        0xf1f5_f9ff
    );
    assert_eq!(
        app.screen()
            .span_style("id:reader-quick-settings-popup >> text:滚动")?
            .color
            .0,
        0xd3e3_fdff
    );
    app.press_key("escape")?;
    app.wait_for_gone("id:reader-quick-settings-popup", Duration::from_secs(2))?;

    // Chapter Picker active row uses dark primary-foreground (#062e6f)
    app.press("label:章节目录")?;
    app.wait_for("id:reader-chapter-picker-popup")?;
    assert_eq!(
        app.screen()
            .span_style("id:reader-chapter-picker-popup >> text:Vol 01")?
            .color
            .0,
        0x062e_6fff
    );
    app.press_key("escape")?;
    app.wait_for_gone("id:reader-chapter-picker-popup", Duration::from_secs(2))?;

    // Page Jump popover input & confirm button use dark background (#0e1117) and dark primary (#8ab4f8)
    app.press("id:reader-page-indicator")?;
    app.wait_for("id:reader-page-jump-popup")?;
    assert_eq!(
        app.screen()
            .view_style("id:reader-page-jump-input")?
            .and_then(|s| s.background_color),
        Some(0x0e11_17ff)
    );
    assert_eq!(
        app.screen()
            .view_style("id:reader-page-jump-confirm")?
            .and_then(|s| s.background_color),
        Some(0x8ab4_f8ff)
    );

    Ok(())
}

fn hide_reader_hud(app: &mut Headless) -> Result<(), String> {
    if app.screen().matches("id:reader-hud-top") != Ok(true) {
        return Ok(());
    }
    let nodes = app.screen().layout_nodes();
    let mut candidates: Vec<_> = nodes
        .iter()
        .filter(|n| {
            let w = n.bounds.size.width.0;
            let h = n.bounds.size.height.0;
            w > 400.0 && h > 100.0
        })
        .map(|n| n.id)
        .collect();
    candidates.reverse();

    for id in candidates {
        if app.press(&format!("view:{id}")).is_ok()
            && app.screen().matches("id:reader-hud-top") != Ok(true)
        {
            return Ok(());
        }
    }
    Err("could not hide reader HUD via press on reader canvas".to_owned())
}

#[test]
fn reader_window_controls_hide_with_hud_and_localize() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    // Reader HUD is visible on entry, including custom hideable top-right window controls
    assert!(app.screen().matches("id:reader-hud-top")?);
    assert!(app.screen().matches("id:reader-window-controls")?);
    assert!(app.screen().matches("id:reader-win-minimize")?);
    assert!(app.screen().matches("id:reader-win-maximize")?);
    assert!(app.screen().matches("id:reader-win-close")?);
    assert!(app.screen().matches("label:最小化")?);
    assert!(app.screen().matches("label:最大化")?);
    assert!(app.screen().matches("label:关闭窗口")?);

    // Clicking the comic canvas hides both HUD bars AND the top-right window controls
    hide_reader_hud(&mut app)?;
    assert!(!app.screen().matches("id:reader-hud-top")?);
    assert!(!app.screen().matches("id:reader-hud-bottom")?);
    assert!(!app.screen().matches("id:reader-window-controls")?);
    assert!(!app.screen().matches("id:reader-win-minimize")?);
    assert!(!app.screen().matches("id:reader-win-maximize")?);
    assert!(!app.screen().matches("id:reader-win-close")?);

    // Clicking the comic canvas again reveals HUD bars and top-right window controls
    reveal_reader_hud(&mut app)?;
    assert!(app.screen().matches("id:reader-hud-top")?);
    assert!(app.screen().matches("id:reader-window-controls")?);
    assert!(app.screen().matches("id:reader-win-close")?);

    // Exit reader, switch to English, re-enter reader and verify English window control labels
    app.press("label:返回")?;
    app.wait_for("Vol 01")?;
    app.press("label:语言")?;
    app.wait_for("Chapters")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("Scanning...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    assert!(app.screen().matches("label:Minimize")?);
    assert!(app.screen().matches("label:Maximize")?);
    assert!(app.screen().matches("label:Close Window")?);

    // Also hides cleanly in PageFlip mode
    app.press("label:Reader Settings")?;
    app.wait_for("Page Flip")?;
    app.press("Page Flip")?;
    app.press_key("escape")?;
    app.wait_for_gone("Page Flip", Duration::from_secs(2))?;
    hide_reader_hud(&mut app)?;
    assert!(!app.screen().matches("id:reader-window-controls")?);
    reveal_reader_hud(&mut app)?;
    assert!(app.screen().matches("id:reader-window-controls")?);

    Ok(())
}

#[test]
fn novel_detail_renders_chapter_list_and_char_counts() -> Result<(), String> {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("mango.redb");
    let root_dir = dir.path().join("novels");
    std::fs::create_dir_all(&root_dir).expect("create novels root");

    let sample_txt =
        "序章 起始\n这是序章的正文内容，用于测试小说章节列表。\n第一章 启程\n踏上新的旅途。";
    std::fs::write(root_dir.join("测试轻小说.txt"), sample_txt).unwrap();

    let root_str = root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(db_path, Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("测试轻小说")?;
    assert!(app.screen().matches("text:2 章")?);

    app.press("label:测试轻小说")?;
    app.wait_for("序章 起始")?;
    assert!(app.screen().matches("text:第一章 启程")?);
    assert!(app.screen().matches("text:2 章")?);
    // Novel detail should show character counts ("字") rather than comic page counts ("1 页")
    assert!(!app.screen().matches("text:1 页")?);
    assert!(!app.screen().matches("text:2 话")?);

    Ok(())
}

#[test]
fn settings_accent_color_and_reader_status_bar_persist() -> Result<(), String> {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("mango.redb");

    {
        let mut app = start_isolated(db_path.clone(), None)?;
        app.press("label:设置")?;
        app.wait_for("主题强调色")?;
        assert!(app.screen().matches("text:阅读器底部状态栏")?);

        // Select Sakura accent preset & toggle reader status bar off
        app.press("label:樱花粉")?;
        app.press("label:阅读器底部状态栏")?;
    }

    // Verify persisted values in mango.redb directly
    {
        let db = nsh_app_mango::db::open_at(&db_path)?;
        let saved = nsh_app_mango::db::operations::get_settings(&db)?;
        assert_eq!(saved.accent_color, "sakura");
        assert!(!saved.reader_show_status_bar);
        assert_eq!(saved.novel_vertical_padding, 12);
        assert_eq!(saved.novel_paragraph_spacing, 12);
    }

    // Reopen from same redb, verify UI still loads cleanly, and reset accent to default
    {
        let mut app = start_isolated(db_path.clone(), None)?;
        app.press("label:设置")?;
        app.wait_for("主题强调色")?;
        app.press("label:默认")?;
    }

    {
        let db = nsh_app_mango::db::open_at(&db_path)?;
        let saved = nsh_app_mango::db::operations::get_settings(&db)?;
        assert_eq!(saved.accent_color, "default");
        assert!(!saved.reader_show_status_bar);
    }

    Ok(())
}

#[test]
fn reader_prev_chapter_at_end_and_scroll_gap_persist() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 02")?;
    app.press("label:Vol 02")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 2")?;

    // Open Quick Settings, toggle Page Gap (scroll_gap), and switch to PageFlip
    app.press("label:阅读器设置")?;
    app.wait_for("图片间隔")?;
    app.press("label:图片间隔")?;
    app.press("翻页")?;
    app.press_key("escape")?;
    app.wait_for_gone("图片间隔", Duration::from_secs(2))?;

    // Turning backward from page 1 of Vol 02 lands at the last page (4 / 4) of Vol 01
    app.press_key("left")?;
    app.wait_for("4 / 4")?;
    assert!(app.screen().shows("Vol 01"));

    drop(app);
    let db = nsh_app_mango::db::open_at(&lib.db_path)?;
    let saved = nsh_app_mango::db::operations::get_settings(&db)?;
    assert!(!saved.manga_scroll_gap);

    Ok(())
}

#[test]
fn novel_reader_prev_chapter_at_end_loads_previous_chapter() -> Result<(), String> {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("mango.redb");
    let root_dir = dir.path().join("novels");
    std::fs::create_dir_all(&root_dir).expect("create novels root");

    let ch1_body = "第一段正文内容用于测试上一章末尾跳转。\n".repeat(40);
    let sample_txt = format!("序章 起始\n{ch1_body}第一章 启程\n第二章开始的正文内容。");
    std::fs::write(root_dir.join("测试小说.txt"), sample_txt).unwrap();

    let root_str = root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(db_path, Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("测试小说")?;
    app.press("label:测试小说")?;
    app.wait_for("第一章 启程")?;
    app.press("label:第一章 启程")?;
    app.wait_for("第二章开始的正文内容。")?;

    // Turning backward from page 1 of chapter 2 opens chapter 1 at its last page
    app.press_key("left")?;
    app.wait_for("序章 起始")?;
    app.wait_for("第一段正文内容用于测试上一章末尾跳转。")?;

    // Verify `usize::MAX` sentinel never leaks into stored offset or `mango.redb`.
    let db_path = dir.path().join("mango.redb");
    drop(app);
    let db = nsh_app_mango::db::open_at(&db_path)?;
    if let Some(last) = nsh_app_mango::db::operations::get_last_read_series(&db)?
        && let Some(prog) = nsh_app_mango::db::operations::get_reading_progress(&db, &last)?
    {
        assert_ne!(prog.page_index, u32::MAX);
    }

    Ok(())
}

#[test]
fn android_compact_shell_top_bar_dock_settings_and_manual_dir() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated_with(
        Os::Android,
        Idiom::Phone,
        390.0,
        844.0,
        lib.db_path.clone(),
        None,
        "书库",
    )?;

    // Floating 3-tab capsule dock is mounted and desktop title-bar version pill is absent
    assert!(app.screen().id("mobile-bottom-dock").is_ok());
    assert!(app.screen().shows("书库"));
    assert!(app.screen().shows("收藏"));
    assert!(app.screen().shows("设置"));
    assert!(!app.screen().shows(concat!("v", env!("CARGO_PKG_VERSION"))));

    // Switch to Settings via floating dock, verify Import Files + collapsed Manual Directory Input + hidden open_directory
    app.press("id:mobile-bottom-dock >> 设置")?;
    app.wait_for("导入文件...")?;
    assert!(app.screen().shows("手动输入路径"));
    assert!(!app.screen().shows("打开目录"));

    // Expand & add temp library via Manual Directory Input
    app.press("手动输入路径")?;
    app.wait_for("id:settings-manual-dir-input")?;
    app.type_text("id:settings-manual-dir-input", &root_str)?;
    app.press("添加路径")?;

    // Switch back to Library and verify scanned series appear
    app.press("id:mobile-bottom-dock >> 书库")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Beta Archive")?;

    // Open collapsible mobile top-bar search input and filter cards
    app.press("label:搜索")?;
    app.wait_for("label:搜索漫画...")?;
    app.type_text("label:搜索漫画...", "Beta")?;
    app.wait_for_gone("Alpha Manga", Duration::from_secs(2))?;
    assert!(app.screen().shows("Beta Archive"));

    app.press("label:清空搜索")?;
    app.wait_for("Alpha Manga")?;

    Ok(())
}

#[test]
fn android_action_sheet_detail_and_hardware_back_stack() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated_with(
        Os::Android,
        Idiom::Phone,
        390.0,
        844.0,
        lib.db_path.clone(),
        Some(root_str),
        "书库",
    )?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    assert!(app.screen().shows("Beta Archive"));

    // Open mobile card Action Sheet via 44pt touch action button
    app.press("id:library-card-action-btn >> nth=0")?;
    app.wait_for("查看详情")?;
    assert!(app.screen().shows("收藏"));
    assert!(app.screen().shows("编辑信息..."));
    assert!(app.screen().shows("更换封面"));
    assert!(app.screen().shows("标记已读"));
    assert!(!app.screen().shows("打开目录"));

    // Back press dismisses Action Sheet first without leaving Library
    app.back()?;
    app.wait_for_gone("查看详情", Duration::from_secs(2))?;
    assert!(app.screen().shows("Alpha Manga"));

    // Re-open Action Sheet and navigate to Series Detail
    app.press("id:library-card-action-btn >> nth=0")?;
    app.wait_for("查看详情")?;
    app.press("查看详情")?;
    app.wait_for("Ch 01")?;
    assert!(!app.screen().shows("打开目录"));

    // Back press pops Detail -> Library
    app.press("id:test-mobile-back")?;
    assert!(LAST_BACK_HANDLED.load(Ordering::SeqCst));
    app.wait_for("Beta Archive")?;

    // Enter Select mode, back press exits Select mode -> stays on Library
    app.press("选择")?;
    app.wait_for("退出选择")?;
    app.press("id:test-mobile-back")?;
    assert!(LAST_BACK_HANDLED.load(Ordering::SeqCst));
    app.wait_for_gone("退出选择", Duration::from_secs(2))?;

    // Navigate to Favorites via floating dock, back press returns to Library
    app.press("id:mobile-bottom-dock >> 收藏")?;
    app.wait_for("暂无收藏漫画")?;
    app.press("id:test-mobile-back")?;
    assert!(LAST_BACK_HANDLED.load(Ordering::SeqCst));
    app.wait_for("Alpha Manga")?;

    // Back press on root Library returns false so Android OS can exit/minimize
    app.press("id:test-mobile-back")?;
    assert!(
        !LAST_BACK_HANDLED.load(Ordering::SeqCst),
        "Root Library back press must return false to Android OS"
    );

    Ok(())
}

#[test]
fn shared_element_x_bidirectional_and_n_i_fallbacks() -> Result<(), String> {
    let lib = create_temp_library();
    // Add extra series so scrolling pushes row 0 offscreen for SourceOffscreen test
    for idx in 1..=14 {
        let extra_ch = lib.root_dir.join(format!("Series {idx:02}")).join("Ch 01");
        std::fs::create_dir_all(&extra_ch).unwrap();
        std::fs::write(extra_ch.join("01.png"), make_valid_png([90, 120, 180])).unwrap();
    }
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated_manual_clock(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Series 14")?;

    // 1. Happy path: bidirectional cover -> detail -> back SharedElement (`X`)
    app.pause_clock()?;
    app.press("label:Alpha Manga")?;
    app.wait_for("id:detail-hero-cover")?;
    app.fast_forward(Duration::from_millis(360))?;
    app.resume_clock()?;
    let enter_tel = store::detail_transition_telemetry();
    assert_eq!(enter_tel.kind, store::DetailTransitionKind::SharedElement);
    assert_eq!(enter_tel.fallback, store::DetailTransitionFallback::None);
    assert!(!enter_tel.in_flight);
    assert!(
        enter_tel
            .shared_key
            .as_deref()
            .is_some_and(|k| k.starts_with("mango:cover:library:"))
    );

    app.press("返回")?;
    app.wait_for_gone("id:detail-hero-cover", Duration::from_secs(2))?;
    let back_tel = store::detail_transition_telemetry();
    assert_eq!(
        back_tel.back_kind,
        store::DetailTransitionKind::SharedElement
    );
    assert_eq!(
        back_tel.back_fallback,
        store::DetailTransitionFallback::None
    );

    // 2. Mid-flight back interruption (<300ms) falls back to `N` with zero ghost layers
    app.pause_clock()?;
    app.press("label:Alpha Manga")?;
    app.fast_forward(Duration::from_millis(100))?;
    assert!(store::detail_transition_telemetry().in_flight);
    app.press_key("escape")?;
    app.fast_forward(Duration::from_millis(450))?;
    app.resume_clock()?;
    app.wait_for_gone("id:detail-hero-cover", Duration::from_secs(2))?;
    let intr_tel = store::detail_transition_telemetry();
    assert_eq!(intr_tel.back_kind, store::DetailTransitionKind::Navigation);
    assert_eq!(
        intr_tel.back_fallback,
        store::DetailTransitionFallback::Interrupted
    );
    assert!(app.screen().shows("Alpha Manga"));

    // 3. Runtime `reduce_motion` -> Instant (`I`), then restoring false re-enables `X`
    app.set_environment("enable reduce motion", |env| {
        env.reduce_motion = true;
    })?;
    app.press("label:Alpha Manga")?;
    app.wait_for("id:detail-hero-cover")?;
    let rm_tel = store::detail_transition_telemetry();
    assert_eq!(rm_tel.kind, store::DetailTransitionKind::Instant);
    assert_eq!(
        rm_tel.fallback,
        store::DetailTransitionFallback::ReducedMotion
    );
    assert_eq!(rm_tel.shared_key, None);
    app.press("返回")?;
    app.wait_for_gone("id:detail-hero-cover", Duration::from_secs(2))?;
    assert_eq!(
        store::detail_transition_telemetry().back_kind,
        store::DetailTransitionKind::Instant
    );
    app.set_environment("disable reduce motion", |env| {
        env.reduce_motion = false;
    })?;

    // 4. Image load failure -> Navigation (`N`)
    app.press("id:test-fail-alpha-cover")?;
    app.press("label:Alpha Manga")?;
    app.wait_for("id:detail-hero-cover")?;
    let img_fail_tel = store::detail_transition_telemetry();
    assert_eq!(img_fail_tel.kind, store::DetailTransitionKind::Navigation);
    assert_eq!(
        img_fail_tel.fallback,
        store::DetailTransitionFallback::ImageFailed
    );
    assert_eq!(img_fail_tel.shared_key, None);
    app.press("返回")?;
    app.wait_for_gone("id:detail-hero-cover", Duration::from_secs(2))?;
    app.press("id:test-clear-alpha-cover")?;

    // 5. Duplicate IDs -> Navigation (`N`) and no duplicate shared key
    app.press("id:test-inject-dup-beta")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive >> nth=0")?;
    app.wait_for("id:detail-hero-cover")?;
    let dup_tel = store::detail_transition_telemetry();
    assert_eq!(dup_tel.kind, store::DetailTransitionKind::Navigation);
    assert_eq!(
        dup_tel.fallback,
        store::DetailTransitionFallback::DuplicateId
    );
    assert_eq!(dup_tel.shared_key, None);
    app.press("返回")?;
    app.wait_for_gone("id:detail-hero-cover", Duration::from_secs(2))?;

    // 6. Offscreen source -> Navigation (`N`)
    app.press("id:test-open-offscreen-alpha")?;
    app.wait_for("id:detail-hero-cover")?;
    let off_tel = store::detail_transition_telemetry();
    assert_eq!(off_tel.kind, store::DetailTransitionKind::Navigation);
    assert_eq!(
        off_tel.fallback,
        store::DetailTransitionFallback::SourceOffscreen
    );
    assert_eq!(off_tel.shared_key, None);

    Ok(())
}

#[test]
fn mochi_reader_image_hooks_chapter_cancel_priority_and_background_trim() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    let s1 = store::reader_hook_stats();
    assert!(s1.chapter_change_count >= 1);
    assert!(s1.prioritize_calls >= 1);
    assert!(!s1.last_prioritized_indices.is_empty());
    assert!(!s1.prefetch_paused);

    // Switch chapter via Chapter Picker: advances ChapterRequestGate epoch & cancels stale chapter work.
    app.press("label:章节目录")?;
    app.wait_for("id:reader-chapter-picker-popup")?;
    app.press("id:reader-chapter-picker-popup >> Vol 02")?;
    app.wait_for("1 / 2")?;

    let s2 = store::reader_hook_stats();
    assert!(s2.chapter_gate_epoch > s1.chapter_gate_epoch);
    assert!(s2.chapter_change_count > s1.chapter_change_count);

    // Background lifecycle pauses prefetch and triggers image cache trim.
    app.set_environment("lifecycle background", |env| {
        env.lifecycle = nsh_core::platform::Lifecycle::Background;
    })?;
    let s3 = store::reader_hook_stats();
    assert!(s3.prefetch_paused);
    assert!(s3.prefetch_pause_events >= 1);
    assert!(s3.background_trims >= 1);

    // Returning to Active lifecycle resumes prefetch cleanly.
    app.set_environment("lifecycle active", |env| {
        env.lifecycle = nsh_core::platform::Lifecycle::Active;
    })?;
    assert!(!store::reader_hook_stats().prefetch_paused);

    Ok(())
}

#[test]
fn desktop_keymap_ime_safety_modal_isolation_reader_actions_and_settings_rebind()
-> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Beta Archive")?;

    // Modal isolation: About dialog blocks underlying Global/Page shortcuts (`ctrl+,` / `ctrl+f`).
    app.press("label:关于 Mango")?;
    app.wait_for("打开发布页 (GitHub Releases)")?;
    app.press_key("ctrl+,")?;
    assert!(app.screen().shows("打开发布页 (GitHub Releases)"));
    assert!(!app.screen().shows("应用内快捷键 (Keymap)"));
    app.press_key("escape")?;
    app.wait_for_gone("打开发布页 (GitHub Releases)", Duration::from_secs(2))?;

    // `ctrl+,` opens Settings -> verify Bento keycap recorder, toggle recording, unbind, & Reset All.
    app.press_key("ctrl+,")?;
    app.wait_for("应用内快捷键 (Keymap)")?;
    assert!(app.screen().shows("Alt"));
    assert!(app.screen().shows("Enter"));

    // Click recorder button for `window.fullscreen` to enter recording prompt, then click again to cancel.
    app.press("id:keymap-row-window.fullscreen >> label:Alt+Enter")?;
    app.wait_for("请按下快捷键，Esc 取消")?;
    app.press("请按下快捷键，Esc 取消")?;
    app.wait_for_gone("请按下快捷键，Esc 取消", Duration::from_secs(2))?;
    assert!(app.screen().shows("应用内快捷键 (Keymap)"));

    // Unbind `window.fullscreen` -> shows `未设置`, then Reset All restores keycaps.
    app.press("id:keymap-row-window.fullscreen >> label:清除快捷键")?;
    app.wait_for("未设置")?;

    // Reset all defaults restores `Alt+Enter`.
    app.press("恢复全部默认")?;
    app.wait_for_gone("未设置", Duration::from_secs(2))?;
    assert!(
        app.screen()
            .matches("id:keymap-row-window.fullscreen >> label:Alt+Enter")?
    );

    // `ctrl+f` from Settings navigates to Library & focuses search input; test IME composition safety (`When::Auto`).
    app.press_key("ctrl+f")?;
    app.wait_for("label:搜索漫画...")?;
    app.compose("label:搜索漫画...", "Be")?;
    app.type_text("label:搜索漫画...", "Beta")?;
    app.wait_for_gone("Alpha Manga", Duration::from_secs(2))?;
    app.press("label:清空搜索")?;
    app.wait_for("Alpha Manga")?;

    // Reader scoped shortcuts (`h` toggle HUD, `n` next page, `p` previous page).
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    app.press("label:阅读器设置")?;
    app.wait_for("翻页")?;
    app.press("翻页")?;
    app.press_key("escape")?;
    app.wait_for_gone("翻页", Duration::from_secs(2))?;

    app.press_key("n")?;
    app.wait_for("2 / 4")?;
    app.press_key("p")?;
    app.wait_for("1 / 4")?;
    app.press_key("h")?;
    app.wait_for_gone("id:reader-hud-top", Duration::from_secs(2))?;
    app.press_key("h")?;
    app.wait_for("id:reader-hud-top")?;

    Ok(())
}

#[test]
fn bulk_batch_bar_and_runtime_reduce_motion_toggle() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Beta Archive")?;

    // Toggle simulated reduce motion at runtime while switching themes and using BatchBar.
    app.press("id:test-sim-reduce-on")?;
    app.press("选择")?;
    app.wait_for("退出选择")?;
    app.press("label:Alpha Manga")?;
    app.wait_for("id:library-batch-bar")?;
    assert!(app.screen().shows("已选择 1 项"));

    app.press("label:深色模式")?;
    app.press("label:Beta Archive")?;
    app.wait_for("已选择 2 项")?;

    app.press("id:test-sim-reduce-off")?;
    app.press("id:library-batch-bar >> 收藏")?;
    app.wait_for_gone("id:library-batch-bar", Duration::from_secs(2))?;
    app.press("收藏 >> nth=0")?;
    app.wait_for("Alpha Manga")?;
    app.wait_for("Beta Archive")?;

    Ok(())
}

#[test]
fn mobile_cols_filter_sheet_settings_about_and_detail_brief_collapse() -> Result<(), String> {
    let lib = create_temp_library();
    let long_summary = "这是一段非常长的作品简介，用于在窄屏移动设备上验证简介默认最多折叠显示三行，并支持点击展开全部简介以及再次收起简介，同时验证长作者名称和长标题在 360dp 屏幕下不会溢出裁切异常。";
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated_with(
        Os::Android,
        Idiom::Phone,
        360.0,
        780.0,
        lib.db_path.clone(),
        Some(root_str),
        "书库",
    )?;

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;

    // Library filter bottom sheet (2/3-col toggle moved into Settings as Small/Large card size)
    assert!(!app.screen().shows("2 列") && !app.screen().shows("3 列"));

    app.press("id:library-filter-drawer-btn")?;
    app.wait_for("筛选与排序")?;
    assert!(app.screen().shows("筛选条件"));
    assert!(app.screen().shows("排序方式"));
    app.press("label:筛选与排序 >> 漫画")?;
    app.wait_for_gone("筛选与排序", Duration::from_secs(2))?;

    // Mobile Settings shows Card Size (Small/Large), Motion Preference, Haptics toggle & About panel
    app.press("id:mobile-bottom-dock >> 设置")?;
    app.wait_for("动效偏好")?;
    let search_bounds = app
        .screen()
        .layout("label:搜索")?
        .expect("mobile top bar search button layout")
        .bounds;
    let reading_card_bounds = app
        .screen()
        .layout("id:settings-reading-card")?
        .expect("settings reading card layout")
        .bounds;
    let gap_below_top_bar =
        reading_card_bounds.origin.y.0 - (search_bounds.origin.y.0 + search_bounds.size.height.0);
    assert!(
        gap_below_top_bar >= 20.0,
        "expected top bar pb(8) + border(1) + settings pt(12) clearance above card, got {gap_below_top_bar}"
    );
    assert!(app.screen().shows("卡片大小"));
    assert!(app.screen().shows("触感震动反馈"));
    assert!(app.screen().shows("Summe-rsnow/Mango"));
    assert!(app.screen().shows("打开发布页 (GitHub Releases)"));
    app.press("小")?;
    app.press("label:触感震动反馈")?;
    app.press("id:accent-chip-system")?;

    // Return to Library -> Detail collapsible summary + long author narrow width (`ISSUE-014`)
    app.press("id:mobile-bottom-dock >> 书库")?;
    app.wait_for("Alpha Manga")?;
    app.press("id:library-card-action-btn >> nth=0")?;
    app.wait_for("编辑信息...")?;
    app.press("编辑信息...")?;
    app.wait_for("保存")?;
    app.clear("label:作者")?;
    app.type_text(
        "label:作者",
        "VeryLongAuthorNameWithoutSpacesThatMustWrapGracefullyOnNarrowPhones",
    )?;
    app.clear("label:简介")?;
    app.type_text("label:简介", long_summary)?;
    app.press("保存")?;
    app.wait_for_gone("保存", Duration::from_secs(2))?;

    app.press("id:library-card-action-btn >> nth=0")?;
    app.wait_for("查看详情")?;
    app.press("查看详情")?;
    app.wait_for("展开简介")?;
    app.press("展开简介")?;
    app.wait_for("收起简介")?;
    app.press("收起简介")?;
    app.wait_for("展开简介")?;

    drop(app);
    let database = nsh_app_mango::db::open_at(&lib.db_path).expect("reopen db");
    let saved = nsh_app_mango::db::operations::get_settings(&database).expect("read settings");
    assert_eq!(saved.accent_color, "system");
    assert_eq!(saved.card_size, bento::responsive::CardSize::Small);
    assert!(saved.haptics_enabled);
    Ok(())
}

#[test]
fn android_tablet_detail_sidebar_clears_status_bar() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let guard = TEST_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    *PENDING_LAUNCH.lock().unwrap() = Some(TestLaunchConfig {
        db_path: lib.db_path.clone(),
        root_dir: Some(root_str),
    });
    let tokens = nsh_base::tokens_of(Some(include_str!("../theme.json"))).expect("tokens");
    let mut cfg = EngineConfig::new(Root::of::<IsolatedMangoApp>().tokens(tokens));
    cfg.viewport = Size::new(Points(1024.0), Points(768.0));
    cfg.environment.os = Os::Android;
    cfg.environment.idiom = Idiom::Pad;
    cfg.environment.safe_area.top = Points(48.0);
    cfg.environment.safe_area.bottom = Points(24.0);
    cfg.environment.safe_area.left = Points(20.0);
    let mut app = Headless::start(cfg).map_err(|e| e.to_string())?;
    app.wait_for("书库")?;
    let mut app = TestApp { app, _guard: guard };

    app.press("id:test-add-root")?;
    app.wait_for("Alpha Manga")?;

    let lib_before = app
        .screen()
        .layout("label:书库")?
        .expect("sidebar Library button layout")
        .bounds;
    assert!(
        lib_before.origin.y.0 >= 60.0,
        "sidebar should clear mobile top bar on Library, got y={}",
        lib_before.origin.y.0
    );

    app.press("Alpha Manga")?;
    app.wait_for("id:detail-screen")?;

    let lib_detail = app
        .screen()
        .layout("label:书库")?
        .expect("sidebar Library button layout on Detail")
        .bounds;
    assert!(
        lib_detail.origin.y.0 >= 60.0,
        "sidebar should clear status bar (48pt) + 12pt padding on Detail, got y={}",
        lib_detail.origin.y.0
    );
    assert!(
        lib_detail.origin.x.0 >= 20.0,
        "sidebar should clear left safe area (20pt) on Detail, got x={}",
        lib_detail.origin.x.0
    );

    app.press("label:返回")?;
    app.wait_for_gone("id:detail-screen", Duration::from_secs(2))?;
    let lib_after = app
        .screen()
        .layout("label:书库")?
        .expect("sidebar Library button layout after back")
        .bounds;
    assert!(
        lib_after.origin.y.0 >= lib_before.origin.y.0 - 0.5,
        "sidebar should sit back below mobile top bar after leaving Detail, before={} after={}",
        lib_before.origin.y.0,
        lib_after.origin.y.0
    );

    Ok(())
}

#[test]
fn removing_root_while_reading_does_not_resurrect_progress() -> Result<(), String> {
    let lib = create_temp_library();
    let root_str = lib.root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(lib.db_path.clone(), Some(root_str))?;

    app.press("id:test-add-root")?;
    app.wait_for("Beta Archive")?;
    app.press("label:Beta Archive")?;
    app.wait_for("Vol 01")?;
    app.press("label:Vol 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 4")?;

    // Advance page so a 500ms debounced save is armed, then remove the active root dir.
    app.press_key("right")?;
    app.press("id:test-remove-first-root")?;
    app.wait_for("尚未配置漫画目录")?;

    // Wait past the 500ms debounce window and confirm nothing resurrected in redb.
    std::thread::sleep(Duration::from_millis(650));
    drop(app);
    let db = nsh_app_mango::db::open_at(&lib.db_path)?;
    assert!(nsh_app_mango::db::operations::get_all_series(&db)?.is_empty());
    assert!(nsh_app_mango::db::operations::get_last_read_series(&db)?.is_none());
    assert!(
        nsh_app_mango::db::operations::list_recent_progress(&db, 10)?.is_empty(),
        "progress for pruned root must never be resurrected"
    );

    Ok(())
}

#[test]
fn double_spread_alignment_and_odd_resume_5page_cbz() -> Result<(), String> {
    let dir = tempfile::tempdir().expect("create tempdir");
    let db_path = dir.path().join("mango.redb");
    let root_dir = dir.path().join("comics");
    let series_dir = root_dir.join("OddSeries");
    std::fs::create_dir_all(&series_dir).unwrap();
    let img = make_valid_png([90, 140, 200]);
    write_cbz(
        &series_dir.join("Ch 01.cbz"),
        &[
            ("01.png", img.clone()),
            ("02.png", img.clone()),
            ("03.png", img.clone()),
            ("04.png", img.clone()),
            ("05.png", img),
        ],
    );
    let root_str = root_dir.to_string_lossy().into_owned();
    let mut app = start_isolated(db_path, Some(root_str))?;
    app.press("id:test-add-root")?;
    app.wait_for("OddSeries")?;
    app.press("label:OddSeries")?;
    app.wait_for("Ch 01")?;
    app.press("label:Ch 01")?;
    app.wait_for_gone("正在扫描...", Duration::from_secs(3))?;
    app.wait_for("1 / 5")?;

    // Jump to page 4 (0-based index 3, odd), switch to PageFlip Double, verify alignment & last page reachability.
    app.press("id:test-verify-odd-double-resume")?;
    app.wait_for("3-4 / 5")?;
    app.press_key("right")?;
    app.wait_for("5 / 5")?;

    Ok(())
}
