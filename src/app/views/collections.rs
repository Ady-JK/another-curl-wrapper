use super::overlay::card;
use crate::ui::theme::rgb;
use crate::{
    app::AcwApp,
    ui::{
        components::{primary_button, secondary_button},
        theme,
    },
};
use gpui::{Context, div, prelude::*};
impl AcwApp {
    pub(in crate::app) fn render_collection_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.collection_dialog;
        let mut body = div()
            .id("collection-card")
            .map(|s| crate::ui::scroll_audit::observe(s, "collection-card"))
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .overflow_y_scroll()
            .child(div().text_base().child(state.title));
        if !state.status.is_empty() {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(state.status),
            );
        }
        if let Some(error) = &state.error {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::BAD))
                    .child(error.clone()),
            );
        }
        if let Some(c) = &state.preview {
            body=body.child(div().text_sm().child(c.name.clone()))
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(format!("{} requests · {} folders · {} environments",c.requests.len(),c.folders.len(),c.environments.len())))
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Adds a new folder. Existing requests stay in place. Secrets must be re-entered; select an imported environment before sending."));
            for request in c.requests.iter().take(6) {
                let label = if request.name.is_empty() {
                    acw::domain::request_path(&request.url)
                } else {
                    request.name.clone()
                };
                body = body.child(
                    div()
                        .text_sm()
                        .child(format!("{}  {label}", request.method)),
                );
            }
            if c.requests.len() > 6 {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(format!("and {} more…", c.requests.len() - 6)),
                );
            }
            body = body.child(
                primary_button("collection-import", "Import without sending", None).on_click(
                    cx.listener(|this, _, window, cx| this.apply_collection_import(window, cx)),
                ),
            );
        }
        body = body.child(
            secondary_button("collection-close", "Close")
                .on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx))),
        );
        card(460., cx).child(body)
    }
}
