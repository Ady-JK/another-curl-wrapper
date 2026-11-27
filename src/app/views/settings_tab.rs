use crate::ui::theme::rgb;
use gpui::{Context, Entity, div, prelude::*, px};

use crate::app::AcwApp;
use crate::app::request::RequestDraft;
use crate::ui::components::{switch, text_field::TextField};
use crate::ui::theme;

const LABEL_WIDTH: f32 = 100.0;

impl AcwApp {
    /// Per-request switches: certificate verification, redirects, and the timeout.
    pub(in crate::app) fn render_settings_tab(
        &self,
        draft: &RequestDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;

        div()
            .id("settings-tab")
.map(|s| crate::ui::scroll_audit::observe(s,"settings-tab"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap_4()
            .p_4()
            .max_w(px(680.0))
            .child(setting_row(
                "Verify TLS certificate",
                "Turn off only for servers you trust, such as a local self-signed one.",
                switch("verify-tls", draft.verify_tls)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_verify_tls(id, cx))),
            ))
            .child(setting_row(
                "Auto-follow redirects",
                "Continue on Send or Follow, up to 10 redirects. Turning this on alone sends nothing.",
                switch("follow-redirects", draft.follow_redirects).on_click(
                    cx.listener(move |this, _, _, cx| this.toggle_follow_redirects(id, cx)),
                ),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .w(px(LABEL_WIDTH))
                            .text_sm()
                            .child("Timeout"),
                    )
                    .child(input_box(&draft.timeout).w(px(90.0)))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("seconds"),
                    ),
            )
            .child(div().flex().items_center().gap_3()
                .child(div().flex_none().w(px(LABEL_WIDTH)).text_sm().child("Response limit"))
                .child(input_box(&draft.response_limit).w(px(90.)))
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("MiB")))
            .child(note("Limits both received and decoded body bytes. Stops with a clear error above the limit. gzip and Brotli are decoded when present."))
    }
}

fn setting_row(
    title: &'static str,
    detail: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap_3()
        .child(div().pt(px(1.0)).child(control))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(detail),
                ),
        )
}

/// A bordered box around a text field.
pub(super) fn input_box(field: &Entity<TextField>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .h(theme::input_height())
        .px_3()
        .rounded_lg()
        .bg(rgb(theme::BG_INPUT))
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .child(div().flex_1().min_w_0().child(field.clone()))
}

fn note(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(text)
}
