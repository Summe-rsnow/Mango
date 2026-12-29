//! Desktop and mobile bulk-selection BatchBar overlays for Library.

use bento::shell::{effective_safe_insets, page_horizontal_padding};
use bento::ui::{ActionSheetItem, ActionSheetTone};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::db::models::ReadingStatus;
use crate::i18n;
use crate::store;
use crate::ui::{
    ButtonKind, ControlRole, RadiusTier, SurfaceRole, TextRole, action_sm, batch_menu_trigger,
    control_color, radius_tier, styled_menu, styled_menu_item, styled_menu_separator,
    surface_color, t, text_color_role, touch_action_button,
};

fn open_batch_status_action_sheet() {
    let title = t("BatchSetStatus").to_owned();
    store::open_action_sheet(title, None, || {
        vec![
            ActionSheetItem::new(t("EditStatusWantToRead"), || {
                store::batch_set_status(ReadingStatus::WantToRead);
            })
            .with_tone(ActionSheetTone::Primary),
            ActionSheetItem::new(t("EditStatusCompleted"), || {
                store::batch_set_status(ReadingStatus::Completed);
            }),
            ActionSheetItem::new(t("EditStatusOnHold"), || {
                store::batch_set_status(ReadingStatus::OnHold);
            }),
            ActionSheetItem::new(t("EditStatusNone"), || {
                store::batch_set_status(ReadingStatus::None);
            }),
        ]
    });
}

pub(super) fn batch_bar_desktop() -> impl IntoElement {
    view()
        .test_id("library-batch-bar")
        .px_3()
        .py_2()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(move || radius_tier(RadiusTier::Md))
        .border_1()
        .border_color(move || theme().primary)
        .bg(move || control_color(ControlRole::Selected))
        .child(
            text(move || i18n::batch_selected(store::locale(), store::selected_count()))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(move || theme().accent_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(action_sm(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("BatchFavorite")),
                    store::batch_toggle_favorite,
                ))
                .child(
                    styled_menu()
                        .trigger(batch_menu_trigger(move || {
                            SharedString::from(t("BatchSetStatus"))
                        }))
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusWantToRead")),
                            || store::batch_set_status(ReadingStatus::WantToRead),
                        ))
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusCompleted")),
                            || store::batch_set_status(ReadingStatus::Completed),
                        ))
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusOnHold")),
                            || store::batch_set_status(ReadingStatus::OnHold),
                        ))
                        .child(styled_menu_separator())
                        .child(styled_menu_item(
                            move || SharedString::from(t("EditStatusNone")),
                            || store::batch_set_status(ReadingStatus::None),
                        )),
                ),
        )
}

pub(super) fn batch_bar_mobile() -> impl IntoElement {
    view()
        .test_id("library-batch-bar")
        .absolute()
        .left(move || px(page_horizontal_padding().0))
        .right(move || px(page_horizontal_padding().1))
        .bottom(move || px(effective_safe_insets().bottom + 12.0))
        .px_3()
        .py_2()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(move || radius_tier(RadiusTier::Lg))
        .border_1()
        .border_color(move || theme().primary)
        .bg(move || surface_color(SurfaceRole::Overlay))
        .shadow_md()
        .child(
            text(move || i18n::batch_selected(store::locale(), store::selected_count()))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(move || text_color_role(TextRole::Primary)),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(touch_action_button(
                    ButtonKind::Secondary,
                    move || SharedString::from(t("BatchFavorite")),
                    store::batch_toggle_favorite,
                ))
                .child(touch_action_button(
                    ButtonKind::Primary,
                    move || SharedString::from(t("BatchSetStatus")),
                    open_batch_status_action_sheet,
                )),
        )
}
