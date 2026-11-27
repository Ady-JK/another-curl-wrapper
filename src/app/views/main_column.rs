use crate::ui::theme::rgb;
use crate::{
    app::{AcwApp, MainView},
    ui::theme,
};
use acw::domain::layout::PaneLayout;
use gpui::{Context, Window, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_main(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full();
        if self.view == MainView::Capture {
            return column.child(self.render_capture(window, cx));
        }
        let column = column.child(self.render_tab_bar(window, cx));
        if self.open_tabs.is_empty() || self.projects.overview {
            return column.child(self.render_collection_overview(cx));
        }
        let available = px(self.main_width(window));
        let horizontal = self.workbench_layout(available.to_f64() as f32) == PaneLayout::SideBySide;
        let preferences = &self.view_preferences;
        let request_width = preferences.bounded_width(available.to_f64() as f32 - 8.);
        let request_height = self
            .request_height
            .min((window.viewport_size().height - px(358.)).max(px(190.)));
        let mut panes = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(!horizontal, |s| s.flex_col());
        if !preferences.request_collapsed {
            let request = div()
                .flex()
                .flex_col()
                .min_h_0()
                .min_w_0()
                .when(!preferences.response_collapsed, |s| {
                    if horizontal {
                        s.flex_none().w(px(request_width))
                    } else {
                        s.flex_none().h(request_height)
                    }
                })
                .when(preferences.response_collapsed, |s| s.flex_1())
                .child(self.scroll_region(crate::app::scroll_regions::Kind::Request, window));
            panes = panes.child(request);
        }
        if !preferences.request_collapsed && !preferences.response_collapsed {
            panes = panes.child(self.render_resize_handle(
                "request-response-resize",
                if horizontal {
                    acw::domain::layout::ResizeRegion::RequestWidth
                } else {
                    acw::domain::layout::ResizeRegion::RequestHeight
                },
                if horizontal {
                    self.main_width(window) - 8.
                } else {
                    window.viewport_size().height.to_f64() as f32 - 150.
                },
                horizontal,
                false,
                cx,
            ));
        }
        if !preferences.response_collapsed {
            panes =
                panes.child(self.scroll_region(crate::app::scroll_regions::Kind::Response, window));
        }
        column.child(self.render_pane_toolbar(cx)).child(panes)
    }
    fn render_pane_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::ui::{components::icon_button, icons::Icon};
        let p = &self.view_preferences;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(32.))
            .px_3()
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(self.active_draft().label(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        icon_button("collapse-request", Icon::RequestPane)
                            .when(p.request_collapsed, |s| s.bg(rgb(theme::BG_ACTIVE)))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_request_pane(cx))),
                    )
                    .child(
                        icon_button("collapse-response", Icon::ResponsePane)
                            .when(p.response_collapsed, |s| s.bg(rgb(theme::BG_ACTIVE)))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_response_pane(cx))),
                    )
                    .child(div().w(px(1.)).h(px(16.)).my_1().bg(rgb(theme::BORDER)))
                    .child(
                        icon_button("layout-split", Icon::Split)
                            .when(p.layout == PaneLayout::SideBySide, |s| {
                                s.bg(rgb(theme::BG_ACTIVE))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_layout(PaneLayout::SideBySide, cx)
                            })),
                    )
                    .child(
                        icon_button("layout-stack", Icon::Stack)
                            .when(p.layout == PaneLayout::Stacked, |s| {
                                s.bg(rgb(theme::BG_ACTIVE))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_layout(PaneLayout::Stacked, cx)
                            })),
                    ),
            )
    }
}
