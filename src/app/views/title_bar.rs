//! Compact native chrome. All content surfaces below it remain opaque.
use super::window_frame::chrome;
use crate::{
    app::AcwApp,
    ui::{
        components::icon_button,
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, FontWeight, WindowControlArea, div, prelude::*, px};

impl AcwApp {
    /// All platforms use the same app-owned controls.
    pub(in crate::app) fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        chrome()
            .gap_3()
            .child(self.render_window_controls(cx))
            .child(
                div()
                    .window_control_area(WindowControlArea::Drag)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("ACW"),
            )
            .child(separator())
            .child(
                div()
                    .id("back-to-projects")
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(34.))
                    .px_2()
                    .rounded_lg()
                    .min_w_0()
                    .max_w(px(360.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                    .child(icon(Icon::Projects, px(17.), theme::TEXT_MUTED))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.project_name().to_owned()),
                    )
                    .child(icon(Icon::ChevronDown, px(13.), theme::TEXT_DIM))
                    .on_click(cx.listener(|this, _, _, cx| this.leave_project(cx))),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .id("open-environments")
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .px_3()
                    .rounded_lg()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::BORDER_STRONG))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                    .max_w(px(240.))
                    .child(div().size(px(6.)).rounded_full().bg(rgb(
                        if self.selected_environment().is_some() {
                            theme::GOOD
                        } else {
                            theme::TEXT_DIM
                        },
                    )))
                    .child(
                        div().text_sm().truncate().min_w_0().child(
                            self.selected_environment()
                                .map_or("No environment", |e| e.name.as_str())
                                .to_owned(),
                        ),
                    )
                    .child(icon(Icon::ChevronDown, px(12.), theme::TEXT_DIM))
                    .on_click(cx.listener(|this, _, w, cx| this.open_environment_picker(w, cx))),
            )
            .child(separator())
            .child(
                div().flex().items_center().gap_1().child(
                    icon_button("open-actions", Icon::More)
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .size(px(32.))
                        .on_click(cx.listener(|this, _, w, cx| this.open_actions(w, cx))),
                ),
            )
    }
    pub(in crate::app) fn render_settings_header(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        chrome()
            .gap_4()
            .child(self.render_window_controls(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        icon_button("settings-back", Icon::Back)
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .size(px(32.))
                            .on_click(cx.listener(|this, _, _, cx| this.close_app_settings(cx))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(if self.projects.active.is_none() {
                                "Back to Projects".to_owned()
                            } else {
                                format!("Back to {}", self.project_name())
                            }),
                    ),
            )
            .child(
                div()
                    .window_control_area(WindowControlArea::Drag)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Settings"),
            )
            .child(
                div()
                    .window_control_area(WindowControlArea::Drag)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_end()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(self.save_status()),
            )
    }
}
fn separator() -> gpui::Div {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(20.))
        .bg(rgb(theme::BORDER_STRONG))
}
