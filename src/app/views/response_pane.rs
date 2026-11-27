use crate::ui::theme::rgb;

use acw::domain::{HistoryEntry, RunOutcome, compare, reason_phrase};
use acw::format::{format_duration, format_size};
use gpui::{Animation, AnimationExt, Context, FontWeight, div, ease_out_quint, prelude::*, px};
use url::Url;

use super::sidebar::spinner;
use crate::app::AcwApp;
use crate::app::request::{RequestDraft, ResponseTab};
use crate::ui::{
    components::{dot, empty_state, secondary_button},
    icons::{Icon, icon},
    theme,
};

/// `host:port` of a URL, for messages.
pub(in crate::app) fn host_label(url: &Url) -> String {
    let host = url.host_str().unwrap_or("the server");
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

impl AcwApp {
    pub(in crate::app) fn render_response_pane(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = self.active_draft();

        let content = if let Some(flight) = &draft.in_flight {
            render_waiting(flight.started).into_any_element()
        } else if let Some(entry) = draft.shown_run.and_then(|number| self.history.get(number)) {
            self.render_run(draft, entry, window, cx).into_any_element()
        } else if draft.pending_run.is_some() {
            empty_state(
                Icon::File,
                "Preparing response…",
                Some("The body has arrived. Preparing text and syntax highlighting; Esc cancels."),
            )
            .into_any_element()
        } else {
            empty_state(
                Icon::Send,
                "Send a request to see the response",
                Some("Choose Send to inspect the response."),
            )
            .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(rgb(theme::BG_PANEL))
            .when(
                draft.pending_run.is_some() && draft.shown_run.is_some(),
                |s| {
                    s.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_1()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(spinner(px(12.), theme::TEXT_MUTED))
                            .child("Preparing response…  Esc to cancel"),
                    )
                },
            )
            .child(content)
    }

    fn render_run(
        &self,
        draft: &RequestDraft,
        entry: &HistoryEntry,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let number = entry.number;

        let response = match &entry.run.outcome {
            RunOutcome::Completed(response) => response,
            RunOutcome::Failed(error) => {
                return self
                    .render_failed_response(draft, entry, error, window, cx)
                    .into_any_element();
            }
        };

        let comparison = self
            .history
            .previous(number)
            .map(|previous| compare(&previous.run, &entry.run));
        let selected = draft.response_tab;

        let tone = theme::status_color(response.status);
        let soft = match response.status {
            200..=299 => theme::GOOD_SOFT,
            400..=599 => theme::BAD_SOFT,
            _ => theme::BG_RAISED,
        };
        let phrase = reason_phrase(response.status);

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .flex_wrap()
            .gap_3()
            .py_3()
            .px_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.0))
                    .px_3()
                    .rounded_full()
                    .bg(rgb(soft))
                    .text_color(rgb(tone))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(dot(tone, 8.0))
                    .child(
                        format!("{} {phrase}", response.status)
                            .trim_end()
                            .to_owned(),
                    ),
            )
            .child(meta(Icon::Clock, format_duration(entry.run.timings.total)))
            .child(meta(Icon::File, format_size(response.body.len())))
            .child(self.render_response_protocol(draft, entry, response, cx))
            .child(div().flex_1())
            .when(
                comparison.is_some() && selected == ResponseTab::Connection,
                |row| {
                    row.child(
                        secondary_button("compare-toggle", "Compare previous")
                            .when(self.show_compare, |button| {
                                button.border_color(rgb(theme::ACCENT))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_comparison(cx);
                            })),
                    )
                },
            );

        let tabs = self.render_response_tabs(draft, entry, Some(response), cx);

        let main = match selected {
            ResponseTab::Body => self
                .render_response_body(draft.shown_body.clone(), number, cx)
                .into_any_element(),
            ResponseTab::Headers => self
                .render_response_headers(entry, window, cx)
                .into_any_element(),
            ResponseTab::Redirects => self
                .render_redirect_flow(draft, entry, window, cx)
                .into_any_element(),
            ResponseTab::Timeline => self.render_timeline(&entry.run, number).into_any_element(),
            ResponseTab::Tls => self.render_tls(entry, window, cx).into_any_element(),
            ResponseTab::Connection => self
                .render_connection_panel(entry, response, comparison)
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(header)
            .children(self.render_redirect_banner(draft, entry, cx))
            .child(tabs)
            .child(
                div().flex().flex_1().min_h_0().min_w_0().child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(main),
                ),
            )
            .with_animation(
                ("response", number as usize),
                Animation::new(theme::motion_duration(220)).with_easing(ease_out_quint()),
                |pane, progress| pane.opacity(progress),
            )
            .into_any_element()
    }
}

fn render_waiting(started: std::time::Instant) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .child(spinner(px(26.0), theme::ACCENT))
        .child(div().text_sm().child("Waiting for a response…"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(format_duration(started.elapsed())),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child("Press Esc to cancel"),
        )
}

pub(super) fn meta(glyph: Icon, text: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(icon(glyph, px(15.0), theme::TEXT_DIM))
        .child(text)
}
