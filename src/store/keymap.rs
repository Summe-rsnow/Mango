//! Desktop Keymap registry, `mango.keymap.v1` persistence, and recording state for Mango.

use bento::keymap::{
    DesktopKeymap, KeymapAction, KeymapRegistry, KeymapScope, KeymapStore, actions,
};
use nsh_core::prelude::*;
use redb::Database;

use crate::db::operations;
use crate::i18n;

use super::notices;
use super::state::{current_db, locale_sig};

pub const KEYMAP_STORAGE_KEY: &str = "mango.keymap.v1";

/// Builds Mango's canonical desktop command registry (`NO F11`, `Alt+Enter` fullscreen,
/// `When::Auto` IME-safe defaults, plus reader-scoped `reader.next_page`,
/// `reader.previous_page`, `reader.toggle_hud`).
pub fn build_mango_keymap_registry() -> KeymapRegistry {
    let mut reg = KeymapRegistry::with_desktop_defaults();
    reg.register_action(KeymapAction::new(
        actions::APP_SETTINGS,
        KeymapScope::Global,
        "打开设置",
        "Open Settings",
        Some("mod+,"),
    ));
    reg.register_action(KeymapAction::new(
        actions::SEARCH_FOCUS,
        KeymapScope::Page("main".to_owned()),
        "聚焦搜索框",
        "Focus Search",
        Some("mod+f"),
    ));
    reg.register_action(KeymapAction::new(
        actions::APP_REFRESH,
        KeymapScope::Global,
        "刷新书库",
        "Refresh Library",
        Some("mod+r"),
    ));
    reg.register_action(KeymapAction::new(
        actions::NAVIGATION_BACK,
        KeymapScope::Global,
        "返回上一页",
        "Navigate Back",
        Some("alt+left"),
    ));
    reg.register_action(KeymapAction::new(
        actions::WINDOW_FULLSCREEN,
        KeymapScope::Global,
        "切换全屏",
        "Toggle Fullscreen",
        Some("alt+enter"),
    ));
    reg.register_action(KeymapAction::new(
        actions::READER_NEXT_PAGE,
        KeymapScope::Page("reader".to_owned()),
        "阅读器下一页",
        "Reader Next Page",
        Some("n"),
    ));
    reg.register_action(KeymapAction::new(
        actions::READER_PREVIOUS_PAGE,
        KeymapScope::Page("reader".to_owned()),
        "阅读器上一页",
        "Reader Previous Page",
        Some("p"),
    ));
    reg.register_action(KeymapAction::new(
        actions::READER_TOGGLE_HUD,
        KeymapScope::Page("reader".to_owned()),
        "切换阅读器控制栏",
        "Toggle Reader HUD",
        Some("h"),
    ));
    reg
}

#[derive(Clone, Copy)]
struct DesktopKeymapSlot(KeymapStore);

impl Default for DesktopKeymapSlot {
    fn default() -> Self {
        Self(KeymapStore::new(
            KEYMAP_STORAGE_KEY,
            build_mango_keymap_registry(),
        ))
    }
}

fn keymap_store() -> KeymapStore {
    global::<DesktopKeymapSlot>().with_untracked(|slot| slot.0)
}

/// Returns the surface-global [`DesktopKeymap`] controller for Mango.
pub fn desktop_keymap() -> DesktopKeymap {
    keymap_store().keymap()
}

fn mirror_to_db(json: Option<String>) {
    if let Some(json) = json
        && let Some(db_arc) = current_db()
    {
        let db_guard = db_arc.lock();
        if let Err(err) = operations::save_keymap_json(&db_guard, &json) {
            log::warn!("Failed to persist Mango keymap to redb: {err}");
        }
    }
}

pub(super) fn load_persisted_keymap(db: Option<&Database>) {
    keymap_store().load_with_fallback(|| db.and_then(operations::get_keymap_json));
}

/// Persists current desktop shortcut overrides to Storage and redb (`mango.keymap.v1`).
pub fn persist_desktop_keymap() {
    mirror_to_db(keymap_store().persist());
}

/// Returns the active platform-formatted shortcut label for `action_id` (reactively tracked).
pub fn desktop_keymap_label(action_id: &str) -> Option<String> {
    keymap_store().display_label(action_id)
}

/// Restores all desktop shortcuts to defaults and persists.
pub fn reset_all_desktop_shortcuts() {
    mirror_to_db(keymap_store().reset_all());
    let loc = locale_sig().get_untracked().0;
    notices().notify_info(i18n::t(loc, "NoticeKeymapResetAll"));
}

/// Marks whether a shortcut-recording input is active (suspends bound commands while recording).
pub fn set_keymap_recording(recording: bool) {
    keymap_store().set_recording(recording);
}

/// Reactively returns `true` when shortcut recording is active.
pub fn is_keymap_recording() -> bool {
    keymap_store().is_recording()
}
