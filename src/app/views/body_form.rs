//! Only visible form rows mount native field views, including multipart forms.
use crate::{
    app::{AcwApp, request::RequestDraft},
    ui::{
        components::{checkbox, icon_button},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::body::PartKind;
use gpui::{Context, ExternalPaths, div, prelude::*, px, uniform_list};
impl AcwApp {
    pub(super) fn render_body_form(
        &self,
        draft: &RequestDraft,
        multipart: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;
        let handle = if multipart {
            draft.body_editor.multipart_scroll.clone()
        } else {
            draft.body_editor.form_scroll.clone()
        };
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::existing_uniform(
            if multipart {
                "request-multipart-fields"
            } else {
                "request-form-fields"
            },
            handle.clone(),
        );
        let list =
            uniform_list(
                ("body-form-list", multipart as usize),
                draft.body_editor.rows(multipart).len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    let Some(draft) = this.draft(id) else {
                        return vec![];
                    };
                    #[cfg(debug_assertions)]
                    draft
                        .body_editor
                        .last_range
                        .set(Some((range.start, range.end)));
                    range
                        .filter_map(|index| draft.body_editor.rows(multipart).get(index))
                        .map(|r| {
                            let row = r.row.id;
                            let mut item = div()
                                .id(("body-form-row", row as usize))
                                .flex()
                                .items_center()
                                .w_full()
                                .h(theme::editor_line_height() + px(16.))
                                .gap_2()
                                .border_b_1()
                                .border_color(rgb(theme::BORDER))
                                .child(
                                    checkbox(("body-enabled", row as usize), r.row.enabled)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_body_row(id, row, multipart, cx)
                                        })),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .when(!r.row.enabled, |s| s.opacity(0.45))
                                        .child(r.row.key.clone()),
                                );
                            if multipart {
                                item = item.child(
                                    div()
                                        .id(("body-part-kind", row as usize))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .w(px(56.))
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .cursor_pointer()
                                        .child(if r.kind == PartKind::File {
                                            "File"
                                        } else {
                                            "Text"
                                        })
                                        .child(icon(Icon::ChevronDown, px(10.), theme::TEXT_DIM))
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.open_menu(
                                                crate::app::overlay::Overlay::BodyPartKind(id, row),
                                                w,
                                                cx,
                                            )
                                        })),
                                );
                            }
                            if multipart && r.kind == PartKind::File {
                                let label = if r.pending {
                                    "Checking file…".into()
                                } else {
                                    r.file
                                        .as_ref()
                                        .map(|f| {
                                            format!(
                                                "{} · {}",
                                                f.name(),
                                                acw::format::format_size(
                                                    usize::try_from(f.size).unwrap_or(usize::MAX)
                                                )
                                            )
                                        })
                                        .unwrap_or_else(|| "Choose file…".into())
                                };
                                item = item.child(
                                    div()
                                        .id(("body-part-file", row as usize))
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .cursor_pointer()
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.choose_body_file(id, Some(row), cx)
                                        }))
                                        .on_drop(cx.listener(
                                            move |this, paths: &ExternalPaths, _, cx| {
                                                if paths.paths().len() == 1 {
                                                    this.read_body_file(
                                                        id,
                                                        Some(row),
                                                        paths.paths()[0].clone(),
                                                        cx,
                                                    );
                                                } else {
                                                    this.show_toast("Drop one file at a time.", cx);
                                                }
                                            },
                                        )),
                                );
                            } else {
                                item = item.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .when(!r.row.enabled, |s| s.opacity(0.45))
                                        .child(r.row.value.clone()),
                                );
                            }
                            item.child(
                                icon_button(("body-remove-field", row as usize), Icon::Close)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_body_row(id, row, multipart, cx)
                                    })),
                            )
                            .into_any_element()
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(handle)
            .flex_1()
            .min_h_0()
            .w_full();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(div().w(px(20.)))
                    .child(div().flex_1().child("Name"))
                    .when(multipart, |s| s.child(div().w(px(56.)).child("Type")))
                    .child(
                        div()
                            .flex_1()
                            .child(if multipart { "Value / file" } else { "Value" }),
                    )
                    .child(icon_button("body-add-field", Icon::Plus).on_click(
                        cx.listener(move |this, _, _, cx| this.add_body_row(id, multipart, cx)),
                    )),
            )
            .child(list)
    }
}
