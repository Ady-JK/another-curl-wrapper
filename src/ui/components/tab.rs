use crate::ui::theme::rgb;
use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px, transparent_black};

use super::chip::count_badge;
use crate::ui::theme;

/// One tab in an underline tab strip. The active tab gets the accent underline.
pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    badge: Option<usize>,
) -> Stateful<Div> {
    let label_color = if active {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    };

    let tab = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(38.0))
        .border_b_2()
        .border_color(if active {
            rgb(theme::ACCENT).into()
        } else {
            transparent_black()
        })
        .text_sm()
        .text_color(rgb(label_color))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT)))
        .child(label.into());

    match badge.filter(|count| *count > 0) {
        Some(count) => tab.child(count_badge(count)),
        None => tab,
    }
}
