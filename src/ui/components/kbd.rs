use crate::ui::theme::rgb;
use gpui::{Div, SharedString, div, prelude::*, px};

use crate::ui::theme;

/// A keyboard key cap, such as the ⌘↵ hint in the status bar.
pub fn kbd(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    let text = if cfg!(target_os = "macos") {
        text
    } else {
        SharedString::from(
            text.replace("⌘", "Ctrl+")
                .replace("⇧", "Shift+")
                .replace("↵", "Enter"),
        )
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(22.0))
        .h(px(20.0))
        .px(px(6.0))
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .bg(rgb(theme::BG_INPUT))
        .text_xs()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(text)
}
