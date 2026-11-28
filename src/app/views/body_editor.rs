//! One body surface with preserved drafts and contextual tools.
use crate::{
    app::{AcwApp, overlay::Overlay, request::RequestDraft},
    ui::{
        components::{empty_state, secondary_button},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::body::BodyMode;
use gpui::{Context, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_body_editor(
        &self,
        draft: &RequestDraft,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let id = draft.id;
        let mode = draft.body_editor.settings.mode;
        if !draft.method.allows_body() {
            return empty_state(
                Icon::File,
                format!("{} requests have no body", draft.method),
                Some("Choose POST, PUT, PATCH or DELETE. Your body draft is kept."),
            )
            .into_any_element();
        }
        let content_type = draft
            .headers
            .iter()
            .find(|r| r.enabled && r.key.read(cx).text().eq_ignore_ascii_case("content-type"))
            .map(|r| r.value.read(cx).text().to_owned())
            .or_else(|| draft.body_editor.settings.content_type.clone());
        let mut tools = div()
            .flex()
            .items_center()
            .flex_none()
            .gap_2()
            .child(
                secondary_button("body-mode-selector", mode.label())
                    .border_0()
                    .child(icon(Icon::ChevronDown, px(12.), theme::TEXT_MUTED))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.open_menu(Overlay::BodyMode(id), w, cx)
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(content_type.unwrap_or_default()),
            );
        if mode == BodyMode::Json {
            tools = tools.child(
                secondary_button(
                    "format-json",
                    if self.body_format.pending == Some(id) {
                        "Formatting…"
                    } else {
                        "Format"
                    },
                )
                .border_0()
                .on_click(cx.listener(|this, _, _, cx| this.format_request_body(cx))),
            );
            if self
                .body_format
                .undo
                .as_ref()
                .is_some_and(|(i, _, _)| *i == id)
            {
                tools = tools.child(
                    secondary_button("undo-format-json", "Undo")
                        .border_0()
                        .on_click(cx.listener(|this, _, _, cx| this.undo_body_format(cx))),
                );
            }
        }
        let mut root = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p_3()
            .gap_1()
            .child(tools);
        match mode {
            BodyMode::None => {
                root = root.child(empty_state(
                    Icon::File,
                    "No request body",
                    Some("Switch modes at any time. Your other drafts are kept."),
                ))
            }
            BodyMode::UrlEncoded | BodyMode::Multipart => {
                root = root.child(self.render_body_form(draft, mode == BodyMode::Multipart, cx))
            }
            BodyMode::Binary => root = root.child(self.render_binary_upload(draft, cx)),
            _ => {
                let mut editor = div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(theme::BG_INPUT))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .child(draft.body.clone());
                if draft.body.read(cx).is_focused(window)
                    && let Some((context, revision, names)) = self.body_completions(id, cx)
                {
                    let mut popup = div()
                        .id("body-variable-menu")
                        .occlude()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.stop_propagation()),
                        )
                        .absolute()
                        .left(px(12.))
                        .bottom(px(12.))
                        .w(px(280.))
                        .max_w_full()
                        .max_h(px(168.))
                        .overflow_y_scroll()
                        .p_1()
                        .rounded_md()
                        .bg(rgb(theme::BG_RAISED))
                        .border_1()
                        .border_color(rgb(theme::BORDER_STRONG))
                        .shadow_lg();
                    for (index, (name, secret)) in names.into_iter().enumerate() {
                        let context = context.clone();
                        popup = popup.child(
                            div()
                                .id(("body-variable", index))
                                .flex()
                                .items_center()
                                .justify_between()
                                .h(px(28.))
                                .px_2()
                                .rounded_sm()
                                .text_xs()
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                                .child(name.clone())
                                .when(secret, |s| {
                                    s.child(div().text_color(rgb(theme::TEXT_DIM)).child("secret"))
                                })
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.complete_body_variable(
                                        id,
                                        context.clone(),
                                        revision,
                                        name.clone(),
                                        w,
                                        cx,
                                    )
                                })),
                        );
                    }
                    editor = editor.child(gpui::deferred(popup).with_priority(1));
                }
                root = root.child(editor);
                if let Some(check) = draft.body_editor.check {
                    let invalid = check.kind == acw::format::authoring::CheckKind::Invalid;
                    let label = if invalid {
                        format!(
                            "{} · {}:{} · incomplete content stays in memory",
                            check.message, check.line, check.column
                        )
                    } else {
                        check.message.into()
                    };
                    root = root.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(rgb(if invalid {
                                theme::WARN
                            } else {
                                theme::TEXT_DIM
                            }))
                            .child(label),
                    );
                }
            }
        }
        if let Some(progress) = draft
            .in_flight
            .as_ref()
            .and_then(|f| f.upload_progress.clone())
        {
            use gpui::{Animation, AnimationExt, relative};
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_1()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .with_animation(
                        ("upload-read", id as usize),
                        Animation::new(std::time::Duration::from_secs(1)).repeat(),
                        move |row, _| {
                            let p = progress.snapshot();
                            let fraction = if p.total == 0 {
                                0.
                            } else {
                                (p.read as f64 / p.total as f64).clamp(0., 1.) as f32
                            };
                            row.child(format!(
                                "Reading {} / {} from selected files",
                                acw::format::format_size(
                                    usize::try_from(p.read).unwrap_or(usize::MAX)
                                ),
                                acw::format::format_size(
                                    usize::try_from(p.total).unwrap_or(usize::MAX)
                                )
                            ))
                            .child(
                                div().h(px(2.)).w_full().bg(rgb(theme::BORDER)).child(
                                    div().h_full().w(relative(fraction)).bg(rgb(theme::ACCENT)),
                                ),
                            )
                        },
                    ),
            );
        }
        root.into_any_element()
    }
}
