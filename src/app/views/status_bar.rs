use crate::ui::theme::rgb;
use crate::{
    app::{AcwApp, MainView},
    ui::{
        components::{dot, kbd},
        theme,
    },
};
use acw::domain::{is_local_target, parse_request_url};
use gpui::{Context, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, color) = self.target_summary(cx);
        let mut left = div()
            .flex()
            .items_center()
            .gap_4()
            .child(self.save_status());
        if self.vim {
            left = left.child(div().text_color(rgb(theme::ACCENT)).child("Vim navigation"));
        }
        if self.view_preferences.keyboard_hints {
            for (keys, title) in [("⌘↵", "Send"), ("⌘K", "All commands"), ("⌘,", "Settings")]
            {
                left = left.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(kbd(keys))
                        .child(title),
                );
            }
        }
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(28.))
            .px_4()
            .bg(rgb(theme::BG_WINDOW))
            .border_t_1()
            .border_color(rgb(theme::BORDER))
            .text_xs()
            .text_color(rgb(theme::TEXT_DIM))
            .child(left)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(dot(color, 6.))
                    .child(label),
            )
    }
    fn target_summary(&self, cx: &gpui::App) -> (&'static str, u32) {
        if self.view != MainView::Requests || self.projects.overview || self.open_tabs.is_empty() {
            return ("Ready", theme::TEXT_DIM);
        }
        match parse_request_url(self.active_draft().url.read(cx).text()) {
            Ok(url) if is_local_target(&url) => ("Local target", theme::GOOD),
            Ok(_) => ("Network target", theme::TEXT_MUTED),
            Err(_) => ("Ready", theme::TEXT_DIM),
        }
    }
}
