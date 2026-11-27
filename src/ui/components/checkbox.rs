use crate::ui::theme::rgb;
use gpui::{Div, ElementId, Stateful, div, prelude::*, px};

use crate::ui::{
    icons::{Icon, icon},
    theme,
};

/// A small square checkbox. The view adds the click handler.
pub fn checkbox(id: impl Into<ElementId>, checked: bool) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.0))
        .rounded(px(4.0))
        .border_1()
        .cursor_pointer();

    if checked {
        base.bg(rgb(theme::ACCENT))
            .border_color(rgb(theme::ACCENT))
            .child(icon(Icon::Check, px(11.0), theme::ACCENT_TEXT))
    } else {
        base.border_color(rgb(theme::BORDER_STRONG))
            .hover(|style| style.border_color(rgb(theme::TEXT_MUTED)))
    }
}
