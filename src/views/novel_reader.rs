//! Immersive native desktop novel reader with compositor-driven page-flip animations
//! (`Slide`, `Cover` with spine shadow, `Fade`, and `Scroll`), desktop single/double
//! column spreads, 5 eye-care themes, typography controls, inline illustration lightbox,
//! Traditional-to-Simplified conversion, and scoped keyboard shortcuts.

use bento::shell::{is_window_fullscreen, set_window_fullscreen, toggle_window_fullscreen};
use bento::ui::{
    color, focus_ring, icons, radius, styled_popover, MOTION_BASE_MS, MOTION_FAST_MS,
    MOTION_INSTANT_MS,
};
use nsh_base::{button, switch, theme, tooltip, PopoverEvent};
use nsh_core::desktop::{WindowControl, WindowMode};
use nsh_core::element::desktop::WindowRef;
use nsh_core::element::{ImageSrc, IntoTooltip, StyleRefinement};
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::i18n;
use crate::novel::{
    align_page_for_columns, convert_blocks, find_page_for_offset, paginate_blocks, NovelBlock,
    NovelColumns, NovelPageMode, NovelPageSlice, NovelThemePreset,
};
use crate::store::{self, Route};

fn tr(key: &'static str) -> SharedString {
    SharedString::from(i18n::t(store::locale(), key))
}

fn active_preset() -> NovelThemePreset {
    store::settings().novel_theme
}

fn novel_bg() -> AdaptiveColor {
    color(active_preset().bg_token())
}

fn novel_fg() -> AdaptiveColor {
    color(active_preset().fg_token())
}

fn novel_muted() -> AdaptiveColor {
    color(active_preset().muted_token())
}

fn novel_border() -> AdaptiveColor {
    color(active_preset().border_token())
}

fn reader_dark(c: AdaptiveColor) -> AdaptiveColor {
    AdaptiveColor::from(c.dark)
}

fn reader_overlay_color(name: &'static str) -> AdaptiveColor {
    reader_dark(color(name))
}

fn reader_hint_tooltip(label: impl IntoReactive<SharedString>) -> impl IntoTooltip {
    tooltip()
        .delay(250.0)
        .transition_all()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_INSTANT_MS })
        .starting_style(|s| s.opacity(0.0).scale(0.95))
        .ending_style(|s| s.opacity(0.0).scale(0.95))
        .child(
            view()
                .px_2()
                .py_1()
                .rounded(radius)
                .border_1()
                .border_color(move || reader_overlay_color("reader-overlay-border"))
                .bg(move || reader_dark(theme().popover))
                .shadow_sm()
                .child(
                    text(label)
                        .text_xs()
                        .text_color(move || reader_overlay_color("reader-overlay-foreground")),
                ),
        )
}

fn hud_icon_button<M, L, T>(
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
        .tooltip(reader_hint_tooltip(tip))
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
                .hover(move |s| {
                    s.bg(move || {
                        if disabled() {
                            reader_overlay_color("reader-overlay")
                        } else {
                            reader_dark(theme().secondary)
                        }
                    })
                })
                .focus_visible(focus_ring)
                .child(
                    svg(ImageSrc::svg_markup(markup))
                        .size(px(16.0))
                        .text_color(move || {
                            if disabled() {
                                reader_overlay_color("reader-overlay-muted")
                            } else {
                                reader_overlay_color("reader-overlay-foreground")
                            }
                        }),
                ),
        )
}

fn hud_window_control(
    control: WindowControl,
    markup: &'static str,
    a11y_label: impl Fn() -> SharedString + Clone + 'static,
    is_close: bool,
) -> impl IntoElement {
    let tip = a11y_label.clone();
    view()
        .window_drag(false)
        .flex_shrink_0()
        .tooltip(reader_hint_tooltip(tip))
        .child(
            button()
                .accessibility_label(a11y_label)
                .w(px(32.0))
                .h(px(32.0))
                .rounded(radius)
                .transition_transform()
                .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
                .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.95_f32 }))
                .hover(move |s| {
                    s.bg(move || {
                        if is_close {
                            reader_dark(theme().destructive)
                        } else {
                            reader_dark(theme().secondary)
                        }
                    })
                })
                .focus_visible(focus_ring)
                .child(
                    view()
                        .w_full()
                        .h_full()
                        .items_center()
                        .justify_center()
                        .window_control(control)
                        .child(
                            svg(ImageSrc::svg_markup(markup))
                                .size(px(15.0))
                                .text_color(move || {
                                    reader_overlay_color("reader-overlay-foreground")
                                }),
                        ),
                ),
        )
}

fn hud_seg_group() -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(radius)
        .border_1()
        .border_color(move || reader_overlay_color("reader-overlay-border"))
        .bg(move || reader_dark(theme().muted))
}

fn hud_seg_item(
    active: impl Fn() -> bool + Copy + 'static,
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .on_press(on_press)
        .selected(active)
        .h(px(24.0))
        .px(px(9.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .style_when(active, |s| s.bg(move || reader_dark(theme().accent)))
        .hover(move |s| {
            s.bg(move || {
                if active() {
                    reader_dark(theme().accent)
                } else {
                    reader_dark(theme().secondary)
                }
            })
        })
        .active(|s| s.scale(move || if reduce_motion() { 1.0_f32 } else { 0.97_f32 }))
        .transition_transform()
        .duration(move || if reduce_motion() { 0.0 } else { MOTION_FAST_MS })
        .focus_visible(focus_ring)
        .child(
            text(label)
                .text_xs()
                .style_with(move |s| {
                    if active() {
                        s.font_weight(FontWeight::MEDIUM)
                            .text_color(move || reader_dark(theme().accent_foreground))
                    } else {
                        s.text_color(move || reader_overlay_color("reader-overlay-muted"))
                    }
                }),
        )
}

#[derive(Clone, PartialEq)]
struct SpreadSnapshot {
    left: NovelPageSlice,
    right: Option<NovelPageSlice>,
}

/// Immersive novel reader screen with page-flip animations.
pub fn novel_reader_screen(win: WindowRef) -> impl IntoElement {
    let viewport_size = signal((960.0_f32, 680.0_f32));
    let page_idx = signal(0usize);
    let lightbox_src = signal(Option::<String>::None);

    // Persistently mounted compositor-driven animated values for page-flip transitions
    let curr_x = animated_value(0.0);
    let curr_opacity = animated_value(1.0);
    let prev_x = animated_value(0.0);
    let prev_opacity = animated_value(0.0);
    let cover_out_x = animated_value(-10_000.0);
    let cover_out_opacity = animated_value(0.0);
    let prev_under_snap = signal(Option::<SpreadSnapshot>::None);
    let prev_over_snap = signal(Option::<SpreadSnapshot>::None);
    let anim_seq = signal(0u64);

    let effective_blocks = computed(|| {
        let raw = store::novel_blocks();
        let sc = store::settings().novel_convert_sc;
        convert_blocks(&raw, sc)
    });

    let effective_columns = computed(move || {
        let s = store::settings();
        let (vw, _) = viewport_size.get();
        if s.novel_columns == NovelColumns::Double && vw >= 760.0 {
            NovelColumns::Double
        } else {
            NovelColumns::Single
        }
    });

    let pages = computed(move || {
        let blocks = effective_blocks.get();
        let s = store::settings();
        let (vw, vh) = viewport_size.get();
        let cols = effective_columns.get();
        paginate_blocks(
            &blocks,
            vw,
            vh,
            s.novel_font_size as f32,
            s.novel_line_height_pct as f32 / 100.0,
            14.0,
            s.novel_padding as f32,
            cols,
        )
    });

    // Keep page_idx aligned with char_offset whenever chapter/layout/typography changes
    effect(move || {
        let list = pages.get();
        let cols = effective_columns.get();
        let offset = untracked(store::novel_char_offset);
        if list.is_empty() {
            page_idx.set(0);
            return;
        }
        let target = align_page_for_columns(find_page_for_offset(&list, offset), cols, list.len());
        page_idx.set(target);
    });

    let trigger_flip = {
        let curr_x = curr_x.clone();
        let curr_opacity = curr_opacity.clone();
        let prev_x = prev_x.clone();
        let prev_opacity = prev_opacity.clone();
        let cover_out_x = cover_out_x.clone();
        let cover_out_opacity = cover_out_opacity.clone();
        move |dir: i32| {
            let list = pages.get_untracked();
            if list.is_empty() {
                if dir > 0 {
                    store::novel_next_chapter();
                } else {
                    store::novel_prev_chapter();
                }
                return;
            }
            let cols = effective_columns.get_untracked();
            let step = if cols == NovelColumns::Double { 2 } else { 1 };
            let cur = page_idx.get_untracked();

            let next = if dir > 0 {
                if cur + step >= list.len() {
                    store::novel_next_chapter();
                    return;
                }
                align_page_for_columns(cur + step, cols, list.len())
            } else {
                if cur == 0 {
                    store::novel_prev_chapter();
                    return;
                }
                align_page_for_columns(cur.saturating_sub(step), cols, list.len())
            };

            let old_left = list.get(cur).cloned();
            let old_right = if cols == NovelColumns::Double {
                list.get(cur + 1).cloned()
            } else {
                None
            };

            page_idx.set(next);
            if let Some(slice) = list.get(next) {
                store::set_novel_char_offset(slice.start_char_offset);
            }

            let mode = store::settings().novel_page_mode;
            let instant = mode == NovelPageMode::Scroll;
            let (vw, _) = viewport_size.get_untracked();
            let dist = vw.max(360.0);

            if instant {
                prev_under_snap.set(None);
                prev_over_snap.set(None);
                curr_x.set(0.0);
                curr_opacity.set(1.0);
                prev_x.set(0.0);
                prev_opacity.set(0.0);
                cover_out_x.set(-10_000.0);
                cover_out_opacity.set(0.0);
                return;
            }

            let snap = old_left.map(|left| SpreadSnapshot {
                left,
                right: old_right,
            });
            let d = dir as f32;

            let anim_end = match mode {
                NovelPageMode::Slide => {
                    prev_over_snap.set(None);
                    cover_out_x.set(-10_000.0);
                    cover_out_opacity.set(0.0);

                    prev_under_snap.set(snap);
                    prev_x.set(0.0);
                    prev_opacity.set(1.0);
                    let _ = prev_x.timing(-d * dist, MOTION_BASE_MS, Easing::EaseOut);

                    curr_x.set(d * dist);
                    curr_opacity.set(1.0);
                    Some(curr_x.timing(0.0, MOTION_BASE_MS, Easing::EaseOut))
                }
                NovelPageMode::Cover => {
                    if dir > 0 {
                        // Forward Cover: incoming sits below at x=0, outgoing peels off on top to the left
                        prev_under_snap.set(None);
                        prev_opacity.set(0.0);

                        curr_x.set(0.0);
                        curr_opacity.set(1.0);

                        prev_over_snap.set(snap);
                        cover_out_x.set(0.0);
                        cover_out_opacity.set(1.0);
                        Some(cover_out_x.timing(-dist, 260.0, Easing::EaseOut))
                    } else {
                        // Backward Cover: outgoing sits below at x=0, incoming slides in from the left on top
                        prev_over_snap.set(None);
                        cover_out_x.set(-10_000.0);
                        cover_out_opacity.set(0.0);

                        prev_under_snap.set(snap);
                        prev_x.set(0.0);
                        prev_opacity.set(1.0);

                        curr_x.set(-dist);
                        curr_opacity.set(1.0);
                        Some(curr_x.timing(0.0, 260.0, Easing::EaseOut))
                    }
                }
                NovelPageMode::Fade => {
                    prev_over_snap.set(None);
                    cover_out_x.set(-10_000.0);
                    cover_out_opacity.set(0.0);

                    prev_under_snap.set(snap);
                    prev_x.set(0.0);
                    prev_opacity.set(1.0);
                    let _ = prev_opacity.timing(0.0, 220.0, Easing::EaseOut);

                    curr_x.set(0.0);
                    curr_opacity.set(0.0);
                    Some(curr_opacity.timing(1.0, 220.0, Easing::EaseOut))
                }
                NovelPageMode::Scroll => None,
            };

            let seq = anim_seq.get_untracked().wrapping_add(1);
            anim_seq.set(seq);
            let prev_opacity_cleanup = prev_opacity.clone();
            let cover_out_x_cleanup = cover_out_x.clone();
            let cover_out_opacity_cleanup = cover_out_opacity.clone();
            if let Some(end) = anim_end {
                spawn(async move {
                    let _ = end.await;
                    if anim_seq.get_untracked() == seq {
                        prev_opacity_cleanup.set(0.0);
                        prev_under_snap.set(None);
                        cover_out_opacity_cleanup.set(0.0);
                        cover_out_x_cleanup.set(-10_000.0);
                        prev_over_snap.set(None);
                    }
                });
            }
        }
    };

    // Scoped keyboard shortcuts while in NovelReader
    let in_novel = computed(|| matches!(store::route(), Route::NovelReader { .. }));
    let win_keys = win.clone();
    let flip_next_key = trigger_flip.clone();
    let flip_prev_key = trigger_flip.clone();
    effect(move || {
        if !in_novel.get() {
            return;
        }
        let win_esc = win_keys.clone();
        on_key_with(
            "escape",
            KeyOptions {
                when: When::Always,
                ..Default::default()
            },
            move |_| {
                if lightbox_src.get_untracked().is_some() {
                    lightbox_src.set(None);
                    return;
                }
                if store::close_reader_popovers() {
                    return;
                }
                if is_window_fullscreen(&win_esc) {
                    set_window_fullscreen(&win_esc, false);
                    return;
                }
                store::go_back_from_reader();
            },
        );
        let win_fs = win_keys.clone();
        on_key_with(
            "f",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| toggle_window_fullscreen(&win_fs),
        );
        let flip_p = flip_prev_key.clone();
        on_key_with(
            "arrowleft",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_p(-1),
        );
        let flip_p2 = flip_prev_key.clone();
        on_key_with(
            "pageup",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_p2(-1),
        );
        let flip_n = flip_next_key.clone();
        on_key_with(
            "arrowright",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n(1),
        );
        let flip_n2 = flip_next_key.clone();
        on_key_with(
            "space",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n2(1),
        );
        let flip_n3 = flip_next_key.clone();
        on_key_with(
            "pagedown",
            KeyOptions {
                when: When::Auto,
                ..Default::default()
            },
            move |_| flip_n3(1),
        );
    });

    let flip_prev_btn = trigger_flip.clone();
    let flip_next_btn = trigger_flip.clone();
    let is_scroll_mode = move || store::settings().novel_page_mode == NovelPageMode::Scroll;

    view()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(novel_bg)
        .text_color(novel_fg)
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            let h = b.size.height.0;
            if w > 100.0 && h > 100.0 {
                let (ow, oh) = viewport_size.get_untracked();
                if (w - ow).abs() > 4.0 || (h - oh).abs() > 4.0 {
                    viewport_size.set((w, h));
                }
            }
        })
        .child(
            // Main reading surface
            when(store::reader_loading, || {
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(text(move || tr("NovelLoading")).text_sm().text_color(novel_muted))
            })
            .otherwise(move || {
                let curr_x = curr_x.clone();
                let curr_opacity = curr_opacity.clone();
                let prev_x = prev_x.clone();
                let prev_opacity = prev_opacity.clone();
                let cover_out_x = cover_out_x.clone();
                let cover_out_opacity = cover_out_opacity.clone();
                let flip_p_zone = flip_prev_btn.clone();
                let flip_n_zone = flip_next_btn.clone();

                when(
                    move || store::novel_error().is_some(),
                    || {
                        view()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .child(
                                text(move || store::novel_error().unwrap_or_default())
                                    .text_sm()
                                    .text_color(move || theme().destructive),
                            )
                    },
                )
                .otherwise(move || {
                    let curr_x = curr_x.clone();
                    let curr_opacity = curr_opacity.clone();
                    let prev_x = prev_x.clone();
                    let prev_opacity = prev_opacity.clone();
                    let cover_out_x = cover_out_x.clone();
                    let cover_out_opacity = cover_out_opacity.clone();
                    let flip_p_zone = flip_p_zone.clone();
                    let flip_n_zone = flip_n_zone.clone();

                    when(is_scroll_mode, move || {
                        novel_scroll_surface(effective_blocks, lightbox_src)
                    })
                    .otherwise(move || {
                        novel_paginated_surface(
                            pages,
                            page_idx,
                            effective_columns,
                            prev_under_snap,
                            prev_over_snap,
                            curr_x.clone(),
                            curr_opacity.clone(),
                            prev_x.clone(),
                            prev_opacity.clone(),
                            cover_out_x.clone(),
                            cover_out_opacity.clone(),
                            lightbox_src,
                            flip_p_zone.clone(),
                            flip_n_zone.clone(),
                        )
                    })
                })
            }),
        )
        .child(novel_top_hud(win))
        .child(novel_bottom_hud(pages, page_idx, effective_columns, trigger_flip))
        .child(illustration_lightbox(lightbox_src))
}

fn novel_scroll_surface(
    blocks: Memo<Vec<NovelBlock>>,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    scroll()
        .flex_1()
        .h_full()
        .child(
            view()
                .w_full()
                .items_center()
                .pt(px(64.0))
                .pb(px(72.0))
                .on_press(store::toggle_reader_hud)
                .child(
                    view()
                        .w_full()
                        .px(move || px(store::settings().novel_padding as f32))
                        .gap_3()
                        .child(dynamic(move || {
                            let list = blocks.get();
                            if list.is_empty() {
                                return view()
                                    .py_12()
                                    .items_center()
                                    .child(
                                        text(move || tr("NovelEmptyChapter"))
                                            .text_sm()
                                            .text_color(novel_muted),
                                    )
                                    .into_element();
                            }
                            let mut col = view().w_full().gap_3();
                            for b in list {
                                col = col.child(render_novel_block(b, true, lightbox_src));
                            }
                            col.into_element()
                        })),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn novel_paginated_surface(
    pages: Memo<Vec<NovelPageSlice>>,
    page_idx: Signal<usize>,
    columns: Memo<NovelColumns>,
    prev_under_snap: Signal<Option<SpreadSnapshot>>,
    prev_over_snap: Signal<Option<SpreadSnapshot>>,
    curr_x: AnimatedValue,
    curr_opacity: AnimatedValue,
    prev_x: AnimatedValue,
    prev_opacity: AnimatedValue,
    cover_out_x: AnimatedValue,
    cover_out_opacity: AnimatedValue,
    lightbox_src: Signal<Option<String>>,
    flip_prev: impl Fn(i32) + Clone + 'static,
    flip_next: impl Fn(i32) + Clone + 'static,
) -> impl IntoElement {
    let fp_left = flip_prev.clone();
    let fn_right = flip_next.clone();

    view()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        // Layer 1 (persistent): outgoing spread underneath (Slide, Fade, Cover backward)
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(novel_bg)
                .bind_translate_x(&prev_x)
                .bind_opacity(&prev_opacity)
                .child(dynamic(move || {
                    let Some(snap) = prev_under_snap.get() else {
                        return view().into_element();
                    };
                    let cols = if snap.right.is_some() {
                        NovelColumns::Double
                    } else {
                        NovelColumns::Single
                    };
                    render_spread_sheet(Some(snap.left), snap.right, cols, lightbox_src)
                        .into_element()
                })),
        )
        // Layer 2 (persistent): current active spread
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(novel_bg)
                .bind_translate_x(&curr_x)
                .bind_opacity(&curr_opacity)
                .child(dynamic(move || {
                    let list = pages.get();
                    let idx = page_idx.get();
                    let cols = columns.get();
                    let left = list.get(idx).cloned();
                    let right = if cols == NovelColumns::Double {
                        list.get(idx + 1).cloned()
                    } else {
                        None
                    };
                    render_spread_sheet(left, right, cols, lightbox_src)
                })),
        )
        // Layer 3 (persistent): outgoing spread on top with spine shadow (Cover forward)
        .child(
            view()
                .absolute()
                .inset_0()
                .bg(novel_bg)
                .shadow_lg()
                .bind_translate_x(&cover_out_x)
                .bind_opacity(&cover_out_opacity)
                .child(dynamic(move || {
                    let Some(snap) = prev_over_snap.get() else {
                        return view().into_element();
                    };
                    let cols = if snap.right.is_some() {
                        NovelColumns::Double
                    } else {
                        NovelColumns::Single
                    };
                    render_spread_sheet(Some(snap.left), snap.right, cols, lightbox_src)
                        .into_element()
                })),
        )
        // Invisible pointer hit zones: Left 22% = Prev, Center 56% = Toggle HUD, Right 22% = Next
        .child(
            view()
                .absolute()
                .top(px(52.0))
                .bottom(px(48.0))
                .left_0()
                .right_0()
                .flex_row()
                .child(
                    view()
                        .w(relative(0.22))
                        .h_full()
                        .on_press(move || fp_left(-1)),
                )
                .child(
                    view()
                        .flex_1()
                        .h_full()
                        .on_press(store::toggle_reader_hud),
                )
                .child(
                    view()
                        .w(relative(0.22))
                        .h_full()
                        .on_press(move || fn_right(1)),
                ),
        )
}

fn render_spread_sheet(
    left: Option<NovelPageSlice>,
    right: Option<NovelPageSlice>,
    columns: NovelColumns,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    let pad = move || px(store::settings().novel_padding as f32);

    view()
        .flex_1()
        .h_full()
        .pt(px(56.0))
        .pb(px(54.0))
        .px(pad)
        .items_center()
        .justify_center()
        .child(match columns {
            NovelColumns::Single => view()
                .flex_1()
                .w_full()
                .h_full()
                .child(render_single_slice(left, lightbox_src))
                .into_element(),
            NovelColumns::Double => view()
                .flex_1()
                .w_full()
                .h_full()
                .flex_row()
                .gap(px(28.0))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .h_full()
                        .child(render_single_slice(left, lightbox_src)),
                )
                .child(
                    view()
                        .w(px(1.0))
                        .h_full()
                        .bg(novel_border),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .h_full()
                        .child(render_single_slice(right, lightbox_src)),
                )
                .into_element(),
        })
}

fn render_single_slice(
    slice: Option<NovelPageSlice>,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    let Some(s) = slice else {
        return view().flex_1().into_element();
    };
    if s.blocks.len() == 1
        && matches!(s.blocks[0], NovelBlock::Illustration { .. })
    {
        return view()
            .flex_1()
            .h_full()
            .items_center()
            .justify_center()
            .child(render_novel_block(s.blocks[0].clone(), false, lightbox_src))
            .into_element();
    }
    let mut col = view().flex_1().w_full().gap(px(14.0));
    for b in s.blocks {
        col = col.child(render_novel_block(b, false, lightbox_src));
    }
    col.into_element()
}

fn render_novel_block(
    block: NovelBlock,
    indent_paragraph: bool,
    lightbox_src: Signal<Option<String>>,
) -> impl IntoElement {
    match block {
        NovelBlock::Heading { text: heading, .. } => {
            let fs = move || px(store::settings().novel_font_size as f32 * 1.28);
            text(heading)
                .text_size(fs)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(novel_fg)
                .pb_2()
                .into_element()
        }
        NovelBlock::Paragraph { text: body, .. } => {
            let display = if indent_paragraph && !body.starts_with('\u{3000}') {
                format!("\u{3000}\u{3000}{body}")
            } else {
                body
            };
            let fs = move || px(store::settings().novel_font_size as f32);
            let lh = move || {
                let s = store::settings();
                px(s.novel_font_size as f32 * (s.novel_line_height_pct as f32 / 100.0))
            };
            text(display)
                .text_size(fs)
                .line_height(lh)
                .text_color(novel_fg)
                .into_element()
        }
        NovelBlock::Illustration { src, .. } => {
            store::request_image(&src);
            let src_get = src.clone();
            let src_click = src.clone();
            view()
                .w_full()
                .py_2()
                .items_center()
                .justify_center()
                .child(
                    button()
                        .on_press(move || lightbox_src.set(Some(src_click.clone())))
                        .accessibility_label(move || tr("ReaderZoomIn"))
                        .rounded(radius)
                        .overflow_hidden()
                        .focus_visible(focus_ring)
                        .child(dynamic(move || {
                            if let Some(img_src) = store::image_src_for(&src_get) {
                                image(img_src)
                                    .max_w(px(620.0))
                                    .max_h(px(460.0))
                                    .object_fit(ResizeMode::Contain)
                                    .into_element()
                            } else {
                                view()
                                    .w(px(220.0))
                                    .h(px(140.0))
                                    .rounded(radius)
                                    .border_1()
                                    .border_color(novel_border)
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg(ImageSrc::svg_markup(icons::IMAGE))
                                            .size(px(24.0))
                                            .text_color(novel_muted),
                                    )
                                    .into_element()
                            }
                        })),
                )
                .into_element()
        }
    }
}

fn novel_top_hud(win: WindowRef) -> impl IntoElement {
    let win_fs = win.clone();
    let win_fs_check = win.clone();
    let win_not_fs = win.clone();
    let win_max_check = win.clone();

    when(store::reader_hud_visible, move || {
        let win_fs = win_fs.clone();
        let win_fs_check = win_fs_check.clone();
        let win_not_fs = win_not_fs.clone();
        let win_max_check = win_max_check.clone();

        view()
            .window_drag(true)
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(48.0))
            .px_3()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(move || reader_overlay_color("reader-overlay"))
            .border_b_1()
            .border_color(move || reader_overlay_color("reader-overlay-border"))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_w(px(0.0))
                    .flex_1()
                    .child(hud_icon_button(
                        icons::ARROW_LEFT,
                        move || tr("ReaderBack"),
                        move || tr("ReaderBackToolTip"),
                        || false,
                        store::go_back_from_reader,
                    ))
                    .child(novel_chapter_picker()),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(hud_icon_button(
                        icons::CHEVRONS_LEFT,
                        move || tr("ReaderPrevChapter"),
                        move || tr("ReaderPrevChapter"),
                        || store::reader_chapter_index() == 0,
                        store::novel_prev_chapter,
                    ))
                    .child(hud_icon_button(
                        icons::CHEVRONS_RIGHT,
                        move || tr("ReaderNextChapter"),
                        move || tr("ReaderNextChapter"),
                        || {
                            let total = store::reader_chapters().len();
                            total == 0 || store::reader_chapter_index() + 1 >= total
                        },
                        store::novel_next_chapter,
                    ))
                    .child(novel_settings_popover())
                    .child(hud_icon_button(
                        icons::MAXIMIZE,
                        move || {
                            if is_window_fullscreen(&win_fs_check) {
                                tr("ReaderExitFullscreen")
                            } else {
                                tr("ReaderFullscreen")
                            }
                        },
                        move || tr("ReaderFullscreenToolTip"),
                        || false,
                        move || toggle_window_fullscreen(&win_fs),
                    ))
                    .child(when(
                        move || !is_window_fullscreen(&win_not_fs),
                        move || {
                            let wm = win_max_check.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .gap_0p5()
                                .pl_1()
                                .child(hud_window_control(
                                    WindowControl::Minimize,
                                    icons::MINUS,
                                    || tr("ReaderWindowMinimize"),
                                    false,
                                ))
                                .child(hud_window_control(
                                    WindowControl::Maximize,
                                    icons::MAXIMIZE,
                                    move || {
                                        let maximized = wm
                                            .state()
                                            .is_some_and(|st| st.mode == WindowMode::Maximized);
                                        if maximized {
                                            tr("ReaderWindowRestore")
                                        } else {
                                            tr("ReaderWindowMaximize")
                                        }
                                    },
                                    false,
                                ))
                                .child(hud_window_control(
                                    WindowControl::Close,
                                    icons::CLOSE,
                                    || tr("ReaderWindowClose"),
                                    true,
                                ))
                        },
                    )),
            )
    })
}

fn novel_chapter_picker() -> impl IntoElement {
    let trigger = button()
        .on_press(|| store::set_reader_chapter_picker_open(!store::reader_chapter_picker_open()))
        .h(px(30.0))
        .px_2p5()
        .rounded(radius)
        .flex_row()
        .items_center()
        .gap_1p5()
        .hover(|s| s.bg(move || reader_dark(theme().secondary)))
        .focus_visible(focus_ring)
        .child(
            svg(ImageSrc::svg_markup(icons::LIST))
                .size(px(14.0))
                .text_color(move || reader_overlay_color("reader-overlay-foreground")),
        )
        .child(
            text(move || {
                let chs = store::reader_chapters();
                let idx = store::reader_chapter_index();
                chs.get(idx)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| tr("ReaderChapters").to_string())
            })
            .number_of_lines(1)
            .max_w(px(340.0))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || reader_overlay_color("reader-overlay-foreground")),
        );

    view().window_drag(false).child(
        styled_popover()
            .open(move || Some(store::reader_chapter_picker_open()))
            .on_open_change(|ev: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = ev {
                    store::set_reader_chapter_picker_open(*open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::Start)
            .popup_style(|s| {
                s.w(px(280.0))
                    .max_h(px(380.0))
                    .p_2()
                    .bg(move || reader_dark(theme().popover))
                    .border_1()
                    .border_color(move || reader_overlay_color("reader-overlay-border"))
                    .rounded(radius)
            })
            .trigger(trigger)
            .child(
                scroll().max_h(px(360.0)).child(dynamic(move || {
                    let chs = store::reader_chapters();
                    let cur_idx = store::reader_chapter_index();
                    let mut col = view().gap_0p5();
                    for (i, ch) in chs.into_iter().enumerate() {
                        let active = i == cur_idx;
                        let p = ch.path.clone();
                        col = col.child(
                            button()
                                .on_press(move || store::switch_novel_chapter(p.clone()))
                                .w_full()
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(6.0))
                                .items_start()
                                .style_when(move || active, |s| {
                                    s.bg(move || reader_dark(theme().accent))
                                })
                                .hover(|s| s.bg(move || reader_dark(theme().secondary)))
                                .focus_visible(focus_ring)
                                .child(
                                    text(ch.name)
                                        .number_of_lines(1)
                                        .text_xs()
                                        .text_color(move || {
                                            if active {
                                                reader_dark(theme().accent_foreground)
                                            } else {
                                                reader_overlay_color("reader-overlay-foreground")
                                            }
                                        }),
                                ),
                        );
                    }
                    col
                })),
            ),
    )
}

fn novel_settings_popover() -> impl IntoElement {
    let trigger = view()
        .window_drag(false)
        .tooltip(reader_hint_tooltip(move || tr("ReaderSettings")))
        .child(
            button()
                .on_press(|| {
                    store::set_reader_quick_settings_open(!store::reader_quick_settings_open())
                })
                .accessibility_label(move || tr("ReaderSettings"))
                .w(px(32.0))
                .h(px(32.0))
                .items_center()
                .justify_center()
                .rounded(radius)
                .hover(|s| s.bg(move || reader_dark(theme().secondary)))
                .focus_visible(focus_ring)
                .child(
                    svg(ImageSrc::svg_markup(icons::TYPE))
                        .size(px(16.0))
                        .text_color(move || reader_overlay_color("reader-overlay-foreground")),
                ),
        );

    let theme_swatch = |preset: NovelThemePreset, label_key: &'static str| {
        button()
            .on_press(move || store::set_novel_theme(preset))
            .flex_1()
            .h(px(28.0))
            .rounded(px(6.0))
            .items_center()
            .justify_center()
            .bg(move || color(preset.bg_token()))
            .border_1()
            .border_color(move || {
                if store::settings().novel_theme == preset {
                    reader_dark(theme().primary)
                } else {
                    color(preset.border_token())
                }
            })
            .focus_visible(focus_ring)
            .child(
                text(move || tr(label_key))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || color(preset.fg_token())),
            )
    };

    let stepper_row = |label_key: &'static str,
                       val_fn: fn() -> String,
                       on_dec: fn(),
                       on_inc: fn()| {
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                text(move || tr(label_key))
                    .text_xs()
                    .text_color(move || reader_overlay_color("reader-overlay-muted")),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(hud_icon_button(
                        icons::MINUS,
                        move || tr(label_key),
                        move || tr(label_key),
                        || false,
                        on_dec,
                    ))
                    .child(
                        text(val_fn)
                            .w(px(46.0))
                            .text_center()
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || reader_overlay_color("reader-overlay-foreground")),
                    )
                    .child(hud_icon_button(
                        icons::PLUS,
                        move || tr(label_key),
                        move || tr(label_key),
                        || false,
                        on_inc,
                    )),
            )
    };

    view().window_drag(false).child(
        styled_popover()
            .open(move || Some(store::reader_quick_settings_open()))
            .on_open_change(|ev: &PopoverEvent| {
                if let PopoverEvent::OpenChange(open, _) = ev {
                    store::set_reader_quick_settings_open(*open);
                }
            })
            .placement(Placement::Bottom)
            .align(Align::End)
            .popup_style(|s| {
                s.w(px(320.0))
                    .p_3p5()
                    .bg(move || reader_dark(theme().popover))
                    .border_1()
                    .border_color(move || reader_overlay_color("reader-overlay-border"))
                    .rounded(radius)
            })
            .trigger(trigger)
            .child(
                view()
                    .gap_3()
            // Page flip animation mode
            .child(
                view()
                    .gap_1p5()
                    .child(
                        text(move || tr("NovelPageMode"))
                            .text_xs()
                            .text_color(move || reader_overlay_color("reader-overlay-muted")),
                    )
                    .child(
                        hud_seg_group()
                            .child(hud_seg_item(
                                || store::settings().novel_page_mode == NovelPageMode::Slide,
                                move || tr("NovelModeSlide"),
                                || store::set_novel_page_mode(NovelPageMode::Slide),
                            ))
                            .child(hud_seg_item(
                                || store::settings().novel_page_mode == NovelPageMode::Cover,
                                move || tr("NovelModeCover"),
                                || store::set_novel_page_mode(NovelPageMode::Cover),
                            ))
                            .child(hud_seg_item(
                                || store::settings().novel_page_mode == NovelPageMode::Fade,
                                move || tr("NovelModeFade"),
                                || store::set_novel_page_mode(NovelPageMode::Fade),
                            ))
                            .child(hud_seg_item(
                                || store::settings().novel_page_mode == NovelPageMode::Scroll,
                                move || tr("NovelModeScroll"),
                                || store::set_novel_page_mode(NovelPageMode::Scroll),
                            )),
                    ),
            )
            // Columns
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text(move || tr("NovelColumns"))
                            .text_xs()
                            .text_color(move || reader_overlay_color("reader-overlay-muted")),
                    )
                    .child(
                        hud_seg_group()
                            .child(hud_seg_item(
                                || store::settings().novel_columns == NovelColumns::Single,
                                move || tr("NovelColumnsSingle"),
                                || store::set_novel_columns(NovelColumns::Single),
                            ))
                            .child(hud_seg_item(
                                || store::settings().novel_columns == NovelColumns::Double,
                                move || tr("NovelColumnsDouble"),
                                || store::set_novel_columns(NovelColumns::Double),
                            )),
                    ),
            )
            // 5 Eye-care theme presets
            .child(
                view()
                    .gap_1p5()
                    .child(
                        text(move || tr("NovelTheme"))
                            .text_xs()
                            .text_color(move || reader_overlay_color("reader-overlay-muted")),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_1p5()
                            .child(theme_swatch(NovelThemePreset::Paper, "NovelThemePaper"))
                            .child(theme_swatch(NovelThemePreset::Sepia, "NovelThemeSepia"))
                            .child(theme_swatch(NovelThemePreset::Green, "NovelThemeGreen"))
                            .child(theme_swatch(NovelThemePreset::Slate, "NovelThemeSlate"))
                            .child(theme_swatch(NovelThemePreset::Oled, "NovelThemeOled")),
                    ),
            )
            // Typography steppers
            .child(stepper_row(
                "NovelFontSize",
                || format!("{}pt", store::settings().novel_font_size),
                || store::set_novel_font_size(store::settings().novel_font_size.saturating_sub(1)),
                || store::set_novel_font_size(store::settings().novel_font_size + 1),
            ))
            .child(stepper_row(
                "NovelLineHeight",
                || format!("{:.1}x", store::settings().novel_line_height_pct as f32 / 100.0),
                || {
                    store::set_novel_line_height_pct(
                        store::settings().novel_line_height_pct.saturating_sub(10),
                    )
                },
                || store::set_novel_line_height_pct(store::settings().novel_line_height_pct + 10),
            ))
            .child(stepper_row(
                "NovelPadding",
                || format!("{}px", store::settings().novel_padding),
                || store::set_novel_padding(store::settings().novel_padding.saturating_sub(16)),
                || store::set_novel_padding(store::settings().novel_padding + 16),
            ))
            // Traditional -> Simplified switch
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text(move || tr("NovelConvertSc"))
                            .text_xs()
                            .text_color(move || reader_overlay_color("reader-overlay-foreground")),
                    )
                    .child(
                        switch()
                            .checked(|| store::settings().novel_convert_sc)
                            .accessibility_label(move || tr("NovelConvertSc"))
                            .on_change(|v: &bool| store::set_novel_convert_sc(*v))
                            .focus_visible(focus_ring)
                            .track_style(|s: StyleRefinement| {
                                s.w(px(36.0))
                                    .h(px(20.0))
                                    .rounded_full()
                                    .bg(move || reader_dark(theme().muted))
                                    .border_1()
                                    .border_color(move || {
                                        reader_overlay_color("reader-overlay-border")
                                    })
                                    .px(px(2.0))
                                    .justify_center()
                                    .checked(|c| {
                                        c.bg(move || reader_dark(theme().primary))
                                            .border_color(move || reader_dark(theme().primary))
                                    })
                            })
                            .thumb_style(|s: StyleRefinement| {
                                s.size(px(14.0))
                                    .rounded_full()
                                    .bg(move || {
                                        reader_overlay_color("reader-overlay-foreground")
                                    })
                                    .checked(|c| {
                                        c.translate_x(px(16.0))
                                            .bg(move || reader_dark(theme().primary_foreground))
                                    })
                            }),
                    ),
            ),
        ),
    )
}

fn novel_bottom_hud(
    pages: Memo<Vec<NovelPageSlice>>,
    page_idx: Signal<usize>,
    columns: Memo<NovelColumns>,
    trigger_flip: impl Fn(i32) + Clone + 'static,
) -> impl IntoElement {
    let fp = trigger_flip.clone();
    let fn_next = trigger_flip;
    when(store::reader_hud_visible, move || {
        let fp = fp.clone();
        let fn_next = fn_next.clone();
        view()
            .absolute()
            .bottom(px(14.0))
            .left_0()
            .right_0()
            .items_center()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(move || reader_overlay_color("reader-overlay"))
                    .border_1()
                    .border_color(move || reader_overlay_color("reader-overlay-border"))
                    .child(hud_icon_button(
                        icons::CHEVRON_LEFT,
                        move || tr("ReaderPrev"),
                        move || tr("ReaderPrev"),
                        || false,
                        move || fp(-1),
                    ))
                    .child(
                        text(move || {
                            if store::settings().novel_page_mode == NovelPageMode::Scroll {
                                let chs = store::reader_chapters();
                                let ci = store::reader_chapter_index();
                                format!("{} / {}", ci + 1, chs.len().max(1))
                            } else {
                                let total = pages.with(Vec::len);
                                if total == 0 {
                                    return "0 / 0".to_owned();
                                }
                                let cur = page_idx.get();
                                if columns.get() == NovelColumns::Double && cur + 1 < total {
                                    format!("{}-{} / {total}", cur + 1, cur + 2)
                                } else {
                                    format!("{} / {total}", cur + 1)
                                }
                            }
                        })
                        .px_2()
                        .text_xs()
                        .tabular_nums()
                        .text_color(move || reader_overlay_color("reader-overlay-foreground")),
                    )
                    .child(hud_icon_button(
                        icons::CHEVRON_RIGHT,
                        move || tr("ReaderNext"),
                        move || tr("ReaderNext"),
                        || false,
                        move || fn_next(1),
                    )),
            )
    })
}

fn illustration_lightbox(lightbox_src: Signal<Option<String>>) -> impl IntoElement {
    when(
        move || lightbox_src.get().is_some(),
        move || {
            view()
                .absolute()
                .inset_0()
                .bg(move || reader_dark(color("scrim")))
                .items_center()
                .justify_center()
                .p_6()
                .gap_3()
                .on_press(move || lightbox_src.set(None))
                .child(dynamic(move || {
                    if let Some(src) = lightbox_src.get() {
                        if let Some(img) = store::image_src_for(&src) {
                            return image(img)
                                .max_w(relative(0.92))
                                .max_h(relative(0.86))
                                .object_fit(ResizeMode::Contain)
                                .into_element();
                        }
                    }
                    view().into_element()
                }))
                .child(
                    text(move || tr("NovelTapToClose"))
                        .text_xs()
                        .text_color(move || reader_overlay_color("reader-overlay-muted")),
                )
        },
    )
}
