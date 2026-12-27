//! Mobile shell state: floating dock auto-hide, global action sheet, and hardware back stack.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::SyncMutex as Mutex;
use bento::ui::ActionSheetItem;
use nsh_core::prelude::*;

use super::library::{exit_select_mode, select_mode};
use super::state::{
    ConfirmRemoveDirState, DetailMenuSheetOpenState, FilterSheetOpenState,
    MobileActionSheetPayload, MobileActionSheetState, MobileBottomBarVisibleState, Route,
    confirm_remove_dir_sig, detail_menu_sheet_open_sig, filter_sheet_open_sig,
    mobile_action_sheet_sig, mobile_bottom_bar_visible_sig, route_sig,
};
use super::{dismiss_top_overlay, go_back_from_detail, go_back_from_reader, navigate};

static SCROLL_OFFSETS: LazyLock<Mutex<HashMap<String, f32>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static ACTION_SHEET_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn mobile_bottom_bar_visible() -> bool {
    mobile_bottom_bar_visible_sig().get().0
}

pub fn set_mobile_bottom_bar_visible(visible: bool) {
    let sig = mobile_bottom_bar_visible_sig();
    if sig.get_untracked().0 != visible {
        sig.set(MobileBottomBarVisibleState(visible));
    }
}

/// Tracks vertical scroll offset for `key` and auto-hides/reveals the floating mobile dock.
pub fn set_mobile_scroll_offset(key: &str, y: f32) {
    let clamped = y.max(0.0);
    let prev = {
        let mut map = SCROLL_OFFSETS.lock();
        map.insert(key.to_owned(), clamped)
    };
    if clamped <= 16.0 {
        set_mobile_bottom_bar_visible(true);
    } else if let Some(prev_y) = prev {
        if clamped > prev_y + 12.0 {
            set_mobile_bottom_bar_visible(false);
        } else if clamped + 10.0 < prev_y {
            set_mobile_bottom_bar_visible(true);
        }
    }
}

pub fn active_action_sheet() -> Option<MobileActionSheetPayload> {
    mobile_action_sheet_sig().get().0
}

pub fn open_action_sheet(
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    items: impl Fn() -> Vec<ActionSheetItem> + 'static,
) {
    let id = ACTION_SHEET_SEQ.fetch_add(1, Ordering::Relaxed);
    mobile_action_sheet_sig().set(MobileActionSheetState(Some(MobileActionSheetPayload {
        id,
        title: title.into(),
        subtitle,
        items: Rc::new(items),
    })));
}

pub fn close_action_sheet() -> bool {
    let sig = mobile_action_sheet_sig();
    if sig.get_untracked().0.is_some() {
        sig.set(MobileActionSheetState(None));
        true
    } else {
        false
    }
}

pub fn filter_sheet_open() -> bool {
    filter_sheet_open_sig().get().0
}

pub fn set_filter_sheet_open(open: bool) {
    filter_sheet_open_sig().set(FilterSheetOpenState(open));
}

pub fn detail_menu_sheet_open() -> bool {
    detail_menu_sheet_open_sig().get().0
}

pub fn set_detail_menu_sheet_open(open: bool) {
    detail_menu_sheet_open_sig().set(DetailMenuSheetOpenState(open));
}

/// Handles Android hardware/gesture back press following Mango's navigation stack:
/// `confirm_remove_dir -> active_action_sheet -> filter_sheet -> detail_menu_sheet -> overlays -> select mode -> reader -> detail -> Library`.
///
/// Returns `true` if handled inside Mango, or `false` when already on the root
/// [`Route::Library`] screen so the OS can exit/minimize the app.
pub fn handle_mobile_back() -> bool {
    if confirm_remove_dir_sig().get_untracked().0.is_some() {
        confirm_remove_dir_sig().set(ConfirmRemoveDirState(None));
        return true;
    }
    if close_action_sheet() {
        return true;
    }
    if filter_sheet_open_sig().get_untracked().0 {
        filter_sheet_open_sig().set(FilterSheetOpenState(false));
        return true;
    }
    if detail_menu_sheet_open_sig().get_untracked().0 {
        detail_menu_sheet_open_sig().set(DetailMenuSheetOpenState(false));
        return true;
    }
    if dismiss_top_overlay() {
        return true;
    }
    if select_mode() {
        exit_select_mode();
        return true;
    }
    match route_sig().get_untracked().0 {
        Route::Reader { .. } | Route::NovelReader { .. } => {
            go_back_from_reader();
            true
        }
        Route::Detail(_) => {
            go_back_from_detail();
            true
        }
        Route::Favorites | Route::Settings => {
            navigate(Route::Library);
            true
        }
        Route::Library => false,
    }
}
