use crate::ui::theme::rgb;
use gpui::{Context, FontWeight, div, prelude::*, px};

use crate::app::AcwApp;
use crate::ui::{
    components::{dot, empty_state, icon_button, primary_button, secondary_button},
    icons::Icon,
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_capture(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let capture = &self.capture;

        let status = if let Some(addr) = capture.addr {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(dot(theme::GOOD, 8.0))
                .child(div().text_sm().child("Proxy on"))
                .child(
                    div()
                        .font_family(theme::font_mono())
                        .text_size(theme::editor_size())
                        .child(addr.to_string()),
                )
                .into_any_element()
        } else if capture.starting {
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT_MUTED))
                .child("Starting…")
                .into_any_element()
        } else {
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT_MUTED))
                .child("Proxy off")
                .into_any_element()
        };

        let mut actions = div().flex().items_center().gap_2();
        if !capture.entries.is_empty() {
            actions = actions.child(
                secondary_button("capture-clear", "Clear")
                    .on_click(cx.listener(|this, _, _, cx| this.clear_capture(cx))),
            );
        }
        actions = actions.child(if capture.running() {
            secondary_button("capture-stop", "Stop")
                .text_color(rgb(theme::BAD))
                .on_click(cx.listener(|this, _, _, cx| this.stop_capture(cx)))
                .into_any_element()
        } else {
            primary_button("capture-start", "Start", None)
                .on_click(cx.listener(|this, _, _, cx| this.start_capture(cx)))
                .into_any_element()
        });

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .min_h(px(56.0))
            .flex_wrap()
            .py_2()
            .px_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Capture"),
                    )
                    .child(status),
            )
            .child(actions);

        let mut notes = div().flex().flex_col().gap_1().px_4().pb_3();
        if let Some(command) = self.capture_proxy_command() {
            notes = notes.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .font_family(theme::font_mono())
                            .text_size(theme::editor_size())
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(command),
                    )
                    .child(icon_button("capture-copy-command", Icon::Copy).on_click(
                        cx.listener(|this, _, _, cx| this.copy_capture_proxy_command(cx)),
                    )),
            );
        }
        notes = notes.child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child("Plain HTTP is recorded in full. HTTPS is encrypted, so only its host, size, and time are shown. Captures stay in memory and are never saved."),
        );
        if let Some(error) = &capture.error {
            notes = notes.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::BAD))
                    .child(error.clone()),
            );
        }

        let body = if capture.entries.is_empty() {
            let (title, detail) = if capture.running() {
                (
                    "Waiting for traffic",
                    "Point a program's HTTP proxy at the address above and use it.",
                )
            } else {
                (
                    "Capture is off",
                    "Start the proxy, then point a program's HTTP proxy at it to see its plain-HTTP requests here.",
                )
            };
            empty_state(Icon::Capture, title, Some(detail)).into_any_element()
        } else {
            let stacked = self.capture_stacked();
            let available = if stacked {
                window.viewport_size().height.to_f64() as f32 - 220.
            } else {
                self.main_width(window) - 8.
            };
            let region = if stacked {
                acw::domain::layout::ResizeRegion::CaptureHeight
            } else {
                acw::domain::layout::ResizeRegion::CaptureWidth
            };
            let size = region.bounded(
                if stacked {
                    self.view_preferences.capture_height
                } else {
                    self.view_preferences.capture_width
                },
                available,
            );
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .when(stacked, |s| s.flex_col())
                .child(self.render_capture_list(cx))
                .when(capture.selected_entry().is_some(), |s| {
                    s.child(self.render_resize_handle(
                        "capture-detail-resize",
                        region,
                        available,
                        !stacked,
                        true,
                        cx,
                    ))
                })
                .children(capture.selected_entry().map(|entry| {
                    div()
                        .flex()
                        .flex_none()
                        .min_h_0()
                        .min_w_0()
                        .when(stacked, |s| s.h(px(size)).w_full())
                        .when(!stacked, |s| s.w(px(size)).h_full())
                        .child(self.render_capture_detail(entry, cx))
                }))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(rgb(theme::BG_PANEL))
            .child(header)
            .child(notes)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .child(body),
            )
    }
}
