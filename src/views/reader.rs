//! Thin Mango host adapter wiring local comic store state into [`mochi::manga_reader_screen`].

use std::rc::Rc;

use mochi::{MangaReaderHost, ReaderChapterInfo};
use nsh_core::element::desktop::WindowRef;
use nsh_core::prelude::IntoElement;

use crate::store::{self, Route};

/// Full-bleed immersive comic reader backed by [`mochi`].
pub fn reader_screen(win: WindowRef) -> impl IntoElement {
    let host = MangaReaderHost {
        is_active: Rc::new(|| matches!(store::route(), Route::Reader { .. })),
        loading: Rc::new(store::reader_loading),
        // Mango does not yet maintain a dedicated manga-reader error signal (only novel_error).
        error: None,
        images: Rc::new(store::reader_images),
        image_src: Rc::new(store::reader_image_src),
        request_image: Rc::new(store::request_reader_image),
        page: Rc::new(store::reader_page),
        set_page: Rc::new(store::reader_set_page),
        prev_page: Rc::new(store::reader_prev_page),
        next_page: Rc::new(store::reader_next_page),
        mode: Rc::new(store::reader_mode),
        set_mode: Rc::new(store::reader_set_mode),
        layout: Rc::new(store::reader_layout),
        set_layout: Rc::new(store::reader_set_layout),
        fit_mode: Rc::new(store::reader_fit_mode),
        set_fit_mode: Rc::new(store::reader_set_fit_mode),
        rtl: Rc::new(store::reader_rtl),
        set_rtl: Rc::new(store::set_rtl),
        chapters: Rc::new(|| {
            store::reader_chapters()
                .into_iter()
                .map(|c| ReaderChapterInfo {
                    id: c.path,
                    name: c.name,
                    page_count: Some(c.image_count),
                })
                .collect()
        }),
        chapter_index: Rc::new(store::reader_chapter_index),
        current_chapter_name: Rc::new(store::reader_current_chapter_name),
        has_prev_chapter: Rc::new(store::reader_has_prev_chapter),
        has_next_chapter: Rc::new(store::reader_has_next_chapter),
        prev_chapter: Rc::new(store::reader_prev_chapter),
        prev_chapter_at_end: Some(Rc::new(store::reader_prev_chapter_at_end)),
        next_chapter: Rc::new(store::reader_next_chapter),
        go_to_chapter: Rc::new(store::reader_go_to_chapter),
        hud_visible: Rc::new(store::reader_hud_visible),
        toggle_hud: Rc::new(store::toggle_reader_hud),
        chapter_picker_open: Rc::new(store::reader_chapter_picker_open),
        set_chapter_picker_open: Rc::new(store::set_reader_chapter_picker_open),
        quick_settings_open: Rc::new(store::reader_quick_settings_open),
        set_quick_settings_open: Rc::new(store::set_reader_quick_settings_open),
        close_popovers: Rc::new(store::close_reader_popovers),
        go_back: Rc::new(store::go_back_from_reader),
        show_status_bar: Rc::new(store::reader_show_status_bar),
        set_show_status_bar: Rc::new(store::set_reader_show_status_bar),
        scroll_gap: Rc::new(store::manga_scroll_gap),
        set_scroll_gap: Rc::new(store::set_manga_scroll_gap),
        save_image: Some(Rc::new(store::save_reader_page_image)),
    };
    mochi::manga_reader_screen_with_hooks(win, host, store::reader_image_hooks())
}
