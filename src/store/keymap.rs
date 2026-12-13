//! Desktop Keymap registry, `mango.keymap.v1` persistence, and recording state for Mango.

use bento::keymap::{
    actions, DesktopKeymap, KeymapAction, KeymapRebindError, KeymapRegistry, KeymapScope,
    PersistedKeymap,
};
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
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
struct DesktopKeymapSlot(DesktopKeymap);

impl Default for DesktopKeymapSlot {
    fn default() -> Self {
        Self(DesktopKeymap::new(build_mango_keymap_registry()))
    }
}

/// Returns the surface-global [`DesktopKeymap`] controller for Mango.
pub fn desktop_keymap() -> DesktopKeymap {
    global::<DesktopKeymapSlot>().with_untracked(|slot| slot.0)
}

pub(super) fn load_persisted_keymap(db: Option<&Database>) {
    desktop_keymap().reset_all();
    let raw = Storage::get_item(KEYMAP_STORAGE_KEY)
        .or_else(|| db.and_then(operations::get_keymap_json));
    let Some(raw) = raw else {
        return;
    };
    match PersistedKeymap::from_json_str(&raw) {
        Ok(persisted) => desktop_keymap().apply_persisted(&persisted),
        Err(err) => log::warn!("Failed to parse persisted Mango keymap: {err}"),
    }
}

fn persist_keymap() {
    match desktop_keymap().to_persisted().to_json_string() {
        Ok(json) => {
            if let Err(err) = Storage::set_item(KEYMAP_STORAGE_KEY, json.clone()) {
                log::warn!("Failed to persist Mango keymap to Storage: {err}");
            }
            if let Some(db_arc) = current_db() {
                let db_guard = db_arc.lock();
                if let Err(err) = operations::save_keymap_json(&db_guard, &json) {
                    log::warn!("Failed to persist Mango keymap to redb: {err}");
                }
            }
        }
        Err(err) => log::warn!("Failed to serialize Mango keymap: {err}"),
    }
}

/// Returns the active platform-formatted shortcut label for `action_id` (reactively tracked).
pub fn desktop_keymap_label(action_id: &str) -> Option<String> {
    desktop_keymap().display_label(action_id)
}

/// Validates and rebinds `action_id` to `new_shortcut`, persisting overrides under `mango.keymap.v1`.
pub fn rebind_desktop_shortcut(
    action_id: &str,
    new_shortcut: &str,
) -> Result<(), KeymapRebindError> {
    desktop_keymap().rebind(action_id, new_shortcut)?;
    persist_keymap();
    Ok(())
}

/// Unbinds any conflicting overlapping-scope actions, binds `action_id`, and persists.
pub fn replace_desktop_shortcut_conflicts(
    action_id: &str,
    new_shortcut: &str,
) -> Result<Vec<String>, KeymapRebindError> {
    let displaced = desktop_keymap().rebind_replacing_conflicts(action_id, new_shortcut)?;
    persist_keymap();
    Ok(displaced)
}

/// Explicitly unbinds `action_id` and persists.
pub fn unbind_desktop_shortcut(action_id: &str) -> Result<(), KeymapRebindError> {
    desktop_keymap().unbind(action_id)?;
    persist_keymap();
    Ok(())
}

/// Restores `action_id` to its default shortcut and persists.
pub fn reset_desktop_shortcut(action_id: &str) -> Result<(), KeymapRebindError> {
    desktop_keymap().reset_action(action_id)?;
    persist_keymap();
    Ok(())
}

/// Restores all desktop shortcuts to defaults and persists.
pub fn reset_all_desktop_shortcuts() {
    desktop_keymap().reset_all();
    persist_keymap();
    let loc = locale_sig().get_untracked().0;
    notices().notify_info(i18n::t(loc, "NoticeKeymapResetAll"));
}

/// Marks whether a shortcut-recording input is active (suspends bound commands while recording).
pub fn set_keymap_recording(recording: bool) {
    desktop_keymap().set_recording(recording);
}

/// Reactively returns `true` when shortcut recording is active.
pub fn is_keymap_recording() -> bool {
    desktop_keymap().is_recording()
}
