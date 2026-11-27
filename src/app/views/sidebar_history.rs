//! Collapsible recent runs keep their height while hidden.
use crate::{
    app::AcwApp,
    ui::{
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::{domain::RunOutcome, format::format_duration};
use gpui::{Context, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_recent_runs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .id("toggle-recent-runs")
            .flex()
            .items_center()
            .gap_2()
            .h(px(28.))
            .flex_none()
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(theme::BG_HOVER)))
            .child(icon(
                if self.view_preferences.history_collapsed {
                    Icon::ChevronRight
                } else {
                    Icon::ChevronDown
                },
                px(12.),
                theme::TEXT_DIM,
            ))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("RECENT RUNS"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(self.history.len().to_string()),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle_recent_runs(cx)));
        if self.view_preferences.history_collapsed {
            return div().child(header);
        }
        let shown = self.active_draft().shown_run;
        let numbers = self.history.entries().map(|e| e.number).collect::<Vec<_>>();
        let list = gpui::uniform_list(
            "recent-runs-list",
            numbers.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|index| {
                        let entry = this.history.get(numbers[index])?;
                        let number = entry.number;
                        let request_id = entry.request_id;
                        let (status_text, status_color) = match &entry.run.outcome {
                            RunOutcome::Completed(response) => (
                                response.status.to_string(),
                                theme::status_color(response.status),
                            ),
                            RunOutcome::Failed(_) => ("ERR".to_owned(), theme::BAD),
                        };
                        let selected = shown == Some(number) && request_id == this.active;

                        Some(
                            div()
                                .id(("run-row", number as usize))
                                .flex()
                                .items_center()
                                .gap_3()
                                .h(px(30.0))
                                .flex_none()
                                .mb_1()
                                .px_2()
                                .rounded_md()
                                .cursor_pointer()
                                .text_sm()
                                .when(selected, |row| row.bg(rgb(theme::BG_ACTIVE)))
                                .when(!selected, |row| {
                                    row.hover(|style| style.bg(rgb(theme::BG_HOVER)))
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(34.0))
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(format!("#{number}")),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(34.0))
                                        .text_color(rgb(status_color))
                                        .child(status_text),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_right()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(format_duration(entry.run.timings.total)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_request(request_id, cx);
                                    this.show_run(request_id, number, cx);
                                })),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .map(|list| crate::ui::scroll_audit::uniform(list, "recent-runs-list"))
        .flex_1()
        .min_h_0();

        let list = if self.history.is_empty() {
            div()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("Sent requests appear here"),
                )
                .into_any_element()
        } else {
            list.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_1()
            .min_h_0()
            .child(header)
            .child(list)
    }
}
