//! One compact auth editor for requests and shared scopes.
use super::settings_tab::input_box;
use crate::ui::components::text_field::TextField;
use crate::{
    app::{
        AcwApp,
        request::{AuthDraft, RequestDraft},
        scoped_auth::AuthTarget,
    },
    ui::{
        components::secondary_button,
        theme::{self, rgb},
    },
};
use acw::domain::{ApiKeyPlacement, AuthKind};
use gpui::{Context, Div, Entity, IntoElement, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_auth_tab(
        &self,
        draft: &RequestDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = draft.id;
        div()
            .id("auth-tab")
            .map(|s| crate::ui::scroll_audit::observe(s, "auth-tab"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .child(self.render_auth_form(
                &draft.auth,
                AuthTarget::Request(id),
                true,
                self.inherited_auth_label(draft.folder.as_deref()),
                cx,
            ))
            .when(draft.auth.inherit, |s| {
                s.child(
                    secondary_button("auth-manage-scope", "Manage shared authentication…")
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.manage_request_auth(id, w, cx)),
                        ),
                )
            })
    }
    pub(super) fn render_auth_form(
        &self,
        auth: &AuthDraft,
        target: AuthTarget,
        allow_inherit: bool,
        inherited: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut choices = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(rgb(theme::BG_INPUT));
        for (i, (value, label)) in [
            (None, "Inherit"),
            (Some(AuthKind::None), "No auth"),
            (Some(AuthKind::Basic), "Basic"),
            (Some(AuthKind::Bearer), "Bearer"),
            (Some(AuthKind::ApiKey), "API key"),
        ]
        .into_iter()
        .enumerate()
        {
            if value.is_none() && !allow_inherit {
                continue;
            }
            let selected = if let Some(kind) = value {
                !auth.inherit && auth.kind == kind
            } else {
                auth.inherit
            };
            choices = choices.child(
                div()
                    .id(("auth-choice", i))
                    .flex_1()
                    .min_w(px(60.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .px_2()
                    .h(px(30.))
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .text_color(rgb(if selected {
                        theme::TEXT
                    } else {
                        theme::TEXT_MUTED
                    }))
                    .when(selected, |s| s.bg(rgb(theme::BG_ACTIVE)))
                    .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                    .child(label)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.choose_auth(target, value, cx)),
                    ),
            );
        }
        let mut form = div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .max_w(px(600.))
            .child(choices);
        if auth.inherit {
            return form.child(div().p_3().rounded_lg().bg(rgb(theme::BG_PANEL)).child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child("INHERITED AUTHENTICATION")).child(div().mt_2().text_sm().child(inherited))).child(note("Collection settings override project settings. An explicit request choice overrides both."));
        }
        let reveal = secondary_button(
            "auth-secret-reveal",
            if auth.reveal { "Hide" } else { "Show" },
        )
        .on_click(cx.listener(move |this, _, _, cx| this.reveal_auth(target, cx)))
        .into_any_element();
        match auth.kind {
            AuthKind::None => form = form.child(note("No auth is added from these settings. Headers and query parameters you enter remain in effect.")),
            AuthKind::Basic => form = form.child(field("Username",&auth.username,None)).child(field("Password",&auth.password,Some(reveal))),
            AuthKind::Bearer => form = form.child(field("Token",&auth.token,Some(reveal))),
            AuthKind::ApiKey => {
                let mut placement = div().flex().gap_2();
                for (i,(value,label)) in [(ApiKeyPlacement::Header,"Header"),(ApiKeyPlacement::Query,"Query parameter")].into_iter().enumerate() {
                    placement = placement.child(secondary_button(("scope-key-placement",i),label).when(value == auth.placement, |s| s.bg(rgb(theme::BG_ACTIVE))).on_click(cx.listener(move |this,_,_,cx| this.choose_auth_placement(target,value,cx))));
                }
                form = form.child(placement).child(field("Name",&auth.key_name,None)).child(field("Key",&auth.key_value,Some(reveal)));
            }
        }
        form.child(note("Literal passwords, tokens and key values stay in memory. Use {{variable}} for a reusable reference; secret variable values clear on restart."))
    }
}
fn field(
    label: &'static str,
    value: &Entity<TextField>,
    trailing: Option<gpui::AnyElement>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(label),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(input_box(value).flex_1().min_w_0())
                .children(trailing),
        )
}
fn note(text: &'static str) -> Div {
    div()
        .text_xs()
        .text_color(rgb(theme::TEXT_MUTED))
        .child(text)
}
