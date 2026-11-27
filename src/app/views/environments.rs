use crate::ui::theme::rgb;
use crate::{
    app::AcwApp,
    ui::{
        components::{icon_button, menu_item, primary_button, secondary_button},
        icons::Icon,
        theme,
    },
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_environments_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let editor = &self.environment_editor;
        let count = editor.draft.len() + 2;
        let state = self
            .lists
            .state("environment-list", 0, count, 180., 0, || vec![None; count]);
        let env_rows = gpui::list(
            state,
            cx.processor(|this, index: usize, _, cx| {
                let editor = &this.environment_editor;
                let item = if index == 0 {
                    menu_item("env-none", Icon::File, "No environment")
                        .when(editor.selected.is_none(), |s| s.bg(rgb(theme::BG_ACTIVE)))
                        .on_click(cx.listener(|this, _, _, cx| this.select_environment(None, cx)))
                        .into_any_element()
                } else if let Some(e) = editor.draft.get(index - 1) {
                    menu_item(("env-list-item", index - 1), Icon::File, e.name.clone())
                        .when(editor.selected == Some(index - 1), |s| {
                            s.bg(rgb(theme::BG_ACTIVE))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_environment(Some(index - 1), cx)
                        }))
                        .into_any_element()
                } else {
                    secondary_button("env-new", "+ New environment")
                        .mt_2()
                        .on_click(cx.listener(|this, _, _, cx| this.new_environment(cx)))
                        .into_any_element()
                };
                div().w_full().pb_1().child(item).into_any_element()
            }),
        )
        .w_full()
        .flex_1()
        .min_h_0();
        let list = div()
            .flex()
            .flex_col()
            .w(px(180.))
            .h(px((count as f32 * 34. + 24.).min(350.)))
            .flex_none()
            .p_3()
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .child(env_rows);
        let mut details = div().flex().flex_col().gap_3().flex_1().min_w_0().p_4();
        if editor.selected.is_some() {
            details = details
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child("Environment name"),
                )
                .child(
                    div()
                        .h(px(34.))
                        .px_3()
                        .bg(rgb(theme::BG_INPUT))
                        .border_1()
                        .border_color(rgb(theme::BORDER))
                        .rounded_md()
                        .child(editor.name.clone()),
                );
            let count = editor.rows.len() + 1;
            let stamp = crate::app::virtual_lists::hash(
                editor.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            );
            let state = self.lists.state(
                "environment-rows",
                editor.selected.unwrap_or_default() as u64,
                count,
                self.viewport_width,
                stamp,
                || {
                    std::iter::once(None)
                        .chain(editor.rows.iter().map(|r| Some(r.focus.clone())))
                        .collect()
                },
            );
            let rows = gpui::list(
                state,
                cx.processor(|this, index: usize, _, cx| {
                    if index == 0 {
                        return div()
                            .flex()
                            .gap_2()
                            .pb_2()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(div().w(px(145.)).child("Variable"))
                            .child(div().flex_1().child("Value"))
                            .into_any_element();
                    }
                    let row = &this.environment_editor.rows[index - 1];
                    let id = row.id;
                    let secret =
                        row.secret || acw::persist::is_secret_name(row.name.read(cx).text());

                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(145.))
                                .flex_none()
                                .h(theme::input_height())
                                .px_2()
                                .rounded_md()
                                .bg(rgb(theme::BG_INPUT))
                                .child(row.name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(theme::input_height())
                                .px_2()
                                .rounded_md()
                                .bg(rgb(theme::BG_INPUT))
                                .child(row.value.clone()),
                        )
                        .child(
                            secondary_button(
                                ("env-secret", id),
                                if secret { "● Secret" } else { "○ Secret" },
                            )
                            .border_0()
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.toggle_variable_secret(id, cx),
                            )),
                        )
                        .child(icon_button(("env-remove", id), Icon::Trash).on_click(
                            cx.listener(move |this, _, _, cx| this.remove_variable(id, cx)),
                        ))
                        .pb_2()
                        .w_full()
                        .id(("environment-variable", id as usize))
                        .key_context("EnvironmentVariable")
                        .track_focus(&row.focus)
                        .into_any_element()
                }),
            )
            .h(px(((count - 1) as f32
                * (theme::input_height().to_f64() as f32 + 8.)
                + 28.)
                .min(220.)))
            .min_h_0();
            details = details.child(rows).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        secondary_button("env-add-row", "+ Add variable")
                            .on_click(cx.listener(|this, _, _, cx| this.add_variable(cx))),
                    )
                    .child(
                        secondary_button("env-delete", "Remove environment")
                            .border_0()
                            .text_color(rgb(theme::BAD))
                            .on_click(cx.listener(|this, _, _, cx| this.remove_environment(cx))),
                    ),
            );
        } else {
            details=details.child(div().text_base().font_weight(FontWeight::MEDIUM).child("No environment selected"))
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Choose an environment from the list, or create one to reuse variables in your requests."))
                .child(secondary_button("env-create-empty","Create environment").on_click(cx.listener(|this,_,_,cx|this.new_environment(cx))));
        }
        let mut body = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Environments"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Use {{name}} in a URL, header, body or auth field."),
                    ),
            )
            .child(div().flex().min_h_0().child(list).child(details));
        if let Some(error) = &editor.error {
            body = body.child(
                div()
                    .px_4()
                    .text_xs()
                    .text_color(rgb(theme::BAD))
                    .child(error.clone()),
            );
        }
        body =
            body.child(
                div()
                    .p_4()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("Secret values stay in memory and clear on restart."),
                    )
                    .child(secondary_button("env-cancel", "Cancel").on_click(
                        cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
                    ))
                    .child(
                        primary_button(
                            "env-save",
                            "Save changes",
                            self.view_preferences.keyboard_hints.then_some("⌘↵"),
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.save_environments(window, cx)),
                        ),
                    ),
            );
        super::overlay::card(900., cx).child(body)
    }
}
