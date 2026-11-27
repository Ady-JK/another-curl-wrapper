use crate::ui::theme::rgb;
use gpui::{Div, ElementId, Stateful, div, prelude::*, px};

use crate::ui::theme;

/// An on/off switch. The view adds the click handler.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob = div()
        .absolute()
        .top(px(2.0))
        .left(px(if on { 16.0 } else { 2.0 }))
        .size(px(16.0))
        .rounded_full()
        .bg(rgb(if on { theme::ACCENT_TEXT } else { theme::TEXT }));

    div()
        .id(id)
        .relative()
        .flex_none()
        .w(px(34.0))
        .h(px(20.0))
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(if on {
            theme::ACCENT
        } else {
            theme::BORDER_STRONG
        }))
        .child(knob)
}
