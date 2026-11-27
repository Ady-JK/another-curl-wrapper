//! Full-width virtual rows with a fixed timing column and a downward route rail.
use crate::{
    app::{AcwApp, flow_view::FlowRow},
    ui::{
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, div, prelude::*, px, relative};
impl AcwApp {
    pub(super) fn render_redirect_step(
        &self,
        row: &FlowRow,
        anchor: u64,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let step = &row.step;
        let number = step.number;
        let selected = self.flow_view.selected == Some(number);
        let last = self
            .flow_view
            .rows
            .last()
            .is_some_and(|r| r.step.number == number);
        let root = div();
        #[cfg(debug_assertions)]
        let root = {
            let metrics = self.flow_view.layout.clone();
            root.on_children_prepainted(move |bounds, _, _| {
                if let Some(timing) = bounds.get(2) {
                    metrics.borrow_mut().timing_right = timing.right().to_f64() as f32;
                }
            })
        };
        let rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .w(px(26.))
            .h_full()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .rounded_full()
                    .bg(rgb(theme::BG_ACTIVE))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(step.ordinal.to_string()),
            )
            .when(!last, |s| {
                s.child(div().flex_1().w(px(1.)).bg(rgb(theme::BORDER_STRONG)))
                    .child(icon(Icon::ChevronDown, px(11.), theme::TEXT_DIM))
            });
        root.id(("flow-hop-row", number as usize))
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .h((theme::editor_line_height() + theme::ui_size(48.)).max(theme::ui_size(72.)))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(if selected {
                theme::BORDER_STRONG
            } else {
                theme::BG_PANEL
            }))
            .rounded_lg()
            .when(selected, |s| s.bg(rgb(theme::BG_ACTIVE)))
            .hover(|s| s.bg(rgb(theme::BG_HOVER)))
            .cursor_pointer()
            .child(rail)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .w_full()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .w(theme::ui_size(42.))
                                    .text_xs()
                                    .text_color(rgb(step
                                        .status
                                        .map_or(theme::BAD, theme::status_color)))
                                    .child(
                                        step.status
                                            .map_or_else(|| "Failed".into(), |s| s.to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .w(theme::ui_size(58.))
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(rgb(theme::method_color(step.method)))
                                    .child(step.method.as_str()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme::font_mono())
                                    .text_size(theme::editor_size())
                                    .child(row.preview.clone()),
                            ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(if step.status.is_none() {
                                "No response recorded"
                            } else if step.next.is_none() {
                                "Response"
                            } else {
                                "Redirect response"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .items_end()
                    .justify_center()
                    .gap_2()
                    .w(theme::ui_size(92.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT))
                            .child(row.elapsed.clone()),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(3.))
                            .rounded_full()
                            .bg(rgb(theme::BORDER_STRONG))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(row.ratio))
                                    .rounded_full()
                                    .bg(rgb(theme::TEXT_DIM)),
                            ),
                    ),
            )
            .child(icon(Icon::ChevronRight, px(13.), theme::TEXT_DIM))
            .on_click(cx.listener(move |this, _, _, cx| this.select_flow_step(anchor, number, cx)))
            .into_any_element()
    }
}
