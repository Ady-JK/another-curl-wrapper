use crate::ui::theme::rgb;
use crate::{
    app::AcwApp,
    ui::{components::secondary_button, theme},
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_request_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .p_5()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Start a request"),
            )
            .child(
                div()
                    .max_w(px(330.))
                    .text_center()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("Enter a URL above, or import an existing request."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_2()
                    .child(secondary_button("welcome-curl", "Import cURL").on_click(
                        cx.listener(|this, _, window, cx| this.open_curl_import(window, cx)),
                    ))
                    .child(
                        secondary_button("welcome-collection", "Import collection").on_click(
                            cx.listener(|this, _, window, cx| this.import_collection(window, cx)),
                        ),
                    ),
            )
    }
}
