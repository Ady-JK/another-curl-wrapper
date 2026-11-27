use crate::{
    app::{AcwApp, request::RequestDraft},
    ui::{
        components::secondary_button,
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::{HistoryEntry, RedirectInspection, inspect_redirect};
use gpui::{Context, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_redirect_banner(
        &self,
        _draft: &RequestDraft,
        entry: &HistoryEntry,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let bar = |glyph, color| {
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap_3()
                .px_4()
                .py_2()
                .border_t_1()
                .border_color(rgb(theme::BORDER))
                .bg(rgb(theme::BG_INPUT))
                .text_sm()
                .child(icon(glyph, px(15.), color))
        };
        match inspect_redirect(&entry.run) {
            RedirectInspection::Ready(hop) => Some(
                bar(Icon::ChevronRight, theme::ACCENT)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!("Redirects to {}", hop.url)),
                    )
                    .child(
                        secondary_button("follow-redirect", "Follow")
                            .on_click(cx.listener(|this, _, _, cx| this.follow_redirect(cx))),
                    )
                    .into_any_element(),
            ),
            RedirectInspection::Blocked(error) => Some(
                bar(Icon::Alert, theme::WARN)
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!("Cannot follow: {error}")),
                    )
                    .into_any_element(),
            ),
            RedirectInspection::NotRedirect => None,
        }
    }
}
