use crate::ui::theme::rgb;
use gpui::{Div, SharedString, div, prelude::*, px};

use crate::ui::{
    icons::{Icon, icon},
    theme,
};

/// A centered, quiet message for panes that have nothing to show yet.
pub fn empty_state(
    glyph: Icon,
    title: impl Into<SharedString>,
    detail: Option<&'static str>,
) -> Div {
    let state = div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .p_6()
        .child(icon(glyph, px(26.0), theme::TEXT_DIM))
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(title.into()),
        );

    match detail {
        Some(detail) => state.child(
            div()
                .max_w(px(360.0))
                .text_center()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child(detail),
        ),
        None => state,
    }
}
