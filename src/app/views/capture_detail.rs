use crate::ui::theme::rgb;
use acw::capture::{CaptureEntry, CapturedExchange, CapturedTunnel};
use acw::format::{format_duration, format_size};
use gpui::{Context, FontWeight, div, prelude::*, px};

use crate::app::AcwApp;
use crate::app::capture::CaptureTab;
use crate::ui::{
    components::{primary_button, secondary_button, tab},
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    pub(super) fn render_capture_detail(
        &self,
        entry: &CaptureEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let content = match entry {
            CaptureEntry::Exchange(exchange) => {
                self.render_exchange_detail(exchange, cx).into_any_element()
            }
            CaptureEntry::Tunnel(tunnel) => render_tunnel_detail(tunnel).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h_full()
            .border_l_1()
            .border_color(rgb(theme::BORDER))
            .child(content)
    }

    fn render_exchange_detail(
        &self,
        exchange: &CapturedExchange,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = exchange.id;
        let reveal = self.capture.reveal;
        let tab_now = self.capture.tab;

        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .p_3()
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(theme::font_mono())
                    .text_size(theme::editor_size())
                    .child(format!("{} {}", exchange.method, exchange.url)),
            )
            .child(
                primary_button("capture-replay", "Replay", None)
                    .on_click(cx.listener(move |this, _, _, cx| this.replay_capture(id, cx))),
            );

        let tabs = div()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_5()
                    .child(
                        tab(
                            "capture-tab-request",
                            "Request",
                            tab_now == CaptureTab::Request,
                            None,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_capture_tab(CaptureTab::Request, cx)
                        })),
                    )
                    .child(
                        tab(
                            "capture-tab-response",
                            "Response",
                            tab_now == CaptureTab::Response,
                            None,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_capture_tab(CaptureTab::Response, cx)
                        })),
                    ),
            )
            .child(
                secondary_button(
                    "capture-reveal",
                    if reveal {
                        "Hide secrets"
                    } else {
                        "Show secrets"
                    },
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_capture_reveal(cx))),
            );

        let rows = self
            .capture
            .preview
            .rows(exchange, tab_now, reveal, self.capture.revision);
        let count = rows.len();
        let main = (self.viewport_width - self.sidebar_extent(self.viewport_width)).max(1.);
        let width = if self.capture_stacked() {
            main
        } else {
            acw::domain::layout::ResizeRegion::CaptureWidth
                .bounded(self.view_preferences.capture_width, main - 8.)
        };
        let key =
            crate::app::virtual_lists::hash((id, tab_now as u8, reveal, self.capture.revision));
        let state = self
            .lists
            .state("capture-message", key, count, width, 0, || {
                vec![None; count]
            });
        let panel = gpui::list(state, move |index, _window, _| {
            #[cfg(debug_assertions)]
            if crate::ui::scroll_audit::enabled() {
                assert_eq!(
                    _window.text_style().font_size.to_pixels(_window.rem_size()),
                    theme::editor_size(),
                    "capture editor font size"
                );
                assert_eq!(
                    _window.text_style().font().family,
                    theme::font_mono(),
                    "capture editor font family"
                );
            }
            use crate::app::capture_preview::MessageRow;
            match &rows[index] {
                MessageRow::Header(name, value) => div()
                    .w_full()
                    .flex()
                    .gap_3()
                    .pb_1()
                    .child(
                        div()
                            .flex_none()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(name.clone()),
                    )
                    .child(div().min_w_0().overflow_hidden().child(value.clone()))
                    .into_any_element(),
                MessageRow::Text(text, color, heading) => div()
                    .w_full()
                    .pb_1()
                    .when(*heading, |s| s.pt_3().text_xs())
                    .text_color(rgb(*color))
                    .child(text.clone())
                    .into_any_element(),
            }
        })
        .flex_1()
        .min_h_0();

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(title)
            .child(tabs)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .font_family(theme::font_mono())
                    .text_size(theme::editor_size())
                    .line_height(theme::editor_line_height())
                    .child(panel),
            )
    }
}
fn render_tunnel_detail(tunnel: &CapturedTunnel) -> impl IntoElement {
    let fact = |label: &'static str, value: String| {
        div()
            .flex()
            .gap_4()
            .text_sm()
            .child(
                div()
                    .flex_none()
                    .w(px(90.0))
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(label),
            )
            .child(
                div()
                    .font_family(theme::font_mono())
                    .text_size(theme::editor_size())
                    .child(value),
            )
    };

    let mut facts = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(Icon::Lock, px(15.0), theme::TEXT_DIM))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Encrypted tunnel"),
                ),
        )
        .child(fact("Host", tunnel.host.clone()))
        .child(fact("Port", tunnel.port.to_string()))
        .child(fact("Sent", format_size(tunnel.bytes_up as usize)))
        .child(fact("Received", format_size(tunnel.bytes_down as usize)))
        .child(fact("Duration", format_duration(tunnel.duration)));
    if let Some(error) = &tunnel.error {
        facts = facts.child(
            div()
                .text_sm()
                .text_color(rgb(theme::BAD))
                .child(error.clone()),
        );
    }
    facts.child(
        div()
            .pt_2()
            .text_xs()
            .text_color(rgb(theme::TEXT_MUTED))
            .child("The content is encrypted end to end, so ACW cannot show it. Only the destination, size, and time are known."),
    )
}
