//! The exact cURL preview uses cached rows and a virtual text viewport.
use crate::{
    app::{AcwApp, request::RequestDraft},
    ui::{
        components::secondary_button,
        theme::{self, rgb},
    },
};
use gpui::{Context, div, prelude::*};
impl AcwApp {
    pub(super) fn render_curl(
        &self,
        draft: &RequestDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (rows, widest, valid) = self
            .curl_preview
            .rows(self.build_request_spec(draft.id, cx));
        let block = gpui::uniform_list("curl-text", rows.len(), move |range, _, _| {
            range
                .map(|i| {
                    div()
                        .h(theme::editor_line_height())
                        .whitespace_nowrap()
                        .child(rows[i].clone())
                })
                .collect::<Vec<_>>()
        })
        .with_width_from_item(Some(widest))
        .with_horizontal_sizing_behavior(gpui::ListHorizontalSizingBehavior::Unconstrained)
        .map(|list| crate::ui::scroll_audit::uniform(list, "curl-text"))
        .flex_1()
        .min_h_0()
        .min_w_0()
        .font_family(theme::font_mono())
        .text_size(theme::editor_size())
        .line_height(theme::editor_line_height())
        .text_color(rgb(if valid { theme::TEXT } else { theme::BAD }));

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .p_4()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .child(block),
            )
            .when(valid, |row| {
                row.child(
                    div().child(
                        secondary_button("copy-curl", "Copy")
                            .on_click(cx.listener(|this, _, _, cx| this.copy_curl(cx))),
                    ),
                )
            })
    }
}
