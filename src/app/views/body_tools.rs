use crate::ui::theme::rgb;
use acw::{
    domain::RunOutcome,
    format::{BodyKind, format_duration, format_size},
};
use gpui::{Context, Div, div, prelude::*, px};

use crate::app::{AcwApp, request::BodyViewMode};
use crate::ui::{
    components::{chip, icon_button, secondary_button},
    icons::Icon,
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_body_tools(&self, kind: BodyKind, cx: &mut Context<Self>) -> Div {
        let selected = self.active_draft().shown_body_view;
        let mut modes = div().flex().items_center().gap_1();
        for (mode, label, id) in [
            (BodyViewMode::Pretty, "Pretty", "body-pretty"),
            (BodyViewMode::Raw, "Raw", "body-raw"),
        ] {
            modes = modes.child(
                secondary_button(id, label)
                    .h(px(26.))
                    .border_0()
                    .bg(rgb(theme::BG_PANEL))
                    .when(selected == mode, |button| {
                        button
                            .bg(rgb(theme::BG_ACTIVE))
                            .border_color(rgb(theme::ACCENT))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_body_view(mode, cx))),
            );
        }
        let label = match kind {
            BodyKind::Json => "JSON",
            BodyKind::Hex => "Hex",
            BodyKind::Binary => "Binary",
            BodyKind::Empty => "Empty",
            BodyKind::Text => "Text",
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .min_h(px(36.))
            .py_1()
            .gap_2()
            .flex_wrap()
            .px_4()
            .child(modes)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(chip(label))
                    .child(
                        icon_button("find-open", Icon::Search).on_click(
                            cx.listener(|this, _, window, cx| this.open_find(window, cx)),
                        ),
                    )
                    .child(
                        icon_button("copy-body", Icon::Copy)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_body(cx))),
                    )
                    .child(
                        secondary_button("save-original-body", "Save original…")
                            .on_click(cx.listener(|this, _, _, cx| this.save_original_body(cx))),
                    ),
            )
    }

    pub(in crate::app) fn render_body_decoding(&self, run: u64) -> Option<Div> {
        let entry = self.history.get(run)?;
        let RunOutcome::Completed(response) = &entry.run.outcome else {
            return None;
        };
        let (text, bad) = if let Some(error) = &response.decoding_error {
            (error.clone(), true)
        } else if let Some(decoded) = &response.decoded {
            (
                format!(
                    "{} · Received {} · Decoded {} · Decode {}",
                    decoded.encoding,
                    format_size(response.body.len()),
                    format_size(decoded.body.len()),
                    format_duration(decoded.duration)
                ),
                false,
            )
        } else {
            return None;
        };
        Some(
            div()
                .flex_none()
                .px_4()
                .py_2()
                .text_xs()
                .text_color(rgb(if bad { theme::WARN } else { theme::TEXT_MUTED }))
                .child(text),
        )
    }
}
