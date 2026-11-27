//! Compact menu rows shared by pointer menus and pickers.
use crate::ui::theme::rgb;
use crate::ui::{
    icons::{Icon, icon},
    theme,
};
use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};
pub fn menu_item(
    id: impl Into<ElementId>,
    glyph: Icon,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(30.))
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(theme::TEXT))
        .hover(|s| s.bg(rgb(theme::BG_HOVER)))
        .child(icon(glyph, px(14.), theme::TEXT_MUTED))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(label.into()),
        )
}
pub fn menu_separator() -> Div {
    div().h(px(1.)).my_1().mx_1().bg(rgb(theme::BORDER_STRONG))
}
