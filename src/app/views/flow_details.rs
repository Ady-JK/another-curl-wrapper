//! Only the selected hop lays out full URLs and phase descriptions.
use crate::{
    app::{AcwApp, flow_view::FlowRow},
    ui::{
        components::{icon_button, secondary_button},
        icons::Icon,
        theme::{self, rgb},
    },
};
use acw::domain::{PhaseKind, PhaseState, reason_phrase};
use gpui::{Context, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_flow_details(
        &self,
        row: &FlowRow,
        anchor: u64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        #[cfg(debug_assertions)]
        {
            crate::ui::scroll_audit::existing(
                "flow-detail-content",
                self.flow_view.details_scroll.clone(),
            );
            crate::ui::scroll_audit::existing("flow-detail-url", self.flow_view.url_scroll.clone());
        }
        let step = &row.step;
        let number = step.number;
        let available = self.history.get(number).is_some();
        let mut content = div()
            .id("flow-detail-content")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .map(|mut s| {
                s.style().restrict_scroll_to_axis = Some(true);
                s
            })
            .track_scroll(&self.flow_view.details_scroll)
            .px_4()
            .pb_3()
            .gap_3()
            .child(
                div()
                    .id("flow-detail-url")
                    .flex()
                    .overflow_x_scroll()
                    .map(|mut s| {
                        s.style().restrict_scroll_to_axis = Some(true);
                        s
                    })
                    .track_scroll(&self.flow_view.url_scroll)
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .font_family(theme::font_mono())
                            .text_size(theme::editor_size())
                            .child(row.full_url.clone()),
                    ),
            )
            .when(step.url_truncated, |s| {
                s.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::WARN))
                        .child("URL display truncated at 16 KiB."),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(row.connection.clone()),
            );
        let mut phases = div().grid().grid_cols(3).gap_3().child(
            div()
                .min_w(px(78.))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("Total"),
                )
                .child(div().text_sm().child(row.elapsed.clone())),
        );
        for (label, value) in &row.phases {
            phases = phases.child(
                div()
                    .min_w(px(78.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(*label),
                    )
                    .child(div().text_sm().child(value.clone())),
            );
        }
        content = content.child(phases);
        if let Some(next) = &step.next {
            if let Some(url) = &row.next_url {
                content = content
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("Next URL"),
                    )
                    .child(
                        div()
                            .id("flow-detail-next-url")
                            .flex()
                            .map(|s| crate::ui::scroll_audit::observe(s, "flow-detail-next-url"))
                            .overflow_x_scroll()
                            .map(|mut s| {
                                s.style().restrict_scroll_to_axis = Some(true);
                                s
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .font_family(theme::font_mono())
                                    .text_size(theme::editor_size())
                                    .child(url.clone()),
                            ),
                    );
            }

            content = content
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("Next method: {}", next.method)),
                )
                .when(next.cross_origin, |s| {
                    s.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Changes origin; Authorization and Cookie are omitted."),
                    )
                })
                .when(next.downgrades_to_http, |s| {
                    s.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::WARN))
                            .child("The next request leaves HTTPS and uses plain HTTP."),
                    )
                });
        }
        if step
            .phases
            .iter()
            .any(|p| p.kind == PhaseKind::Waiting && matches!(p.state, PhaseState::Measured { .. }))
        {
            content =
                content.child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child(
                    "Waiting includes sending the request and waiting for response headers.",
                ));
        }
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .flex_1()
            .bg(rgb(theme::BG_INPUT))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(format!("HOP {}", step.ordinal)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(step.status.map_or(theme::BAD, theme::status_color)))
                            .child(step.status.map_or_else(
                                || "Failed request".into(),
                                |s| format!("{s} {}", reason_phrase(s)),
                            )),
                    )
                    .child(div().flex_1())
                    .when(available, |s| {
                        s.child(
                            secondary_button("flow-open-response", "Open response")
                                .border_0()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.inspect_redirect_hop(anchor, number, cx)
                                })),
                        )
                    })
                    .when(!available, |s| {
                        s.child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_DIM))
                                .child("Response details expired"),
                        )
                    })
                    .child(
                        icon_button("flow-details-close", Icon::Close)
                            .on_click(cx.listener(|this, _, _, cx| this.close_flow_details(cx))),
                    ),
            )
            .child(content)
    }
}
