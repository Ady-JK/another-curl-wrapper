//! Compact summary plus a pixel-scrolled virtual list. Details are a sibling pane.
use crate::{
    app::{AcwApp, request::RequestDraft},
    ui::{
        components::secondary_button,
        theme::{self, rgb},
    },
};
use acw::{
    domain::{FlowStop, HistoryEntry, MAX_REDIRECTS, RedirectFlow, layout::ResizeRegion},
    format::{flow_url_preview, format_duration},
};
use gpui::{Context, FontWeight, Window, div, prelude::*, px, relative, uniform_list};
impl AcwApp {
    pub(super) fn render_redirect_flow(
        &self,
        draft: &RequestDraft,
        entry: &HistoryEntry,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::existing_uniform("flow-hops", self.flow_view.scroll.clone());
        let anchor = self.redirect_flow_number(draft, entry.number);
        let viewport = self.flow_view.viewport_height.clone();
        let measured = viewport.get();
        let compact = if measured > 0. {
            measured < 280.
        } else {
            window.viewport_size().height < px(700.)
        };
        let view = cx.entity_id();
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        let height = bounds.size.height.to_f64() as f32;
                        if (height - viewport.get()).abs() > 0.5 {
                            viewport.set(height);
                            cx.notify(view);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        let Some(flow) = self.history.flow(anchor) else {
            return root.child(div().p_4().text_sm().child("No flow details retained."));
        };
        let selected = self
            .flow_view
            .selected
            .and_then(|number| self.flow_view.rows.iter().find(|r| r.step.number == number));
        if compact && selected.is_some() {
            return root
                .child(self.scroll_region(crate::app::scroll_regions::Kind::FlowDetails, window));
        }
        let mut summary = div()
            .flex()
            .flex_col()
            .flex_none()
            .p_4()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Redirect flow"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(rgb(if flow.stop == FlowStop::Complete {
                                theme::GOOD
                            } else {
                                theme::WARN
                            }))
                            .child(flow_status(flow)),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "{} recorded requests · {} summed request time",
                        flow.total_requests,
                        format_duration(flow.total_time)
                    )),
            );
        if let Some(last) = self.flow_view.rows.last() {
            if let Some(next) = last.step.next.as_ref() {
                let number = last.step.number;
                summary = summary.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format!(
                                    "{}: {}",
                                    if flow.stop == FlowStop::Canceled {
                                        "Canceled attempt (no response)"
                                    } else {
                                        "Next (not sent)"
                                    },
                                    flow_url_preview(&next.url)
                                )),
                        )
                        .child(
                            secondary_button(
                                "flow-follow",
                                if draft.follow_redirects && flow.can_auto_follow() {
                                    "Follow remaining"
                                } else {
                                    "Follow next"
                                },
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.follow_redirect_number(number, cx),
                            )),
                        ),
                );
            }
        }
        if flow.omitted > 0 {
            summary = summary.child(div().text_xs().text_color(rgb(theme::WARN)).child(format!(
                "{} earlier hops omitted by the metadata limit.",
                flow.omitted
            )));
        }
        if compact {
            summary = div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .px_4()
                .py_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!(
                            "{} requests · {}",
                            flow.total_requests,
                            format_duration(flow.total_time)
                        )),
                )
                .child(
                    div()
                        .max_w(relative(0.5))
                        .truncate()
                        .text_xs()
                        .text_color(rgb(if flow.stop == FlowStop::Complete {
                            theme::GOOD
                        } else {
                            theme::WARN
                        }))
                        .child(flow_status(flow)),
                );
            if let Some(last) = self.flow_view.rows.last()
                && last.step.next.is_some()
            {
                let number = last.step.number;
                summary = summary.child(secondary_button("flow-follow", "Follow next").on_click(
                    cx.listener(move |this, _, _, cx| this.follow_redirect_number(number, cx)),
                ));
            }
        }
        let rows = self.flow_view.rows.clone();
        let list = uniform_list(
            (
                "flow-hops",
                anchor
                    .wrapping_mul(1024)
                    .wrapping_add(theme::font_revision()) as usize,
            ),
            rows.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                #[cfg(debug_assertions)]
                if range.len() > 1 {
                    this.flow_view.last_range = Some((range.start, range.end));
                }
                range
                    .filter_map(|i| rows.get(i))
                    .map(|row| this.render_redirect_step(row, anchor, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.flow_view.scroll.clone())
        .map(|list| crate::ui::scroll_audit::decorate(list, "flow-hops"))
        .w_full()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .px_3();
        let list_container = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .child(list);
        #[cfg(debug_assertions)]
        let list_container = {
            let metrics = self.flow_view.layout.clone();
            list_container.on_children_prepainted(move |bounds, _, _| {
                if let Some(list) = bounds.first() {
                    metrics.borrow_mut().list_right = list.right().to_f64() as f32;
                }
            })
        };
        let mut body = root.child(summary).child(list_container);
        if selected.is_some() {
            let available = (window.viewport_size().height.to_f64() as f32 - 200.).max(1.);
            let height = ResizeRegion::FlowDetails
                .bounded(self.view_preferences.flow_detail_height, available);
            body = body
                .child(self.render_resize_handle(
                    "flow-detail-resize",
                    ResizeRegion::FlowDetails,
                    available,
                    false,
                    true,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .min_h_0()
                        .h(px(height))
                        .max_h(relative(0.45))
                        .child(
                            self.scroll_region(
                                crate::app::scroll_regions::Kind::FlowDetails,
                                window,
                            ),
                        ),
                );
        }
        body
    }
}
fn flow_status(flow: &RedirectFlow) -> String {
    match &flow.stop {
        FlowStop::Complete => {
            if flow.followed() == 0 {
                "No redirects".into()
            } else {
                "Complete".into()
            }
        }
        FlowStop::Paused => "Paused at a redirect".into(),
        FlowStop::Limit => format!("Auto-follow limit reached ({MAX_REDIRECTS})"),
        FlowStop::Canceled => "Canceled · next attempt has no recorded response".into(),
        FlowStop::Blocked(error) => format!("Blocked: {}", flow_url_preview(error)),
        FlowStop::Failed(error) => format!("Failed: {}", flow_url_preview(error)),
    }
}
