use crate::ui::theme::rgb;

use acw::domain::{Method, RunError};
use gpui::{
    Animation, AnimationExt, Context, FontWeight, Window, deferred, div, ease_out_quint,
    prelude::*, px, relative,
};

use super::sidebar::spinner;
use crate::app::AcwApp;
use crate::app::request::{RequestDraft, RequestTab, RowKind};
use crate::ui::{
    components::{empty_state, primary_button, secondary_button, tab},
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_request_pane(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let draft = self.active_draft();
        let id = draft.id;
        let selected = draft.request_tab;

        let mut tabs = div()
            .id("request-editor-tabs")
            .map(|s| crate::ui::scroll_audit::observe(s, "request-editor-tabs"))
            .overflow_x_scroll()
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .border_b_1()
            .border_color(rgb(theme::BORDER));
        for tab_kind in RequestTab::ALL {
            let badge = match tab_kind {
                RequestTab::Params => Some(draft.active_count(RowKind::Param, cx)),
                RequestTab::Headers => Some(draft.active_count(RowKind::Header, cx)),
                _ => None,
            };
            tabs = tabs.child(
                tab(
                    ("request-tab", tab_kind as usize),
                    tab_kind.label(),
                    tab_kind == selected,
                    badge,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.set_request_tab(id, tab_kind, cx)),
                ),
            );
        }

        let content = match selected {
            RequestTab::Params
                if draft.url.read(cx).text().is_empty() && draft.params.is_empty() =>
            {
                self.render_request_welcome(cx).into_any_element()
            }
            RequestTab::Params => self
                .render_kv_table(draft, RowKind::Param, window, cx)
                .into_any_element(),
            RequestTab::Headers => self
                .render_kv_table(draft, RowKind::Header, window, cx)
                .into_any_element(),
            RequestTab::Auth => self.render_auth_tab(draft, cx).into_any_element(),
            RequestTab::Settings => self.render_settings_tab(draft, cx).into_any_element(),
            RequestTab::Body => self.render_body_editor(draft, cx).into_any_element(),
            RequestTab::Curl => self.render_curl(draft, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(rgb(theme::BG_PANEL))
            .child(self.render_url_row(draft, window, cx))
            .child(tabs)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(content)
                    .with_animation(
                        ("request-content", selected as usize),
                        Animation::new(theme::motion_duration(160)).with_easing(ease_out_quint()),
                        |content, progress| content.opacity(progress),
                    ),
            )
    }

    fn render_url_row(
        &self,
        draft: &RequestDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;
        let focused = draft.url.read(cx).is_focused(window);
        let sending = draft.in_flight.is_some();

        let action = if sending {
            div()
                .id("cancel")
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(theme::input_height())
                .px_4()
                .rounded_lg()
                .bg(rgb(theme::BAD_SOFT))
                .text_color(rgb(theme::BAD))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .active(|style| style.opacity(0.85))
                .child(spinner(px(14.0), theme::BAD))
                .child("Cancel")
                .child(div().text_xs().opacity(0.7).child("Esc"))
                .on_click(cx.listener(|this, _, _, cx| this.cancel_active(cx)))
                .into_any_element()
        } else {
            primary_button(
                "send",
                "Send",
                self.view_preferences.keyboard_hints.then_some("⌘↵"),
            )
            .h(theme::input_height())
            .on_click(cx.listener(|this, _, _, cx| this.send_active(cx)))
            .into_any_element()
        };

        let mut row = div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .child(self.render_method_picker(draft, cx))
                    .child(
                        div()
                            .id("url-box")
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .h(theme::input_height())
                            .px_3()
                            .rounded_lg()
                            .bg(rgb(theme::BG_INPUT))
                            .border_1()
                            .border_color(rgb(if focused {
                                theme::ACCENT
                            } else {
                                theme::BORDER_STRONG
                            }))
                            .child(div().flex_1().min_w_0().child(draft.url.clone()))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.focus_url(window, cx)),
                            ),
                    )
                    .child(action),
            )
            .child(self.render_progress(sending));

        if let Some(message) = &draft.error {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .pb_2()
                    .text_xs()
                    .text_color(rgb(theme::BAD))
                    .child(icon(Icon::Alert, px(13.0), theme::BAD))
                    .child(message.clone()),
            );
        }
        let _ = id;
        row
    }

    /// A thin bar that sweeps across while a request is in flight.
    fn render_progress(&self, active: bool) -> impl IntoElement {
        let track = div().relative().h(px(2.0)).w_full().overflow_hidden();
        if !active {
            return track.into_any_element();
        }
        if theme::reduced_motion() {
            return track
                .child(div().h_full().w(relative(0.3)).bg(rgb(theme::ACCENT)))
                .into_any_element();
        }
        track
            .child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(relative(0.3))
                    .rounded_full()
                    .bg(rgb(theme::ACCENT))
                    .with_animation(
                        "progress-sweep",
                        Animation::new(std::time::Duration::from_millis(1100)).repeat(),
                        |bar, progress| bar.left(relative(-0.3 + 1.3 * progress)),
                    ),
            )
            .into_any_element()
    }

    fn render_method_picker(
        &self,
        draft: &RequestDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;
        let method = draft.method;

        let mut picker = div().relative().flex_none().child(
            div()
                .id("method-button")
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .w(px(112.0))
                .h(theme::input_height())
                .px_3()
                .rounded_lg()
                .bg(rgb(theme::BG_INPUT))
                .border_1()
                .border_color(rgb(theme::BORDER_STRONG))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::BG_HOVER)))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::method_color(method)))
                        .child(method.as_str()),
                )
                .child(icon(Icon::ChevronDown, px(14.0), theme::TEXT_MUTED))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.method_menu_open = !this.method_menu_open;
                    cx.notify();
                })),
        );

        if self.method_menu_open {
            let mut menu = div()
                .absolute()
                .top(px(46.0))
                .left_0()
                .w(px(150.0))
                .p_1()
                .rounded_lg()
                .bg(rgb(theme::BG_RAISED))
                .border_1()
                .border_color(rgb(theme::BORDER_STRONG))
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.method_menu_open = false;
                    cx.notify();
                }));
            for (index, option) in Method::ALL.into_iter().enumerate() {
                menu = menu.child(
                    div()
                        .id(("method-option", index))
                        .flex()
                        .items_center()
                        .h(px(30.0))
                        .px_3()
                        .rounded_md()
                        .cursor_pointer()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::method_color(option)))
                        .hover(|style| style.bg(rgb(theme::BG_HOVER)))
                        .child(option.as_str())
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_method(id, option, cx)),
                        ),
                );
            }
            picker = picker.child(deferred(menu).with_priority(1));
        }
        picker
    }

    fn render_body_editor(&self, draft: &RequestDraft, cx: &mut Context<Self>) -> impl IntoElement {
        if !draft.method.allows_body() && draft.body.read(cx).text().is_empty() {
            return empty_state(
                Icon::File,
                format!("{} requests have no body", draft.method),
                Some("Choose POST, PUT, PATCH, or DELETE to send a body."),
            )
            .into_any_element();
        }

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_4()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Request body"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                secondary_button(
                                    "format-json",
                                    if self.body_format.pending == Some(draft.id) {
                                        "Formatting…"
                                    } else {
                                        "Format JSON"
                                    },
                                )
                                .border_0()
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.format_request_body(cx)),
                                ),
                            )
                            .when(
                                self.body_format
                                    .undo
                                    .as_ref()
                                    .is_some_and(|(id, _, _)| *id == draft.id),
                                |s| {
                                    s.child(
                                        secondary_button("undo-format-json", "Undo format")
                                            .border_0()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.undo_body_format(cx)
                                            })),
                                    )
                                },
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .child(draft.body.clone()),
            )
            .into_any_element()
    }
}

/// Plain-language explanation of why a request produced no response.
pub(super) fn explain_failure(error: &RunError, host: &str) -> (String, String) {
    match error {
        RunError::Timeout => (
            "The request timed out".to_owned(),
            format!("{host} did not answer in time."),
        ),
        RunError::Connect(detail) => {
            // The Test lab host is the usual target, so say exactly what to run.
            let test_server_host = &acw::checks::TEST_LAB_BASE_URL["http://".len()..];
            let hint = if host == test_server_host {
                "\nThe test server is not running. Start it with make server."
            } else {
                ""
            };
            (
                format!("Could not connect to {host}"),
                format!("{detail}{hint}"),
            )
        }
        RunError::Dns(detail) => (
            "Could not find that host".to_owned(),
            format!("{detail}\nCheck the spelling, and your network or VPN connection."),
        ),
        RunError::Tls(detail) => (
            "The secure connection failed".to_owned(),
            format!(
                "{detail}\nIf you trust this server, turn off certificate verification for this request in its settings."
            ),
        ),
        RunError::Proxy(detail) => ("The proxy could not connect".to_owned(), detail.clone()),
        RunError::Failed(detail) => ("The request failed".to_owned(), detail.clone()),
        RunError::BodyTooLarge { limit, decoded } => (
            "Response body limit reached".to_owned(),
            format!(
                "The {} body exceeds {}. Increase the response limit in request Settings if needed.",
                if *decoded { "decoded" } else { "received" },
                acw::format::format_size(*limit)
            ),
        ),
    }
}
