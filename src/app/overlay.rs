//! Overlays that sit above the window: the command palette and the settings dialog.

use gpui::{AppContext, Context, Window};

use super::AcwApp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Overlay {
    Palette,
    FontPicker,
    TabMenu,
    BodyMode(u64),
    BodyPartKind(u64, u64),
    Actions,
    EnvironmentPicker,
    CurlImport,
    Environments,
    Organization,
    Collection,
    ScopeSettings,
}

impl AcwApp {
    pub(super) fn open_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu(Overlay::Actions, window, cx);
    }
    pub(super) fn open_environment_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu(Overlay::EnvironmentPicker, window, cx);
    }
    pub(super) fn open_menu(&mut self, kind: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        let p = window.mouse_position();
        self.menu_anchor = (p.x.to_f64() as f32, p.y.to_f64() as f32);
        self.overlay = Some(kind);
        window.focus(&self.focus_handle);
        cx.notify();
    }
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.overlay = Some(Overlay::Palette);
        self.palette_selected = 0;
        self.method_menu_open = false;
        self.palette_query
            .update(cx, |field, cx| field.set_text("", cx));
        self.palette_query.read(cx).focus(window);
        cx.notify();
    }

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_app_settings(window, cx);
    }

    pub(super) fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay_generation = self.overlay_generation.wrapping_add(1);
        let previous = self.overlay.take();
        if previous == Some(Overlay::ScopeSettings) {
            self.scope_editor = None;
        }
        if previous == Some(Overlay::Collection) {
            self.clear_collection_dialog();
        }
        if previous == Some(Overlay::CurlImport) {
            self.clear_curl_import(cx);
        }
        if previous == Some(Overlay::Environments) {
            self.clear_environment_editor(cx);
        }
        if previous.is_some() {
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    /// Escape closes an overlay first, then the find bar, and otherwise cancels the
    /// request in flight. With Vim navigation on it also leaves any text field.
    pub(super) fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.is_some() {
            self.close_overlay(window, cx);
        } else if self.find_open {
            self.close_find(window, cx);
        } else {
            self.cancel_active(cx);
            if self.vim {
                window.focus(&self.focus_handle);
            }
        }
    }

    /// Runs `action` with the window. Field events carry no window, so this hops
    /// through the window handle once the current update has finished.
    pub(super) fn with_window(
        &mut self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let window = self.window;
        cx.spawn(async move |this, cx| {
            cx.update_window(window, |_, window, app| {
                this.update(app, |this, cx| action(this, window, cx)).ok();
            })
            .ok();
        })
        .detach();
    }
}
