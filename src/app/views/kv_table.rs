use crate::ui::theme::rgb;
use gpui::{Context, div, prelude::*, px};

use crate::app::AcwApp;
use crate::app::request::{RequestDraft, RowKind};
use crate::ui::{
    components::checkbox,
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    /// The editable Key/Value table used for both Params and Headers.
    pub(in crate::app) fn render_kv_table(
        &self,
        draft: &RequestDraft,
        kind: RowKind,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let request_id = draft.id;
        let available = (self.request_width(window) - 124.).max(1.);
        let ratio = acw::domain::layout::ResizeRegion::KeyValue
            .bounded(self.view_preferences.key_column_ratio, available);

        let heading = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(30.0))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .text_xs()
            .text_color(rgb(theme::TEXT_DIM))
            .child(div().flex_none().w(px(44.0)))
            .child(
                div()
                    .flex_1()
                    .map(|mut e| {
                        e.style().flex_grow = Some(ratio);
                        e
                    })
                    .px_2()
                    .child("Key"),
            )
            .child(self.render_resize_handle(
                ("kv-resize", kind as usize),
                acw::domain::layout::ResizeRegion::KeyValue,
                available,
                true,
                false,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .map(|mut e| {
                        e.style().flex_grow = Some(1. - ratio);
                        e
                    })
                    .px_2()
                    .border_l_1()
                    .border_color(rgb(theme::BORDER))
                    .child("Value"),
            )
            .child(div().flex_none().w(px(40.0)));

        let label = if kind == RowKind::Header {
            "request-headers"
        } else {
            "request-params"
        };
        let ids = draft.rows(kind).iter().map(|r| r.id).collect::<Vec<_>>();
        let count = ids.len() + 1;
        let key = super::super::virtual_lists::hash((&self.projects.active, draft.id));
        let state = self.lists.state(
            label,
            key,
            count,
            self.request_width(window),
            super::super::virtual_lists::hash(&ids),
            || {
                draft
                    .rows(kind)
                    .iter()
                    .map(|r| Some(r.focus.clone()))
                    .chain([None])
                    .collect()
            },
        );
        let rows = gpui::list(
            state,
            cx.processor(move |this, index: usize, _, cx| {
                let Some(draft) = this.draft(request_id) else {
                    return div().into_any_element();
                };
                if let Some(row) = draft.rows(kind).get(index) {
                    this.render_kv_row(request_id, kind, row, ratio, cx)
                        .into_any_element()
                } else {
                    this.render_kv_add(request_id, kind, cx).into_any_element()
                }
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .mx_4()
            .mt_1()
            .child(heading)
            .child(rows)
    }
    fn render_kv_row(
        &self,
        request_id: u64,
        kind: RowKind,
        row: &crate::app::request::RowState,
        ratio: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let row_id = row.id;
        div()
            .id(("key-value-row", row_id as usize))
            .w_full()
            .key_context("KeyValueRow")
            .track_focus(&row.focus)
            .flex()
            .flex_none()
            .items_center()
            .min_h(theme::editor_line_height() + px(10.))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(div().flex().flex_none().justify_center().w(px(44.0)).child(
                checkbox(("row-check", row_id as usize), row.enabled).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_row(request_id, kind, row_id, cx)
                    }),
                ),
            ))
            .child(
                div()
                    .flex_1()
                    .map(|mut e| {
                        e.style().flex_grow = Some(ratio);
                        e
                    })
                    .min_w_0()
                    .px_2()
                    .when(!row.enabled, |cell| cell.opacity(0.45))
                    .child(row.key.clone()),
            )
            .child(div().flex_none().w(px(8.)).h_full())
            .child(
                div()
                    .flex_1()
                    .map(|mut e| {
                        e.style().flex_grow = Some(1. - ratio);
                        e
                    })
                    .min_w_0()
                    .px_2()
                    .border_l_1()
                    .border_color(rgb(theme::BORDER))
                    .when(!row.enabled, |cell| cell.opacity(0.45))
                    .child(row.value.clone()),
            )
            .child(
                div()
                    .id(("row-delete", row_id as usize))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(40.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::BG_HOVER)))
                    .child(icon(Icon::Trash, px(14.0), theme::TEXT_DIM))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_row(request_id, kind, row_id, cx)
                    })),
            )
    }
    fn render_kv_add(
        &self,
        request_id: u64,
        kind: RowKind,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(("kv-add", kind as usize))
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(34.0))
            .pl(px(44.0))
            .text_sm()
            .text_color(rgb(theme::TEXT_DIM))
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(theme::TEXT)))
            .child(icon(Icon::Plus, px(13.0), theme::TEXT_DIM))
            .child(kind.add_label())
            .on_click(
                cx.listener(move |this, _, window, cx| this.add_row(request_id, kind, window, cx)),
            )
    }
}
