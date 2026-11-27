use crate::ui::theme::rgb;
use gpui::{Animation, AnimationExt, Context, div, prelude::*, px};
use std::time::Duration;

use crate::app::{AcwApp, MainView};
use crate::ui::{
    components::chip,
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_sidebar(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.view_preferences.sidebar_collapsed && self.sidebar_motion.is_none() {
            return self.render_sidebar_rail(cx);
        }
        let extent = self.sidebar_extent(window.viewport_size().width.to_f64() as f32);
        let expanded = self.sidebar_width(window.viewport_size().width.to_f64() as f32) + 8.;
        let openness = ((extent - 44.) / (expanded - 44.).max(1.)).clamp(0., 1.);
        let sidebar = div()
            .id("workspace-sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .min_h_0()
            .w(px(self.sidebar_width(
                window.viewport_size().width.to_f64() as f32,
            )))
            .h_full()
            .bg(rgb(theme::BG_SIDEBAR))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .p_3()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("EXPLORER"),
                    )
                    .child(
                        crate::ui::components::icon_button("collapse-sidebar", Icon::Sidebar)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                    ),
            )
            .child(self.render_search(cx))
            .child(self.render_request_list(cx))
            .when(!self.history.is_empty(), |s| {
                let available = window.viewport_size().height.to_f64() as f32 - 230.;
                s.when(!self.view_preferences.history_collapsed, |s| {
                    s.child(self.render_resize_handle(
                        "history-resize",
                        acw::domain::layout::ResizeRegion::History,
                        available,
                        false,
                        true,
                        cx,
                    ))
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .min_h_0()
                        .when(!self.view_preferences.history_collapsed, |s| {
                            s.h(px(acw::domain::layout::ResizeRegion::History
                                .bounded(self.view_preferences.history_height, available)))
                        })
                        .child(self.render_recent_runs(cx)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.render_capture_row(cx)),
            )
            .child(
                crate::ui::components::menu_item("sidebar-settings", Icon::Gear, "Settings")
                    .border_0()
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
            .children(self.development_lab(cx));
        let content = div()
            .relative()
            .left(px((1. - openness) * -14.))
            .opacity(openness)
            .flex()
            .flex_none()
            .w(px(self.sidebar_width(
                window.viewport_size().width.to_f64() as f32,
            ) + 8.))
            .h_full()
            .min_h_0()
            .child(sidebar)
            .child(self.render_resize_handle(
                "sidebar-resize",
                acw::domain::layout::ResizeRegion::Sidebar,
                window.viewport_size().width.to_f64() as f32,
                true,
                false,
                cx,
            ));
        div()
            .relative()
            .flex()
            .flex_none()
            .h_full()
            .min_h_0()
            .w(px(self.sidebar_extent(
                window.viewport_size().width.to_f64() as f32,
            )))
            .overflow_hidden()
            .child(content)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(44.))
                    .opacity(1. - openness)
                    .when(openness >= 0.999, |s| s.invisible())
                    .child(self.render_sidebar_rail(cx)),
            )
            .into_any_element()
    }

    fn render_sidebar_rail(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(44.))
            .h_full()
            .items_center()
            .py_3()
            .gap_3()
            .bg(rgb(theme::BG_SIDEBAR))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .child(
                crate::ui::components::icon_button("expand-sidebar", Icon::Sidebar)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
            )
            .child(
                crate::ui::components::icon_button("rail-new", Icon::Plus)
                    .on_click(cx.listener(|this, _, window, cx| this.new_request(window, cx))),
            )
            .child(div().flex_1())
            .child(
                crate::ui::components::icon_button("rail-capture", Icon::Capture)
                    .on_click(cx.listener(|this, _, _, cx| this.open_capture(cx))),
            )
            .child(
                crate::ui::components::icon_button("rail-settings", Icon::Gear)
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
            .into_any_element()
    }

    /// The sidebar entry that opens the Capture view, with a live dot while the proxy runs.
    fn render_capture_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.view == MainView::Capture;
        let running = self.capture.running();
        div()
            .id("capture-row")
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.0))
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .text_color(rgb(theme::TEXT_MUTED))
            .when(selected, |row| {
                row.bg(rgb(theme::BG_ACTIVE)).text_color(rgb(theme::TEXT))
            })
            .when(!selected, |row| {
                row.hover(|style| style.bg(rgb(theme::BG_HOVER)))
            })
            .child(icon(Icon::Capture, px(16.0), theme::TEXT_MUTED))
            .child(div().flex_1().text_sm().child("Capture"))
            .child(if running {
                chip("On").into_any_element()
            } else {
                div().into_any_element()
            })
            .on_click(cx.listener(|this, _, _, cx| this.open_capture(cx)))
    }

    fn render_search(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("search-box")
            .flex()
            .items_center()
            .gap_2()
            .h(px(34.0))
            .px_3()
            .rounded_lg()
            .bg(rgb(theme::BG_INPUT))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .child(icon(Icon::Search, px(14.0), theme::TEXT_DIM))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child("⌘F"))
            .on_click(cx.listener(|this, _, window, cx| this.focus_search(window, cx)))
    }
}

/// A rotating arc, used wherever something is in progress.
pub(super) fn spinner(size: gpui::Pixels, color: u32) -> impl IntoElement {
    use gpui::{Transformation, percentage};

    let glyph = icon(Icon::Spinner, size, color);
    if theme::reduced_motion() {
        return glyph.into_any_element();
    }
    glyph
        .with_animation(
            "spinner",
            Animation::new(Duration::from_millis(900)).repeat(),
            |spinner, progress| {
                spinner.with_transformation(Transformation::rotate(percentage(progress)))
            },
        )
        .into_any_element()
}
