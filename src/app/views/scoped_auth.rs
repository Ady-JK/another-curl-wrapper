use super::overlay::card;
use crate::{
    app::{
        AcwApp,
        scoped_auth::{AuthTarget, ScopeTarget},
    },
    ui::{
        components::{icon_button, primary_button, secondary_button},
        icons::Icon,
        theme::{self, rgb},
    },
};
use gpui::{Context, div, prelude::*};
impl AcwApp {
    pub(super) fn render_scope_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(editor) = &self.scope_editor else {
            return card(640., cx);
        };
        let (title, name, inherited, allow) = match &editor.target {
            ScopeTarget::Project => (
                "Project settings",
                self.project_name(),
                String::new(),
                false,
            ),
            ScopeTarget::Collection(id) => (
                "Collection settings",
                self.folders
                    .iter()
                    .find(|f| &f.id == id)
                    .map_or("Collection", |f| f.name.as_str()),
                format!(
                    "{} · {}",
                    self.project_name(),
                    self.shared_auth.project.kind().label()
                ),
                true,
            ),
        };
        card(640., cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_5()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_1()
                            .child(div().text_base().child(title))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(name.to_owned()),
                            ),
                    )
                    .child(
                        icon_button("scope-close", Icon::Close)
                            .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                    ),
            )
            .child(
                div()
                    .id("scope-settings-content")
                    .map(|s| crate::ui::scroll_audit::observe(s, "scope-settings-content"))
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .gap_3()
                    .child(div().text_sm().child("Authentication"))
                    .child(self.render_auth_form(
                        &editor.auth,
                        AuthTarget::Scope,
                        allow,
                        inherited,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap_2()
                    .p_4()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        secondary_button("scope-cancel", "Cancel")
                            .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                    )
                    .child(
                        primary_button("scope-save", "Save changes", None).on_click(
                            cx.listener(|this, _, w, cx| this.save_scope_settings(w, cx)),
                        ),
                    ),
            )
    }
}
