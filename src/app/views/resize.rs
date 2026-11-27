use crate::{
    app::AcwApp,
    ui::theme::{self, rgb},
};
use acw::domain::layout::ResizeRegion;
use gpui::{Context, CursorStyle, Div, MouseButton, Stateful, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_resize_handle(
        &self,
        id: impl Into<gpui::ElementId>,
        region: ResizeRegion,
        available: f32,
        horizontal: bool,
        reverse: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .when(horizontal, |s| {
                s.w(px(8.)).h_full().cursor(CursorStyle::ResizeLeftRight)
            })
            .when(!horizontal, |s| {
                s.h(px(8.)).w_full().cursor(CursorStyle::ResizeUpDown)
            })
            .bg(rgb(theme::BG_WINDOW))
            .hover(|s| s.bg(rgb(theme::BG_HOVER)))
            .child(
                div()
                    .rounded_full()
                    .bg(rgb(theme::BORDER_STRONG))
                    .when(horizontal, |s| s.w(px(2.)).h(px(32.)))
                    .when(!horizontal, |s| s.h(px(2.)).w(px(32.))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event, _, cx| {
                    this.begin_resize(region, available, horizontal, reverse, event, cx)
                }),
            )
    }
}
