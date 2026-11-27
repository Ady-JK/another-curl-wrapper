use crate::ui::theme::rgb;
use acw::domain::{Comparison, HistoryEntry, ResponseSnapshot};
use acw::format::{format_delta_ms, format_duration};
use gpui::{FontWeight, div, prelude::*, px};

use super::response_pane::host_label;
use crate::app::AcwApp;
use crate::ui::theme;

impl AcwApp {
    /// What is known about the connection, and how this run compares with the last.
    pub(in crate::app) fn render_connection_panel(
        &self,
        entry: &HistoryEntry,
        response: &ResponseSnapshot,
        comparison: Option<Comparison>,
    ) -> impl IntoElement {
        let request = &entry.run.request;
        let connection = &entry.run.connection;

        let mut panel = div()
            .id("connection-panel")
            .map(|s| crate::ui::scroll_audit::observe(s, "connection-panel"))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .w_full()
            .h_full()
            .overflow_y_scroll()
            .gap_3()
            .p_4()
            .border_color(rgb(theme::BORDER))
            .child(heading("CONNECTION"))
            .child(fact("Host", host_label(&request.url), theme::TEXT))
            .child(fact("Method", request.method.to_string(), theme::TEXT))
            .child(fact("Protocol", response.http_version.clone(), theme::TEXT));

        if let Some(address) = connection.remote_addr {
            panel = panel.child(fact("Address", address.to_string(), theme::TEXT));
        }
        panel = panel.child(if connection.reused {
            fact("Connection", "Reused".to_owned(), theme::GOOD)
        } else {
            fact("Connection", "New".to_owned(), theme::TEXT)
        });
        if let Some(proxy) = &connection.proxy {
            panel = panel.child(fact("Proxy", proxy.clone(), theme::TEXT));
        }
        panel = match &connection.tls {
            Some(tls) => panel
                .child(fact("TLS", tls.version.clone(), theme::TEXT))
                .child(if tls.verified {
                    fact("Certificate", "Verified".to_owned(), theme::GOOD)
                } else {
                    fact("Certificate", "Not verified".to_owned(), theme::WARN)
                }),
            None => panel.child(fact(
                "TLS",
                "None (plain HTTP)".to_owned(),
                theme::TEXT_MUTED,
            )),
        };

        if let (true, Some(change)) = (self.show_compare, comparison) {
            panel = panel
                .child(div().h(px(1.0)).bg(rgb(theme::BORDER)))
                .child(heading("VS PREVIOUS RUN"))
                .child(delta_row(
                    "Total",
                    format!(
                        "{} → {}",
                        format_duration(change.before_total),
                        format_duration(change.after_total)
                    ),
                    change.total_delta_ms,
                ))
                .child(delta_row(
                    "Connecting",
                    String::new(),
                    change.setup_delta_ms,
                ))
                .child(delta_row("Waiting", String::new(), change.waiting_delta_ms))
                .child(delta_row(
                    "Download",
                    String::new(),
                    change.download_delta_ms,
                ))
                .child(
                    div()
                        .pt_1()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(change.verdict.sentence()),
                )
                .when(change.reuse_differs, |panel| {
                    panel.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("One run reused a connection and the other did not."),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("Server processing is not measured directly."),
                );
        }
        panel
    }
}

pub(super) fn heading(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .text_color(rgb(theme::TEXT_DIM))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

fn fact(label: &'static str, value: String, color: u32) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .justify_between()
        .gap_3()
        .text_sm()
        .child(div().text_color(rgb(theme::TEXT_MUTED)).child(label))
        .child(
            div()
                .font_family(theme::font_mono())
                .text_size(theme::editor_size())
                .text_color(rgb(color))
                .child(value),
        )
}

/// A comparison row. Faster is good (green); slower is a warning (amber).
fn delta_row(label: &'static str, detail: String, delta_ms: i64) -> impl IntoElement {
    let color = match delta_ms {
        0 => theme::TEXT_MUTED,
        change if change < 0 => theme::GOOD,
        _ => theme::WARN,
    };
    div()
        .flex()
        .items_baseline()
        .justify_between()
        .gap_3()
        .text_sm()
        .child(div().text_color(rgb(theme::TEXT_MUTED)).child(label))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_3()
                .child(
                    div()
                        .font_family(theme::font_mono())
                        .text_size(theme::editor_size())
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(detail),
                )
                .child(
                    div()
                        .font_family(theme::font_mono())
                        .text_size(theme::editor_size())
                        .text_color(rgb(color))
                        .child(format_delta_ms(delta_ms)),
                ),
        )
}
