//! Paint only visible rows, using one styled text element per JSON line.
use crate::app::AcwApp;
use crate::ui::theme::{rgb, rgba};
use crate::ui::{
    components::{empty_state, icon_button, secondary_button},
    icons::{Icon, icon},
    theme,
};
use acw::format::{BodyKind, BodyPresentation, DocumentRow};
use gpui::{Context, MouseButton, div, prelude::*, px, uniform_list};
use std::sync::Arc;
impl AcwApp {
    pub(in crate::app) fn render_response_body(
        &self,
        shown: Option<Arc<BodyPresentation>>,
        run: u64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::existing_uniform("response-body", self.body_scroll.clone());
        let Some(body) = shown else {
            return empty_state(Icon::File, "No body to show", None).into_any_element();
        };
        let tools = self.render_body_tools(body.kind, cx);
        let decoding = self.render_body_decoding(run);
        if matches!(body.kind, BodyKind::Empty | BodyKind::Binary) {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .child(tools)
                .children(decoding)
                .child(empty_state(
                    Icon::File,
                    if body.kind == BodyKind::Empty {
                        "The response has no body".to_owned()
                    } else {
                        body.lines.first().cloned().unwrap_or_default()
                    },
                    (body.kind == BodyKind::Binary).then_some(
                        "Choose Raw to inspect bytes, or Save to keep the original body.",
                    ),
                ))
                .into_any_element();
        }
        let total = body.row_count() + usize::from(body.hidden_bytes > 0);
        let start = self.body_navigation.rows.start;
        let count = self.body_navigation.rows.len();
        let matches = self.find_matches(cx);
        let current = matches.get(self.find_current).map(|m| m.line);
        let found = self.body_search.lines.clone();
        let show_cursor = self.vim || self.find_open;
        let cursor = self.body_cursor;
        let width = self.body_navigation.width;
        let gutter = px((total.max(1).ilog10() + 1).max(4) as f32
            * theme::editor_size().to_f64() as f32
            * 0.7
            + 20.);
        let offset = self.body_scroll.0.borrow().base_handle.offset();
        let main_width = self.viewport_width - self.sidebar_extent(self.viewport_width);
        let visible_width = if self.workbench_layout(main_width)
            == acw::domain::layout::PaneLayout::SideBySide
            && !self.view_preferences.request_collapsed
        {
            main_width - self.view_preferences.bounded_width(main_width - 8.) - 8.
        } else {
            main_width
        };
        let crop = self.body_navigation.glyph_width.map(|advance| {
            let start = (((-offset.x - gutter).max(px(0.))).to_f64() / advance.to_f64())
                .floor()
                .max(0.) as usize;
            super::body_line::PaintWindow {
                start: start.saturating_sub(4),
                columns: (visible_width as f64 / advance.to_f64()).ceil() as usize + 12,
                advance,
            }
        });
        let width = width.max(px(visible_width));
        let list_body = body.clone();
        let row_cache = self.body_navigation.cache.clone();
        #[cfg(debug_assertions)]
        let metrics = self.body_navigation.metrics.clone();
        let list = uniform_list(
            (
                "body-lines",
                run.wrapping_mul(1024).wrapping_add(theme::font_revision()) as usize,
            ),
            count,
            move |range, _, _| {
                #[cfg(debug_assertions)]
                let began = std::time::Instant::now();
                let first = start + range.start;
                let end = start + range.end;
                let mut rows = row_cache
                    .borrow_mut()
                    .rows(&list_body, first..end)
                    .into_iter();
                let elements = (first..end)
                    .map(|index| {
                        let row = rows.next().unwrap_or_else(|| DocumentRow {
                            text: format!(
                                "… {} more binary bytes not shown; Save keeps all originals",
                                list_body.hidden_bytes
                            ),
                            spans: Vec::new(),
                            continued: false,
                        });
                        #[cfg(debug_assertions)]
                        {
                            let mut m = metrics.borrow_mut();
                            for (_, kind) in &row.spans {
                                m.kinds |= 1 << (*kind as u8);
                            }
                        }
                        super::body_line::body_line(
                            row,
                            index,
                            gutter,
                            width,
                            crop,
                            found.contains(&index),
                            current == Some(index),
                            show_cursor && cursor == index,
                        )
                    })
                    .collect::<Vec<_>>();
                #[cfg(debug_assertions)]
                {
                    let mut m = metrics.borrow_mut();
                    m.max_rows = m.max_rows.max(end - first);
                    m.last_range = first..end;
                    if m.samples.len() < 4096 {
                        m.samples.push(began.elapsed().as_secs_f64() * 1000.);
                    }
                }
                elements
            },
        )
        .map(|list| crate::ui::scroll_audit::decorate(list, "response-body"))
        .with_horizontal_sizing_behavior(gpui::ListHorizontalSizingBehavior::Unconstrained)
        .track_scroll(self.body_scroll.clone())
        .w_full()
        .flex_1()
        .min_h_0()
        .min_w_0();
        let bounds = self.body_navigation.bounds.clone();
        let content = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .on_children_prepainted(move |children, _, _| {
                if let Some(list) = children.first() {
                    bounds.set(Some(*list));
                }
            })
            .child(list)
            .child(self.render_body_scrollbar(total, cx));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(tools)
            .children(decoding)
            .children(
                self.find_open
                    .then(|| self.render_find_bar(matches.len(), cx)),
            )
            .child(content)
            .into_any_element()
    }
    fn render_body_scrollbar(&self, total: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let height = self
            .body_navigation
            .bounds
            .get()
            .map_or(400., |b| b.size.height.to_f64()) as f32;
        let visible = height / theme::editor_line_height().to_f64() as f32;
        let thumb =
            (height * visible / total.max(1) as f32).clamp(24f32.min(height), height.max(24.));
        let top = (height - thumb)
            * (self.body_top_row() / (total as f64 - visible as f64).max(1.)).clamp(0., 1.) as f32;
        div()
            .id("body-scrollbar")
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .w(px(10.))
            .cursor_pointer()
            .when(total as f32 <= visible, |s| s.invisible())
            .hover(|s| s.bg(rgba(theme::FIND_LINE)))
            .child(
                div()
                    .absolute()
                    .top(px(top))
                    .right(px(2.))
                    .w(px(5.))
                    .h(px(thumb))
                    .rounded_full()
                    .bg(rgb(theme::TEXT_DIM)),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(Self::begin_body_scroll))
    }
    fn render_find_bar(&self, total: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let has_query = !self.find_field.read(cx).text().is_empty();
        let label = if !has_query {
            String::new()
        } else if self.body_search.pending {
            "Searching…".to_owned()
        } else if total == 0 {
            "No matches".to_owned()
        } else {
            format!(
                "{} of {total}{}",
                self.find_current.min(total - 1) + 1,
                if self.body_search.truncated { "+" } else { "" }
            )
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_4()
            .pb_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w(px(300.0))
                    .h(px(30.0))
                    .px_3()
                    .rounded_md()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::ACCENT))
                    .child(icon(Icon::Search, px(13.0), theme::TEXT_DIM))
                    .child(div().flex_1().min_w_0().child(self.find_field.clone())),
            )
            .child(
                div()
                    .min_w(px(70.0))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(label),
            )
            .child(
                secondary_button("find-previous", "↑")
                    .on_click(cx.listener(|this, _, _, cx| this.step_find(false, cx))),
            )
            .child(
                secondary_button("find-next", "↓")
                    .on_click(cx.listener(|this, _, _, cx| this.step_find(true, cx))),
            )
            .child(
                icon_button("find-close", Icon::Close)
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            )
    }
}
