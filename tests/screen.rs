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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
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
    };
    if bento::shell::is_mobile_platform() {
        content().into_element()
    } else {
        bento::shell::desktop_window("Mango", 900.0, 600.0, 48.0, content).into_element()
    }
}

fn start_isolated(db_path: PathBuf, root_dir: Option<String>) -> Result<Headless, String> {
    start_isolated_with(Os::Windows, Idiom::Desktop, 1040.0, 680.0, db_path, root_dir, "Mango")
}

fn start_isolated_with(
    os: Os,
    idiom: Idiom,
    width: f32,
    height: f32,
    db_path: PathBuf,
    root_dir: Option<String>,
    wait_label: &str,
) -> Result<Headless, String> {
    let _guard = TEST_INIT_LOCK.lock().map_err(|e| e.to_string())?;
    *PENDING_LAUNCH.lock().map_err(|e| e.to_string())? = Some(TestLaunchConfig { db_path, root_dir });
    LAST_BACK_HANDLED.store(false, Ordering::SeqCst);

    let tokens = nsh_base::tokens_of(Some(include_str!("../theme.json")))
        .map_err(|e| e.to_string())?;
    let mut cfg = EngineConfig::new(Root::of::<IsolatedMangoApp>().tokens(tokens));
    cfg.viewport = Size::new(Points(width), Points(height));
    cfg.environment.os = os;
    cfg.environment.idiom = idiom;
    let mut app = Headless::start(cfg).map_err(|e| e.to_string())?;
    app.wait_for(wait_label)?;
    Ok(app)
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
        for _ in 0..width {
            raw.extend_from_slice(&rgb);
        }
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
    app.wait_for("版本更新")?;
    assert!(app.screen().shows("Summe-rsnow/Mango"));
    assert!(app.screen().shows(concat!("v", env!("CARGO_PKG_VERSION"))));
    app.press("关闭")?;
    app.wait_for_gone("版本更新", Duration::from_secs(2))?;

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
    app.press("label:Dark")?;
    app.press("label:Light")?;
    app.press("label:System")?;
    app.press("label:About")?;
    app.wait_for("Updates")?;
    assert!(app.screen().shows("Lightweight, high-performance native local comic reader"));
    assert!(app.screen().shows("Version"));
    assert!(app.screen().shows("License"));
    assert!(app.screen().shows("Repository"));
    assert!(app.screen().shows("Check for updates"));
    assert!(app.screen().shows("Open GitHub Releases"));
    assert!(!app.screen().shows("版本更新"));
    assert!(!app.screen().shows("轻量高性能原生本地漫画与小说阅读器"));
    app.press("Close")?;
    app.wait_for_gone("Updates", Duration::from_secs(2))?;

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
    app.wait_for("版本更新")?;
    assert!(app.screen().shows("轻量高性能原生本地漫画与小说阅读器"));
    app.press("关闭")?;
    app.wait_for_gone("版本更新", Duration::from_secs(2))?;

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

    // Navigate to Series Detail for Alpha Manga, edit metadata & tags, and save
    app.press("label:Alpha Manga")?;
    app.wait_for("编辑")?;
    assert!(app.screen().shows("Ch 01"));
    assert!(app.screen().shows("Ch 02"));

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
    app.wait_for("继续阅读: Vol 01 · 第 3 / 4 页")?;

    app.press("返回")?;
    app.wait_for("继续阅读 · Beta Archive")?;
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

    // Navigate to Settings and remove the configured root directory
    app.press("label:设置")?;
    app.wait_for("移除")?;
    app.press("移除")?;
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

    let sample_txt = "序章 起始\n这是序章的正文内容，用于测试小说章节列表。\n第一章 启程\n踏上新的旅途。";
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

    // Switch to Settings via floating dock, verify Import Files + Manual Directory Input + hidden open_directory
    app.press("id:mobile-bottom-dock >> 设置")?;
    app.wait_for("导入文件...")?;
    assert!(app.screen().id("settings-manual-dir-input").is_ok());
    assert!(app.screen().shows("添加路径"));
    assert!(!app.screen().shows("打开目录"));

    // Add temp library via Manual Directory Input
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
    app.press("id:test-mobile-back")?;
    assert!(LAST_BACK_HANDLED.load(Ordering::SeqCst));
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
