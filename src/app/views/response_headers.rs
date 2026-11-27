//! Cached variable-height headers; only viewport rows paint while scrolling.
use crate::{
    app::AcwApp,
    ui::theme::{self, rgb},
};
use acw::domain::{HistoryEntry, RunOutcome};
use gpui::{Context, div, prelude::*, px};

impl AcwApp {
    pub(super) fn render_response_headers(
        &self,
        entry: &HistoryEntry,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let entry = self
            .history
            .share(entry.number)
            .expect("shown history entry");
        let RunOutcome::Completed(response) = &entry.run.outcome else {
            unreachable!()
        };
        let main = self.main_width(window);
        let split = self.view_preferences.effective_layout(main)
            == acw::domain::layout::PaneLayout::SideBySide
            && !self.view_preferences.request_collapsed;
        let available = (if split {
            main - self.request_width(window) - 8.
        } else {
            main
        } - 56.)
            .max(1.);
        let ratio = acw::domain::layout::ResizeRegion::ResponseKeys
            .bounded(self.view_preferences.response_key_ratio, available);
        let state = self.lists.state(
            "response-headers",
            crate::app::virtual_lists::hash((&self.projects.active, entry.number)),
            response.headers.len() + 1,
            available,
            ratio.to_bits() as u64,
            || vec![None; response.headers.len() + 1],
        );
        let list = gpui::list(
            state,
            cx.processor(move |this, index: usize, _window, cx| {
                #[cfg(debug_assertions)]
                if crate::ui::scroll_audit::enabled() {
                    assert_eq!(
                        _window.text_style().font_size.to_pixels(_window.rem_size()),
                        theme::editor_size(),
                        "header editor font size"
                    );
                    assert_eq!(
                        _window.text_style().font().family,
                        theme::font_mono(),
                        "header editor font family"
                    );
                }
                if index == 0 {
                    return div()
                        .w_full()
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(div().flex_none().w(px(available * ratio)).child("Key"))
                        .child(this.render_resize_handle(
                            "response-headers-resize",
                            acw::domain::layout::ResizeRegion::ResponseKeys,
                            available,
                            true,
                            false,
                            cx,
                        ))
                        .child(div().flex_1().child("Value"))
                        .into_any_element();
                }
                let RunOutcome::Completed(response) = &entry.run.outcome else {
                    unreachable!()
                };
                let header = &response.headers[index - 1];
                div()
                    .w_full()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .flex_none()
                            .w(px(available * ratio))
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(header.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .child(header.value.clone()),
                    )
                    .into_any_element()
            }),
        )
        .flex_1()
        .min_h_0();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_4()
            .font_family(theme::font_mono())
            .text_size(theme::editor_size())
            .line_height(theme::editor_line_height())
            .child(list)
    }
}
