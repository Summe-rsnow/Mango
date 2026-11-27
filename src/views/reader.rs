//! Immersive distraction-free comic reader (`Scroll` & `PageFlip` modes,
//! single/double spread with RTL support, zoom & drag pan, floating HUD,
//! Chapter Picker & Quick Settings popovers, and scoped keyboard shortcuts).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{
    color, focus_ring, hint_tooltip, icons, radius, segmented_text_group, segmented_text_item,
    styled_popover, toggle_switch, MOTION_FAST_MS,
};
use nsh_base::{button, theme, PopoverEvent};
use nsh_core::element::desktop::{title_bar, WindowRef};
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::db::models::{FitMode, PageLayout, ReadingMode};
use crate::i18n;
use crate::store::{self, Route};

fn tr(key: &'static str) -> SharedString {
    SharedString::from(i18n::t(store::locale(), key))
}

fn reader_svg_icon(
    markup: &'static str,
    size_pt: f32,
    color_fn: impl Fn() -> AdaptiveColor + 'static,
) -> impl IntoElement {
    svg(ImageSrc::svg_markup(markup))
        .size(px(size_pt))
        .text_color(color_fn)
}

fn reader_icon_button<M, L, T>(
    markup: &'static str,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    disabled: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let tip = move || -> SharedString { tooltip_label().into() };
    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(hint_tooltip(tip))
        .child(
            button()
                .on_press(on_press)
                .disabled(disabled)
                .accessibility_label(a11y_label)
                .w(px(32.0))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(radius)
                .transition_transform()
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
                .focus_visible(focus_ring)
                .disabled_style(|s| s.opacity(0.35))
                .hover(|s| s.bg(move || color("reader-overlay-border")))
                .child(reader_svg_icon(markup, 16.0, move || {
                    color("reader-overlay-foreground")
                })),
        )
}

fn reader_icon_button_reactive_icon<M, L, T>(
    markup: impl Fn() -> &'static str + 'static,
    a11y_label: impl nsh_core::element::IntoProp<Option<SharedString>, M>,
    tooltip_label: L,
    on_press: impl Fn() + 'static,
) -> impl IntoElement
where
    L: Fn() -> T + 'static,
    T: Into<SharedString>,
{
    let tip = move || -> SharedString { tooltip_label().into() };
    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(hint_tooltip(tip))
        .child(
            button()
                .on_press(on_press)
                .accessibility_label(a11y_label)
                .w(px(32.0))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(radius)
                .transition_transform()
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
                .focus_visible(focus_ring)
                .hover(|s| s.bg(move || color("reader-overlay-border")))
                .child(
                    svg(move || ImageSrc::svg_markup(markup()))
                        .size(px(16.0))
                        .text_color(move || color("reader-overlay-foreground")),
                ),
        )
}

fn page_image_src_or_request(index: usize) -> ImageSrc {
    if let Some(src) = store::reader_image_src(index) {
        return src;
    }
    untracked(|| {
        if let Some(path) = store::reader_images().get(index) {
            store::request_image(path);
        }
    });
    ImageSrc::from("")
}

fn fit_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Width => px((vw * zoom).max(160.0)).into(),
        FitMode::Best => px((vw.min(980.0) * zoom).max(160.0)).into(),
        FitMode::Height | FitMode::Actual => Length::Auto,
    }
}

fn fit_height_for_scroll(fit: FitMode, vh: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vh * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

fn fit_max_width_for_scroll(fit: FitMode, vw: f32, zoom: f32) -> Length {
    match fit {
        FitMode::Height => px((vw * zoom).max(160.0)).into(),
        FitMode::Width | FitMode::Best | FitMode::Actual => Length::Auto,
    }
}

fn scroll_reader_view(
    viewport: Signal<(f32, f32)>,
    scroll_list_ref: ElementRef,
    scroll_offset_y: Stored<f32>,
) -> impl IntoElement {
    let initial_idx = untracked(store::reader_page);

    virtual_list(store::reader_image_count, move |at| {
        let idx_loaded = move || store::reader_image_src(at.index()).is_some();
        view()
            .w_full()
            .items_center()
            .justify_center()
            .py_1()
            .on_press(store::toggle_reader_hud)
            .child(
                view()
                    .relative()
                    .items_center()
                    .justify_center()
                    .min_h(move || {
                        if idx_loaded() {
                            Length::Auto
                        } else {
                            px(420.0).into()
                        }
                    })
                    .child(when(
                        move || !idx_loaded(),
                        || {
                            view()
                                .w(px(320.0))
                                .h(px(420.0))
                                .rounded(radius)
                                .border_1()
                                .border_color(move || color("reader-overlay-border"))
                                .bg(move || color("reader-overlay"))
                                .items_center()
                                .justify_center()
                                .child(reader_svg_icon(icons::IMAGE, 28.0, move || {
                                    color("reader-overlay-muted")
                                }))
                        },
                    ))
                    .child(
                        image(move || page_image_src_or_request(at.index()))
                            .object_fit(move || match store::reader_fit_mode() {
                                FitMode::Actual => ResizeMode::Center,
                                _ => ResizeMode::Contain,
                            })
                            .w(move || {
                                fit_width_for_scroll(
                                    store::reader_fit_mode(),
                                    viewport.get().0,
                                    store::reader_zoom(),
                                )
                            })
                            .h(move || {
                                fit_height_for_scroll(
                                    store::reader_fit_mode(),
                                    viewport.get().1,
                                    store::reader_zoom(),
                                )
                            })
                            .max_w(move || {
                                fit_max_width_for_scroll(
                                    store::reader_fit_mode(),
                                    viewport.get().0,
                                    store::reader_zoom(),
                                )
                            }),
                    ),
            )
    })
    .keys(store::reader_images)
    .estimated_item_size(px(720.0))
    .initial_scroll_index(initial_idx)
    .viewability(Viewability {
        view_area_coverage_threshold: None,
        item_visible_threshold: Some(percentage(0.25)),
    })
    .on_viewable_items_change(move |items: &ViewableItems| {
        if let Some((first, last)) = items.viewable {
            store::reader_set_page(first);
            untracked(|| {
                let imgs = store::reader_images();
                let end = (last + 4).min(imgs.len().saturating_sub(1));
                for path in imgs.iter().take(end + 1).skip(first) {
                    store::request_image(path);
                }
            });
        }
    })
    .on_scroll(move |e: &ScrollEvent| {
        scroll_offset_y.replace(e.offset.y.0);
    })
    .element_ref(&scroll_list_ref)
    .flex_1()
    .w_full()
}

fn single_page_view(
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Copy + 'static,
) -> impl IntoElement {
    image(move || page_image_src_or_request(index_fn()))
        .object_fit(move || match store::reader_fit_mode() {
            FitMode::Actual => ResizeMode::Center,
            _ => ResizeMode::Contain,
        })
        .w(move || match store::reader_fit_mode() {
            FitMode::Width | FitMode::Best => px(viewport.get().0.max(160.0)).into(),
            FitMode::Height | FitMode::Actual => Length::Auto,
        })
        .h(move || match store::reader_fit_mode() {
            FitMode::Height | FitMode::Best => px(viewport.get().1.max(160.0)).into(),
            FitMode::Width | FitMode::Actual => Length::Auto,
        })
}

fn spread_slot_view(
    viewport: Signal<(f32, f32)>,
    index_fn: impl Fn() -> usize + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .child(when(
            move || index_fn() < store::reader_image_count(),
            move || {
                image(move || page_image_src_or_request(index_fn()))
                    .object_fit(move || match store::reader_fit_mode() {
                        FitMode::Actual => ResizeMode::Center,
                        _ => ResizeMode::Contain,
                    })
                    .w(move || match store::reader_fit_mode() {
                        FitMode::Width | FitMode::Best => {
                            px(((viewport.get().0 - 24.0) * 0.5).max(120.0)).into()
                        }
                        FitMode::Height | FitMode::Actual => Length::Auto,
                    })
                    .h(move || match store::reader_fit_mode() {
                        FitMode::Height | FitMode::Best => {
                            px((viewport.get().1 - 16.0).max(120.0)).into()
                        }
                        FitMode::Width | FitMode::Actual => Length::Auto,
                    })
            },
        ))
}

fn pageflip_reader_view(viewport: Signal<(f32, f32)>) -> impl IntoElement {
    let drag_last: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let drag_moved: Rc<Cell<bool>> = Rc::new(Cell::new(false));

    let dl_down = Rc::clone(&drag_last);
    let dm_down = Rc::clone(&drag_moved);
    let dl_move = Rc::clone(&drag_last);
    let dm_move = Rc::clone(&drag_moved);
    let dl_up = Rc::clone(&drag_last);
    let dl_press_up = Rc::clone(&drag_last);

    let dm_left = Rc::clone(&drag_moved);
    let dm_center = Rc::clone(&drag_moved);
    let dm_right = Rc::clone(&drag_moved);

    view()
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .on_press_down(move |e: &PressEvent| {
            if store::reader_zoom() > 1.0 {
                dl_down.set(Some((e.page_position.x.0, e.page_position.y.0)));
                dm_down.set(false);
            }
        })
        .on_mouse_move(move |e: &MouseEvent| {
            if e.pressed_button == Some(MouseButton::Left) && store::reader_zoom() > 1.0 {
                let x = e.page_position.x.0;
                let y = e.page_position.y.0;
                if let Some((lx, ly)) = dl_move.get() {
                    let dx = x - lx;
                    let dy = y - ly;
                    if dx.abs() > 2.0 || dy.abs() > 2.0 {
                        dm_move.set(true);
                    }
                    if dx.abs() > 0.0 || dy.abs() > 0.0 {
                        dl_move.set(Some((x, y)));
                        store::reader_pan_by(dx, dy);
                    }
                } else {
                    dl_move.set(Some((x, y)));
                }
            }
        })
        .on_mouse_up(move |_: &MouseEvent| {
            dl_up.set(None);
        })
        .on_press_up(move || {
            dl_press_up.set(None);
        })
        .child(
            view()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .scale(store::reader_zoom)
                .translate_x(move || px(store::reader_pan().0))
                .translate_y(move || px(store::reader_pan().1))
                .child(
                    when(store::reader_is_double, move || {
                        let left_idx = move || {
                            let p = store::reader_page();
                            if store::reader_rtl() {
                                p + 1
                            } else {
                                p
                            }
                        };
                        let right_idx = move || {
                            let p = store::reader_page();
                            if store::reader_rtl() {
                                p
                            } else {
                                p + 1
                            }
                        };
                        view()
                            .w_full()
                            .h_full()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .px_2()
                            .child(spread_slot_view(viewport, left_idx))
                            .child(spread_slot_view(viewport, right_idx))
                    })
                    .otherwise(move || {
                        view()
                            .w_full()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .child(single_page_view(viewport, store::reader_page))
                    }),
                ),
        )
        .child(
            view()
                .absolute()
                .inset_0()
                .flex_row()
                .child(
                    view()
                        .w(relative(0.25))
                        .h_full()
                        .on_press(move || {
                            if !dm_left.replace(false) {
                                store::reader_prev_page();
                            }
                        }),
                )
                .child(
                    view()
                        .w(relative(0.50))
                        .h_full()
                        .on_press(move || {
                            if !dm_center.replace(false) {
                                store::toggle_reader_hud();
                            }
                        }),
                )
                .child(
                    view()
                        .w(relative(0.25))
                        .h_full()
                        .on_press(move || {
                            if !dm_right.replace(false) {
                                store::reader_next_page();
                            }
                        }),
                ),
        )
}

fn chapter_picker_popover() -> impl IntoElement {
    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderChapters")))
        .h(px(30.0))
        .max_w(px(320.0))
        .px_3()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(radius)
        .border_1()
        .border_color(move || color("reader-overlay-border"))
        .hover(|s| s.bg(move || color("reader-overlay-border")))
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .focus_visible(focus_ring)
        .child(
            text(store::reader_current_chapter_name)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(1)
                .text_color(move || color("reader-overlay-foreground")),
        )
        .child(reader_svg_icon(icons::CHEVRON_DOWN, 13.0, move || {
            color("reader-overlay-muted")
        }));

    view().window_drag(false).child(
        styled_popover()
            .open(move || Some(store::reader_chapter_picker_open()))
            .on_open_change(|e: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = e {
                    store::set_reader_chapter_picker_open(*open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::Center)
            .popup_style(|s| {
                s.w(px(280.0))
                    .p_2()
                    .rounded(radius)
                    .border_1()
                    .border_color(move || color("reader-overlay-border"))
                    .bg(move || color("reader-overlay"))
                    .shadow_lg()
            })
            .trigger(trigger)
            .child(
                view()
                    .gap_2()
                    .child(
                        text(move || tr("ReaderChapters"))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .px_1()
                            .text_color(move || color("reader-overlay-muted")),
                    )
                    .child(
                        scroll()
                            .max_h(px(320.0))
                            .child(
                                view().gap_1().child(each(
                                    store::reader_chapters,
                                    |c| c.path.clone(),
                                    move |ch, idx| {
                                        let is_active =
                                            move || idx.get() == store::reader_chapter_index();
                                        button()
                                            .on_press(move || {
                                                store::reader_go_to_chapter(idx.get_untracked());
                                            })
                                            .selected(is_active)
                                            .accessibility_label(move || {
                                                Some(SharedString::from(ch.get().name))
                                            })
                                            .w_full()
                                            .min_h(px(32.0))
                                            .px_2p5()
                                            .py_1p5()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .rounded(px(6.0))
                                            .style_when(is_active, |s| s.bg(move || theme().primary))
                                            .hover(move |s| {
                                                s.bg(move || {
                                                    if is_active() {
                                                        theme().primary
                                                    } else {
                                                        color("reader-overlay-border")
                                                    }
                                                })
                                            })
                                            .focus_visible(focus_ring)
                                            .child(
                                                text(move || ch.get().name)
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .number_of_lines(1)
                                                    .text_xs()
                                                    .text_color(move || {
                                                        if is_active() {
                                                            theme().primary_foreground
                                                        } else {
                                                            color("reader-overlay-foreground")
                                                        }
                                                    }),
                                            )
                                            .child(
                                                text(move || {
                                                    i18n::pages_count(
                                                        store::locale(),
                                                        ch.get().image_count,
                                                    )
                                                })
                                                .text_xs()
                                                .tabular_nums()
                                                .text_color(move || {
                                                    if is_active() {
                                                        theme().primary_foreground
                                                    } else {
                                                        color("reader-overlay-muted")
                                                    }
                                                }),
                                            )
                                    },
                                )),
                            ),
                    ),
            ),
    )
}

fn quick_settings_row(label_key: &'static str, control: impl IntoElement) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(move || tr(label_key))
                .text_xs()
                .text_color(move || color("reader-overlay-muted")),
        )
        .child(control)
}

fn quick_settings_popover() -> impl IntoElement {
    let trigger = button()
        .accessibility_label(move || Some(tr("ReaderSettings")))
        .w(px(32.0))
        .h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(radius)
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
        .focus_visible(focus_ring)
        .hover(|s| s.bg(move || color("reader-overlay-border")))
        .child(reader_svg_icon(icons::SLIDERS, 16.0, move || {
            color("reader-overlay-foreground")
        }));

    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(hint_tooltip(move || tr("ReaderSettings")))
        .child(
            styled_popover()
                .open(move || Some(store::reader_quick_settings_open()))
                .on_open_change(|e: &PopoverEvent| {
                    if let PopoverEvent::OpenChange(open, _) = e {
                        store::set_reader_quick_settings_open(*open);
                    }
                })
                .placement(Placement::Bottom)
                .align(Align::End)
                .popup_style(|s| {
                    s.w(px(312.0))
                        .p_3()
                        .rounded(radius)
                        .border_1()
                        .border_color(move || color("reader-overlay-border"))
                        .bg(move || color("reader-overlay"))
                        .shadow_lg()
                })
                .trigger(trigger)
                .child(
                    view()
                        .gap_3()
                        .child(
                            text(move || tr("ReaderSettings"))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || color("reader-overlay-foreground")),
                        )
                        .child(quick_settings_row(
                            "SettingsReadingMode",
                            segmented_text_group()
                                .child(segmented_text_item(
                                    move || store::reader_mode() == ReadingMode::Scroll,
                                    move || tr("ReaderScroll"),
                                    move || store::reader_set_mode(ReadingMode::Scroll),
                                ))
                                .child(segmented_text_item(
                                    move || store::reader_mode() == ReadingMode::PageFlip,
                                    move || tr("ReaderPageFlip"),
                                    move || store::reader_set_mode(ReadingMode::PageFlip),
                                )),
                        ))
                        .child(when(
                            move || store::reader_mode() == ReadingMode::PageFlip,
                            move || {
                                quick_settings_row(
                                    "SettingsLayout",
                                    segmented_text_group()
                                        .child(segmented_text_item(
                                            move || store::reader_layout() == PageLayout::Single,
                                            move || tr("SettingsLayoutSingle"),
                                            move || store::reader_set_layout(PageLayout::Single),
                                        ))
                                        .child(segmented_text_item(
                                            move || store::reader_layout() == PageLayout::Double,
                                            move || tr("SettingsLayoutDouble"),
                                            move || store::reader_set_layout(PageLayout::Double),
                                        )),
                                )
                            },
                        ))
                        .child(quick_settings_row(
                            "ReaderFit",
                            segmented_text_group()
                                .child(segmented_text_item(
                                    move || store::reader_fit_mode() == FitMode::Width,
                                    move || tr("FitModeWidth"),
                                    move || store::reader_set_fit_mode(FitMode::Width),
                                ))
                                .child(segmented_text_item(
                                    move || store::reader_fit_mode() == FitMode::Height,
                                    move || tr("FitModeHeight"),
                                    move || store::reader_set_fit_mode(FitMode::Height),
                                ))
                                .child(segmented_text_item(
                                    move || store::reader_fit_mode() == FitMode::Best,
                                    move || tr("FitModeBest"),
                                    move || store::reader_set_fit_mode(FitMode::Best),
                                ))
                                .child(segmented_text_item(
                                    move || store::reader_fit_mode() == FitMode::Actual,
                                    move || tr("FitModeActual"),
                                    move || store::reader_set_fit_mode(FitMode::Actual),
                                )),
                        ))
                        .child(quick_settings_row(
                            "ReaderRTL",
                            toggle_switch(store::reader_rtl, "RTL", None, store::set_rtl),
                        ))
                        .child(quick_settings_row(
                            "ReaderResetZoom",
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(reader_icon_button(
                                    icons::ZOOM_OUT,
                                    move || Some(tr("ReaderZoomOut")),
                                    move || tr("ReaderZoomOut"),
                                    || false,
                                    move || store::reader_zoom_by(-0.25),
                                ))
                                .child(
                                    button()
                                        .on_press(store::reader_reset_zoom)
                                        .accessibility_label(move || Some(tr("ReaderResetZoom")))
                                        .h(px(28.0))
                                        .px_2p5()
                                        .items_center()
                                        .justify_center()
                                        .rounded(radius)
                                        .border_1()
                                        .border_color(move || color("reader-overlay-border"))
                                        .hover(|s| s.bg(move || color("reader-overlay-border")))
                                        .transition_transform()
                                        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                                        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
                                        .focus_visible(focus_ring)
                                        .child(
                                            text(move || {
                                                let pct =
                                                    (store::reader_zoom() * 100.0).round() as u32;
                                                format!("{pct}%")
                                            })
                                            .text_xs()
                                            .tabular_nums()
                                            .text_color(move || color("reader-overlay-foreground")),
                                        ),
                                )
                                .child(reader_icon_button(
                                    icons::ZOOM_IN,
                                    move || Some(tr("ReaderZoomIn")),
                                    move || tr("ReaderZoomIn"),
                                    || false,
                                    move || store::reader_zoom_by(0.25),
                                )),
                        )),
                ),
        )
}

fn hud_top_bar(win: WindowRef) -> impl IntoElement {
    let win_back = win.clone();
    let win_fs = win.clone();
    let win_fs_icon = win.clone();
    let win_fs_label = win.clone();
    let win_fs_tip = win.clone();

    let bar = view()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .z_index(20)
        .h(move || px(title_bar().top.0.max(48.0)))
        .pl(move || px(title_bar().left.0 + 12.0))
        .pr(move || px(title_bar().right.0 + 12.0))
        .flex_row()
        .items_center()
        .gap_2()
        .bg(move || color("reader-overlay"))
        .border_b_1()
        .border_color(move || color("reader-overlay-border"))
        .child(reader_icon_button(
            icons::ARROW_LEFT,
            move || Some(tr("ReaderBack")),
            move || tr("ReaderBackToolTip"),
            || false,
            move || {
                if untracked(|| is_window_fullscreen(&win_back)) {
                    set_window_fullscreen(&win_back, false);
                }
                store::go_back_from_reader();
            },
        ))
        .child(
            view()
                .window_drag(true)
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_1p5()
                .child(reader_icon_button(
                    icons::CHEVRONS_LEFT,
                    move || Some(tr("ReaderPrevChapter")),
                    move || tr("ReaderPrevChapter"),
                    || !store::reader_has_prev_chapter(),
                    store::reader_prev_chapter,
                ))
                .child(
                    when(
                        move || store::reader_chapters().len() > 1,
                        chapter_picker_popover,
                    )
                    .otherwise(move || {
                        view().px_2().child(
                            text(store::reader_current_chapter_name)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .number_of_lines(1)
                                .text_color(move || color("reader-overlay-foreground")),
                        )
                    }),
                )
                .child(reader_icon_button(
                    icons::CHEVRONS_RIGHT,
                    move || Some(tr("ReaderNextChapter")),
                    move || tr("ReaderNextChapter"),
                    || !store::reader_has_next_chapter(),
                    store::reader_next_chapter,
                )),
        )
        .child(
            view()
                .window_drag(false)
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(quick_settings_popover())
                .child(reader_icon_button_reactive_icon(
                    move || {
                        if is_window_fullscreen(&win_fs_icon) {
                            icons::MINIMIZE
                        } else {
                            icons::MAXIMIZE
                        }
                    },
                    move || {
                        Some(if is_window_fullscreen(&win_fs_label) {
                            tr("ReaderExitFullscreen")
                        } else {
                            tr("ReaderFullscreen")
                        })
                    },
                    move || {
                        if is_window_fullscreen(&win_fs_tip) {
                            tr("ReaderExitFullscreen")
                        } else {
                            tr("ReaderFullscreenToolTip")
                        }
                    },
                    move || toggle_window_fullscreen(&win_fs),
                )),
        );

    if reduce_motion() {
        bar
    } else {
        let enter = motion().entering(MotionPreset::FadeInDown);
        bar.bind_motion(&enter)
    }
}

fn hud_bottom_pill(scroll_list_ref: ElementRef) -> impl IntoElement {
    let list_prev = scroll_list_ref.clone();
    let list_next = scroll_list_ref;

    let pill = view()
        .pointer_events(PointerEvents::Auto)
        .flex_row()
        .items_center()
        .gap_2()
        .px_2p5()
        .py_1()
        .rounded_full()
        .border_1()
        .border_color(move || color("reader-overlay-border"))
        .bg(move || color("reader-overlay"))
        .shadow_lg()
        .child(reader_icon_button(
            icons::CHEVRON_LEFT,
            move || {
                Some(if !store::reader_is_scroll() && store::reader_rtl() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                })
            },
            move || {
                if !store::reader_is_scroll() && store::reader_rtl() {
                    tr("ReaderNext")
                } else {
                    tr("ReaderPrev")
                }
            },
            || store::reader_image_count() == 0,
            move || {
                if store::reader_is_scroll() {
                    let cur = untracked(store::reader_page);
                    let target = cur.saturating_sub(1);
                    store::reader_set_page(target);
                    list_prev.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !reduce_motion(),
                    );
                } else {
                    store::reader_prev_page();
                }
            },
        ))
        .child(
            text(move || {
                let total = store::reader_image_count();
                if total == 0 {
                    return "0 / 0".to_owned();
                }
                let p = store::reader_page();
                if store::reader_is_double() && p + 1 < total {
                    format!("{}-{} / {total}", p + 1, p + 2)
                } else {
                    format!("{} / {total}", p + 1)
                }
            })
            .text_xs()
            .tabular_nums()
            .font_weight(FontWeight::MEDIUM)
            .px_2()
            .text_color(move || color("reader-overlay-foreground")),
        )
        .child(reader_icon_button(
            icons::CHEVRON_RIGHT,
            move || {
                Some(if !store::reader_is_scroll() && store::reader_rtl() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                })
            },
            move || {
                if !store::reader_is_scroll() && store::reader_rtl() {
                    tr("ReaderPrev")
                } else {
                    tr("ReaderNext")
                }
            },
            || store::reader_image_count() == 0,
            move || {
                if store::reader_is_scroll() {
                    let total = untracked(store::reader_image_count);
                    if total == 0 {
                        return;
                    }
                    let cur = untracked(store::reader_page);
                    let target = (cur + 1).min(total - 1);
                    store::reader_set_page(target);
                    list_next.scroll_to_index(
                        target as u32,
                        percentage(0.0),
                        px(0.0),
                        !reduce_motion(),
                    );
                } else {
                    store::reader_next_page();
                }
            },
        ));

    let container = view()
        .absolute()
        .bottom(px(20.0))
        .left_0()
        .right_0()
        .items_center()
        .z_index(20)
        .pointer_events(PointerEvents::BoxNone);

    if reduce_motion() {
        container.child(pill)
    } else {
        let enter = motion().entering(MotionPreset::FadeInUp);
        container.child(pill.bind_motion(&enter))
    }
}

/// Full-bleed immersive comic reader supporting Scroll & PageFlip modes.
pub fn reader_screen(win: WindowRef) -> impl IntoElement {
    let viewport = signal((960.0_f32, 700.0_f32));
    let scroll_list_ref = element_ref();
    let scroll_offset_y = stored(0.0_f32);
    let last_wheel_turn: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));

    // Scoped reader keyboard shortcuts active only while Route::Reader is displayed.
    let in_reader = computed(|| matches!(store::route(), Route::Reader { .. }));
    {
        let win = win.clone();
        let scroll_list_ref = scroll_list_ref.clone();
        effect(move || {
            if !in_reader.get() {
                return;
            }
            let repeat_opts = KeyOptions {
                repeat: true,
                ..Default::default()
            };

            let win_esc = win.clone();
            on_key("escape", move |_| {
                if store::close_reader_popovers() {
                    return;
                }
                if untracked(|| is_window_fullscreen(&win_esc)) {
                    set_window_fullscreen(&win_esc, false);
                    return;
                }
                store::go_back_from_reader();
            });

            let win_f = win.clone();
            on_key("f", move |_| {
                toggle_window_fullscreen(&win_f);
            });

            let list_left = scroll_list_ref.clone();
            on_key_with("left", repeat_opts, move |_| {
                if store::reader_is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_left.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    store::reader_prev_page();
                }
            });

            let list_right = scroll_list_ref.clone();
            on_key_with("right", repeat_opts, move |_| {
                if store::reader_is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_right.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    store::reader_next_page();
                }
            });

            let list_up = scroll_list_ref.clone();
            on_key_with("up", repeat_opts, move |_| {
                if store::reader_is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = (scroll_offset_y.get() - step).max(0.0);
                    scroll_offset_y.replace(next);
                    list_up.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    store::reader_prev_page();
                }
            });

            let list_down = scroll_list_ref.clone();
            on_key_with("down", repeat_opts, move |_| {
                if store::reader_is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.35).max(160.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_down.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    store::reader_next_page();
                }
            });

            let list_space = scroll_list_ref.clone();
            on_key_with("space", repeat_opts, move |_| {
                if store::reader_is_scroll() {
                    let step = (viewport.get_untracked().1 * 0.85).max(320.0);
                    let next = scroll_offset_y.get() + step;
                    scroll_offset_y.replace(next);
                    list_space.scroll_to(point(px(0.0), px(next)), !reduce_motion());
                } else {
                    store::reader_next_page();
                }
            });

            on_key_with("=", repeat_opts, move |_| store::reader_zoom_by(0.25));
            on_key_with("shift+=", repeat_opts, move |_| store::reader_zoom_by(0.25));
            on_key_with("-", repeat_opts, move |_| store::reader_zoom_by(-0.25));
            on_key("0", move |_| store::reader_reset_zoom());
        });
    }

    let list_for_scroll = scroll_list_ref.clone();
    let list_for_pill = scroll_list_ref;

    view()
        .flex_1()
        .w_full()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(move || color("reader-canvas"))
        .on_layout(move |bounds: &Bounds<Points>| {
            let w = bounds.size.width.0.max(200.0);
            let h = bounds.size.height.0.max(200.0);
            let cur = viewport.get_untracked();
            if (cur.0 - w).abs() > 0.5 || (cur.1 - h).abs() > 0.5 {
                viewport.set((w, h));
            }
        })
        .on_wheel(move |e: &WheelEvent| {
            let (_, dy) = e.delta.xy();
            if dy.abs() <= 0.001 {
                return;
            }
            if e.modifiers.ctrl {
                store::reader_zoom_by(if dy < 0.0 { 0.15 } else { -0.15 });
                return;
            }
            if !store::reader_is_scroll() {
                let now = Instant::now();
                let allow = last_wheel_turn
                    .get()
                    .is_none_or(|prev| now.duration_since(prev) >= Duration::from_millis(250));
                if allow {
                    last_wheel_turn.set(Some(now));
                    if dy > 0.0 {
                        store::reader_next_page();
                    } else {
                        store::reader_prev_page();
                    }
                }
            }
        })
        .child(
            when(store::reader_loading, move || {
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .on_press(store::toggle_reader_hud)
                    .child(
                        view()
                            .size(px(28.0))
                            .items_center()
                            .justify_center()
                            .style_when(|| !reduce_motion(), |s| s.animate_spin())
                            .child(reader_svg_icon(icons::REFRESH, 22.0, move || {
                                color("reader-overlay-muted")
                            })),
                    )
                    .child(
                        text(move || tr("LibraryStatusScanning"))
                            .text_xs()
                            .text_color(move || color("reader-overlay-muted")),
                    )
            })
            .otherwise(move || {
                when(
                    move || store::reader_image_count() == 0,
                    move || {
                        view()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .on_press(store::toggle_reader_hud)
                            .child(reader_svg_icon(icons::IMAGE, 32.0, move || {
                                color("reader-overlay-muted")
                            }))
                            .child(
                                text(move || tr("ReaderNoImages"))
                                    .text_sm()
                                    .text_color(move || color("reader-overlay-foreground")),
                            )
                    },
                )
                .otherwise(move || {
                    let list_ref = list_for_scroll.clone();
                    when(store::reader_is_scroll, move || {
                        scroll_reader_view(viewport, list_ref.clone(), scroll_offset_y)
                    })
                    .otherwise(move || pageflip_reader_view(viewport))
                })
            }),
        )
        .child(when(store::reader_hud_visible, move || {
            hud_top_bar(win.clone())
        }))
        .child(when(store::reader_hud_visible, move || {
            hud_bottom_pill(list_for_pill.clone())
        }))
}
