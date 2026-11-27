use crate::ui::theme::rgb;
use gpui::{Animation, AnimationExt, Context, MouseButton, div, ease_out_quint, prelude::*, px};

use crate::app::AcwApp;
use crate::ui::{
    components::icon_button,
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_tab_bar(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let data = self
            .open_tabs
            .iter()
            .filter_map(|id| {
                self.draft(*id)
                    .map(|d| (*id, d.label(cx), d.method.as_str().to_owned()))
            })
            .collect();
        let visible = self.tab_strip.prepare(
            &self.projects.active,
            data,
            self.active,
            (self.main_width(window) - 64.).max(1.),
            window,
        );
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::existing("request-tabs", visible.scroll.clone());
        let mut tabs = div()
            .id("request-tabs")
            .track_scroll(&visible.scroll)
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .items_center()
            .gap_0()
            .h_full()
            .child(div().flex_none().w(px(visible.left)).h(px(1.)));

        for index in visible.range.clone() {
            let id = visible.ids[index];
            let Some(draft) = self.draft(id) else {
                continue;
            };
            let active = id == self.active && self.view == crate::app::MainView::Requests;
            let method = draft.method;
            let path = draft.label(cx);
            let closable = true;
            let drag = crate::app::tab_tools::TabDrag {
                project: self.projects.active.clone().unwrap_or_default(),
                id,
                label: path.clone(),
            };

            let tab = div()
                .id(("tab", id as usize))
                .group("tab")
                .flex_none()
                .w(px(visible.widths[index] - 4.))
                .mr_1()
                .flex()
                .items_center()
                .gap_2()
                .h(px(34.0))
                .pl_3()
                .pr_2()
                .rounded_lg()
                .cursor_pointer()
                .text_sm()
                .when(active, |tab| {
                    tab.bg(rgb(theme::BG_PANEL))
                        .border_t_1()
                        .border_x_1()
                        .border_color(rgb(theme::BORDER_STRONG))
                })
                .when(!active, |tab| {
                    tab.text_color(rgb(theme::TEXT_MUTED))
                        .hover(|style| style.bg(rgb(theme::BG_HOVER)))
                })
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(rgb(theme::method_color(method)))
                        .child(method.as_str()),
                )
                .child(
                    div()
                        .max_w(px(160.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(path),
                )
                .child(
                    div()
                        .id(("tab-close", id as usize))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(20.0))
                        .rounded_md()
                        .when(!closable, |close| close.invisible())
                        .hover(|style| style.bg(rgb(theme::BG_ACTIVE)))
                        .child(icon(Icon::Close, px(12.0), theme::TEXT_MUTED))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.close_tab(id, cx);
                        })),
                )
                .on_drag(drag, |d: &crate::app::tab_tools::TabDrag, _, _, cx| {
                    cx.new(|_| d.clone())
                })
                .drag_over::<crate::app::tab_tools::TabDrag>(|s, _, _, _| {
                    s.border_l_2().border_color(rgb(theme::ACCENT))
                })
                .on_drop(
                    cx.listener(move |this, d: &crate::app::tab_tools::TabDrag, _, cx| {
                        this.reorder_open_tab(d, id, cx)
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, w, cx| this.open_tab_menu(id, w, cx)),
                )
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_tab(id, cx);
                    }),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_request(id, cx)));
            let tab = if let Some((_, generation)) =
                self.tab_entry.filter(|(entering, _)| *entering == id)
            {
                tab.with_animation(
                    ("tab-entry", generation as usize),
                    Animation::new(theme::motion_duration(180)).with_easing(ease_out_quint()),
                    |tab, t| {
                        tab.opacity(t).ml(px(if theme::reduced_motion() {
                            0.
                        } else {
                            (1. - t) * 8.
                        }))
                    },
                )
                .into_any_element()
            } else {
                tab.into_any_element()
            };
            tabs = tabs.child(tab);
        }

        tabs = tabs.child(div().flex_none().w(px(visible.right)).h(px(1.)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(46.0))
            .w_full()
            .px_3()
            .bg(rgb(theme::BG_WINDOW))
            .border_b_1()
            .border_color(rgb(theme::BORDER_STRONG))
            .child(tabs)
            .child(
                div().pb(px(5.0)).child(
                    icon_button("tab-new", Icon::Plus)
                        .on_click(cx.listener(|this, _, window, cx| this.new_request(window, cx))),
                ),
            )
    }
}
