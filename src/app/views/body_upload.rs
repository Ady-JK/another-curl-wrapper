//! Session-only file selection, with a scrollable compact-window fallback.
use crate::{
    app::{AcwApp, request::RequestDraft},
    ui::{
        components::secondary_button,
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, ExternalPaths, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_binary_upload(
        &self,
        draft: &RequestDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;
        let file = draft.body_editor.settings.file.as_ref();
        let title = file.map(|f| f.name().to_owned()).unwrap_or_else(|| {
            if draft.body_editor.file_pending {
                "Checking file…"
            } else {
                "Choose a file"
            }
            .into()
        });
        let detail = file
            .map(|f| {
                format!(
                    "{} · streamed when sent",
                    acw::format::format_size(usize::try_from(f.size).unwrap_or(usize::MAX))
                )
            })
            .unwrap_or_else(|| "Drop one file here, or browse".into());
        let contents = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_h_full()
            .items_center()
            .justify_center()
            .p_3()
            .gap_2()
            .child(icon(Icon::File, px(28.), theme::TEXT_DIM))
            .child(
                secondary_button("choose-binary-file", title)
                    .max_w_full()
                    .overflow_hidden()
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.choose_body_file(id, None, cx)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(detail),
            )
            .when(file.is_some(), |s| {
                s.child(
                    secondary_button("clear-binary-file", "Remove file")
                        .border_0()
                        .on_click(cx.listener(move |this, _, _, cx| this.clear_body_file(id, cx))),
                )
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_1()
            .child(
                div()
                    .id("binary-file-drop")
                    .map(|s| crate::ui::scroll_audit::observe(s, "binary-file-control"))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .rounded_lg()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .child(contents)
                    .on_drop(cx.listener(move |this, paths: &ExternalPaths, _, cx| {
                        if paths.paths().len() == 1 {
                            this.read_body_file(id, None, paths.paths()[0].clone(), cx);
                        } else {
                            this.show_toast("Drop one file at a time.", cx);
                        }
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("Session only · reselect files after restart"),
            )
    }
}
