use super::{AcwApp, MainView};
use gpui::{Context, Window};
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SettingsSection {
    General,
    Appearance,
    Network,
    About,
}
impl AcwApp {
    pub(super) fn show_app_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        if !self.settings_tab_open {
            self.proxy_error = None;
            let text = self.proxy_text.clone();
            self.proxy_field.update(cx, |f, cx| f.set_text(&text, cx));
        }
        if self.view != MainView::Settings {
            self.settings_return = self.view;
        }
        self.settings_tab_open = true;
        self.view = MainView::Settings;
        window.focus(&self.focus_handle);
        cx.notify();
    }
    pub(super) fn close_active_tab(&mut self, cx: &mut Context<Self>) {
        if self.view == MainView::Settings {
            self.close_app_settings(cx);
        } else {
            self.close_tab(self.active, cx);
        }
    }
    pub(super) fn close_app_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_tab_open = false;
        self.view = self.settings_return;
        cx.notify();
    }
    pub(super) fn toggle_comparison(&mut self, cx: &mut Context<Self>) {
        self.show_compare = !self.show_compare;
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn toggle_keyboard_hints(&mut self, cx: &mut Context<Self>) {
        self.view_preferences.keyboard_hints = !self.view_preferences.keyboard_hints;
        self.mark_dirty(cx);
        cx.notify();
    }
}
