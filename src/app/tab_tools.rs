//! Tab conveniences use the same close/reopen methods for menus and shortcuts.
use super::{AcwApp, overlay::Overlay};
use crate::ui::theme::{self, rgb};
use acw::domain::tab_tools::{self, CloseTabs};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
#[derive(Clone)]
pub(super) struct TabDrag {
    pub project: String,
    pub id: u64,
    pub label: String,
}
impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(theme::BG_RAISED))
            .border_1()
            .border_color(rgb(theme::BORDER_STRONG))
            .shadow_lg()
            .text_color(rgb(theme::TEXT))
            .text_sm()
            .child(self.label.clone())
    }
}
impl AcwApp {
    pub(super) fn reopen_tab(&mut self, cx: &mut Context<Self>) {
        let available: Vec<_> = self
            .requests
            .iter()
            .filter(|d| !self.open_tabs.contains(&d.id) && Some(d.id) != self.projects.scratch)
            .map(|d| d.id)
            .collect();
        if let Some(id) = tab_tools::reopen(&mut self.closed_tabs, &available) {
            self.open_request(id, cx);
        } else {
            self.show_toast("No closed request tabs to reopen in this project.", cx);
        }
    }
    pub(super) fn close_tab_group(
        &mut self,
        target: u64,
        scope: CloseTabs,
        cx: &mut Context<Self>,
    ) {
        if scope == CloseTabs::Others {
            self.open_request(target, cx);
        }
        for id in tab_tools::closing(&self.open_tabs, target, scope) {
            self.close_tab(id, cx);
        }
    }
    pub(super) fn reorder_open_tab(&mut self, drag: &TabDrag, before: u64, cx: &mut Context<Self>) {
        if self.projects.active.as_deref() != Some(&drag.project) {
            return;
        }
        if tab_tools::reorder(&mut self.open_tabs, drag.id, before) {
            self.mark_dirty(cx);
            cx.notify();
        }
    }
    pub(super) fn open_tab_menu(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open_tabs.contains(&id) {
            return;
        }
        self.close_overlay(window, cx);
        self.tab_menu_target = Some(id);
        let p = window.mouse_position();
        self.menu_anchor = (p.x.to_f64() as f32, p.y.to_f64() as f32);
        self.overlay = Some(Overlay::TabMenu);
        window.focus(&self.focus_handle);
        cx.notify();
    }
}
