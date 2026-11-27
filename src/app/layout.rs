use super::AcwApp;
use acw::domain::layout::PaneLayout;
use gpui::Context;
impl AcwApp {
    pub(super) fn toggle_request_pane(&mut self, cx: &mut Context<Self>) {
        self.view_preferences.toggle_request();
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn toggle_response_pane(&mut self, cx: &mut Context<Self>) {
        self.view_preferences.toggle_response();
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn set_layout(&mut self, layout: PaneLayout, cx: &mut Context<Self>) {
        self.view_preferences.layout = layout;
        self.mark_dirty(cx);
        cx.notify();
    }
}
