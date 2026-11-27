use crate::ui::theme::rgb;
use acw::capture::CaptureEntry;
use acw::domain::Method;
use acw::format::{format_duration, format_size};
use gpui::{Context, div, prelude::*, px};

use crate::app::AcwApp;
use crate::ui::{
    components::chip,
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    pub(super) fn render_capture_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        gpui::uniform_list(
            "capture-list",
            self.capture.entries.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|index| {
                        let entry = this.capture.entries.iter().rev().nth(index)?;
                        let id = entry.id();
                        let selected = this.capture.selected == Some(id);

                        let (method, method_color, label, status, status_color, time) = match entry
                        {
                            CaptureEntry::Exchange(exchange) => {
                                let method_color = Method::parse(&exchange.method)
                                    .map(theme::method_color)
                                    .unwrap_or(theme::TEXT_MUTED);
                                let (status, status_color) = match exchange.status {
                                    Some(code) => (code.to_string(), theme::status_color(code)),
                                    None => ("ERR".to_owned(), theme::BAD),
                                };
                                (
                                    exchange.method.clone(),
                                    method_color,
                                    format!("{}{}", exchange.host(), url_path(&exchange.url)),
                                    status,
                                    status_color,
                                    format_duration(exchange.duration),
                                )
                            }
                            CaptureEntry::Tunnel(tunnel) => (
                                "CONNECT".to_owned(),
                                theme::TEXT_MUTED,
                                format!("{}:{}", tunnel.host, tunnel.port),
                                format_size((tunnel.bytes_up + tunnel.bytes_down) as usize),
                                theme::TEXT_MUTED,
                                format_duration(tunnel.duration),
                            ),
                        };

                        Some(
                            div()
                                .id(("capture-row", id as usize))
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap_3()
                                .h(px(34.0))
                                .px_4()
                                .border_b_1()
                                .border_color(rgb(theme::BORDER))
                                .cursor_pointer()
                                .text_sm()
                                .when(selected, |row| row.bg(rgb(theme::BG_ACTIVE)))
                                .when(!selected, |row| {
                                    row.hover(|style| style.bg(rgb(theme::BG_HOVER)))
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(64.0))
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(rgb(method_color))
                                        .child(method),
                                )
                                .when(matches!(entry, CaptureEntry::Tunnel(_)), |row| {
                                    row.child(icon(Icon::Lock, px(13.0), theme::TEXT_DIM))
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(label),
                                )
                                .when(matches!(entry, CaptureEntry::Tunnel(_)), |row| {
                                    row.child(chip("encrypted"))
                                })
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(64.0))
                                        .text_color(rgb(status_color))
                                        .child(status),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px(70.0))
                                        .text_right()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(time),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.select_capture(id, cx)),
                                ),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .map(|list| crate::ui::scroll_audit::uniform(list, "capture-list"))
        .flex_1()
        .min_h_0()
    }
}

fn url_path(url: &str) -> String {
    url::Url::parse(url)
        .map(|parsed| match parsed.query() {
            Some(query) => format!("{}?{query}", parsed.path()),
            None => parsed.path().to_owned(),
        })
        .unwrap_or_default()
}
