use crate::ui::theme::rgb;
use gpui::{Div, SharedString, div, prelude::*, px};

use crate::ui::theme;

/// A quiet pill for short metadata.
pub fn chip(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(22.0))
        .px_2()
        .rounded_full()
        .bg(rgb(theme::BG_RAISED))
        .text_xs()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(text.into())
}

/// A small number pill, such as the count next to a tab name.
pub fn count_badge(count: usize) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(18.0))
        .h(px(18.0))
        .px(px(5.0))
        .rounded_md()
        .bg(rgb(theme::BG_ACTIVE))
        .text_xs()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(count.to_string())
}

/// A filled circle of `diameter` pixels.
pub fn dot(color: u32, diameter: f32) -> Div {
    div()
        .flex_none()
        .size(px(diameter))
        .rounded_full()
        .bg(rgb(color))
}
