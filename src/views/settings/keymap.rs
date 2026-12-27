//! Desktop Keymap configuration card (`mango.keymap.v1`) powered by Bento's
//! keycap live-recorder (`ISSUE-004`: press-to-record, `F11` reserved guard, unbind & conflict swap),
//! grouped under scope section subheadings.

use bento::keymap::KeymapScope;
use bento::ui::shortcut_recorder_button;
use nsh_core::prelude::*;

use crate::i18n::Locale;
use crate::store;
use crate::ui::{
    BorderRole, ButtonKind, RadiusTier, SurfaceRole, TextRole, action_sm, border_color, card,
    icons, radius_tier, section_title_with_icon, surface_color, t, text_color_role,
};

struct KeymapActionMeta {
    id: String,
    title_zh: String,
    title_en: String,
}

fn scope_group(scope_key: &'static str, rows: Vec<KeymapActionMeta>) -> impl IntoElement {
    view()
        .gap_1p5()
        .child(
            text(move || t(scope_key))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || text_color_role(TextRole::Secondary)),
        )
        .children(rows.into_iter().map(|meta| {
            let recorder_id = meta.id.clone();
            let title_zh = meta.title_zh;
            let title_en = meta.title_en;
            view()
                .test_id(&format!("keymap-row-{}", meta.id))
                .px_3()
                .py_2()
                .rounded(move || radius_tier(RadiusTier::Md))
                .border_1()
                .border_color(move || border_color(BorderRole::Subtle))
                .bg(move || surface_color(SurfaceRole::Base))
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        if store::locale() == Locale::ZhCn {
                            title_zh.clone()
                        } else {
                            title_en.clone()
                        }
                    })
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || text_color_role(TextRole::Primary)),
                )
                .child(shortcut_recorder_button(
                    store::desktop_keymap(),
                    recorder_id,
                    store::persist_desktop_keymap,
                ))
        }))
}

pub(super) fn desktop_keymap_card() -> impl IntoElement {
    cleanup(|| store::set_keymap_recording(false));

    let mut global_rows = Vec::new();
    let mut workspace_rows = Vec::new();
    let mut reader_rows = Vec::new();

    store::desktop_keymap().read(|reg| {
        for a in reg.actions() {
            let meta = KeymapActionMeta {
                id: a.id.clone(),
                title_zh: a.title_zh.clone(),
                title_en: a.title_en.clone(),
            };
            match &a.scope {
                KeymapScope::Global => global_rows.push(meta),
                KeymapScope::Page(p) if p == "reader" => reader_rows.push(meta),
                KeymapScope::Page(_) | KeymapScope::Modal => workspace_rows.push(meta),
            }
        }
    });

    let mut groups = view().gap_3();
    if !global_rows.is_empty() {
        groups = groups.child(scope_group("KeymapScopeGlobal", global_rows));
    }
    if !workspace_rows.is_empty() {
        groups = groups.child(scope_group("KeymapScopeLibrary", workspace_rows));
    }
    if !reader_rows.is_empty() {
        groups = groups.child(scope_group("KeymapScopeReader", reader_rows));
    }

    card()
        .p_4()
        .gap_3()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(180.0))
                        .gap_0p5()
                        .child(section_title_with_icon(icons::KEYBOARD, move || {
                            SharedString::from(t("SettingsKeymap"))
                        }))
                        .child(
                            text(move || t("SettingsKeymapDesc"))
                                .text_xs()
                                .text_color(move || text_color_role(TextRole::Secondary)),
                        ),
                )
                .child(action_sm(
                    ButtonKind::Ghost,
                    move || SharedString::from(t("KeymapResetAll")),
                    store::reset_all_desktop_shortcuts,
                )),
        )
        .child(groups)
}
