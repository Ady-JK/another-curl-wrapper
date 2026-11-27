//! Native UI-controller fixtures; never compiled into release binaries.
use super::{
    AcwApp, MainView,
    app_settings::SettingsSection,
    organization::{OrganizationMode, Target},
    overlay::Overlay,
};
use acw::domain::{Environment, layout::PaneLayout};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_ui_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "closeoverlay" => {
                self.with_window(cx, |this, window, cx| this.close_overlay(window, cx))
            }
            "settingsnetwork" => self.with_window(cx, |this, window, cx| {
                this.open_settings(window, cx);
                this.settings_section = SettingsSection::Network;
            }),
            "settingsabout" => self.with_window(cx, |this, window, cx| {
                this.open_settings(window, cx);
                this.settings_section = SettingsSection::About;
            }),
            "uicheck" => self.with_window(cx, |this, window, cx| {
                let tabs = this.open_tabs.clone();
                let history = this.history.len();
                this.open_settings(window, cx);
                assert_eq!(this.view, MainView::Settings);
                assert!(this.settings_tab_open && this.overlay.is_none());
                this.send_active(cx);
                assert_eq!(this.history.len(), history);
                assert!(this.requests.iter().all(|r| r.in_flight.is_none()));
                this.proxy_field
                    .update(cx, |f, cx| f.set_text("http://127.0.0.1:3128", cx));
                this.open_settings(window, cx);
                assert_eq!(this.proxy_field.read(cx).text(), "http://127.0.0.1:3128");
                this.proxy_field.update(cx, |f, cx| f.set_text("", cx));
                this.run_command(super::palette::PaletteAction::CloseTab, window, cx);
                assert!(!this.settings_tab_open);
                assert_eq!(this.open_tabs, tabs);
                this.open_settings(window, cx);
                this.toggle_keyboard_hints(cx);
                assert!(this.view_preferences.keyboard_hints);
                this.toggle_keyboard_hints(cx);
                this.close_app_settings(cx);
                assert_eq!(this.open_tabs, tabs);
                this.toggle_request_pane(cx);
                assert!(
                    this.view_preferences.request_collapsed
                        && !this.view_preferences.response_collapsed
                );
                this.toggle_response_pane(cx);
                assert!(
                    !this.view_preferences.request_collapsed
                        && this.view_preferences.response_collapsed
                );
                this.toggle_response_pane(cx);
                this.toggle_sidebar(cx);
                assert!(this.view_preferences.sidebar_collapsed);
                this.toggle_sidebar(cx);
                this.set_layout(PaneLayout::Stacked, cx);
                this.set_layout(PaneLayout::SideBySide, cx);
                this.organize(
                    OrganizationMode::Menu(Target::Request(this.active)),
                    window,
                    cx,
                );
                assert_eq!(this.overlay, Some(Overlay::Organization));
                this.close_overlay(window, cx);
                this.environments = vec![
                    Environment {
                        name: "Local".into(),
                        variables: vec![],
                    },
                    Environment {
                        name: "Staging".into(),
                        variables: vec![],
                    },
                ];
                this.open_environment_picker(window, cx);
                assert_eq!(this.overlay, Some(Overlay::EnvironmentPicker));
                this.activate_environment(Some(1), window, cx);
                assert_eq!(this.active_environment, Some(1));
                this.open_environments(window, cx);
                this.remove_environment(cx);
                assert_eq!(this.environment_editor.draft.len(), 1);
                this.close_overlay(window, cx);
                assert_eq!(this.environments.len(), 2);
                this.activate_environment(None, window, cx);
                this.open_actions(window, cx);
                assert_eq!(this.overlay, Some(Overlay::Actions));
                this.close_overlay(window, cx);
                this.settings_section = SettingsSection::General;
                eprintln!("ACW_SPLIT_SETTINGS_MENUS_OK");
            }),
            "uiseed" => {
                self.view_preferences.layout = PaneLayout::Stacked;
                self.view_preferences.sidebar_collapsed = true;
                self.view_preferences.request_collapsed = true;
                self.view_preferences.keyboard_hints = true;
                self.mark_dirty(cx);
            }
            "uirestore" => {
                assert_eq!(self.view_preferences.layout, PaneLayout::Stacked);
                assert!(
                    self.view_preferences.sidebar_collapsed
                        && self.view_preferences.request_collapsed
                        && self.view_preferences.keyboard_hints
                );
                eprintln!("ACW_UI_PREFERENCES_RELAUNCH_OK");
            }
            "showrequestmenu" => self.with_window(cx, |this, window, cx| {
                this.organize(
                    OrganizationMode::Menu(Target::Request(this.active)),
                    window,
                    cx,
                );
                this.menu_anchor = (230., 180.);
            }),
            "showactions" => self.with_window(cx, |this, window, cx| this.open_actions(window, cx)),
            "showenvpicker" => self.with_window(cx, |this, window, cx| {
                this.open_environment_picker(window, cx)
            }),
            "layoutsplit" => self.set_layout(PaneLayout::SideBySide, cx),
            "layoutstack" => self.set_layout(PaneLayout::Stacked, cx),
            _ => return false,
        }
        true
    }
}
