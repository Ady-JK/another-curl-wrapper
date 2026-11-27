use super::{request_pane::explain_failure, response_pane::host_label};
use crate::{
    app::{
        AcwApp,
        request::{RequestDraft, ResponseTab},
    },
    ui::{
        components::secondary_button,
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::{HistoryEntry, RunError};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_failed_response(
        &self,
        draft: &RequestDraft,
        entry: &HistoryEntry,
        error: &RunError,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let host = host_label(&entry.run.request.url);
        let (title, detail) = explain_failure(error, &host);
        let error_content = div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(icon(Icon::Alert, px(26.0), theme::BAD))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(480.0))
                    .text_center()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(detail),
            )
            .child(
                div().pt_2().child(
                    secondary_button("retry", "Try again")
                        .on_click(cx.listener(|this, _, _, cx| this.send_active(cx))),
                ),
            )
            .into_any_element();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(self.render_response_tabs(draft, entry, None, cx))
            .child(if draft.response_tab == ResponseTab::Redirects {
                self.render_redirect_flow(draft, entry, window, cx)
                    .into_any_element()
            } else {
                error_content
            })
    }
}
