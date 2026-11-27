//! Local native controller checks. No user data or synthetic OS input.
use super::{AcwApp, MainView, organization::OrganizationMode as Mode};
use crate::ui::theme;
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_chrome_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "chromecheck" => self.with_window(cx, |this, w, cx| {
                let tabs = this.open_tabs.clone();
                let count = this.requests.len();
                let catalog = this.projects.catalog.clone();
                for origin in [MainView::Requests, MainView::Capture] {
                    this.view = origin;
                    this.open_settings(w, cx);
                    this.open_settings(w, cx);
                    assert!(this.view == MainView::Settings && this.settings_tab_open);
                    assert_eq!(
                        this.sidebar_extent(w.viewport_size().width.to_f64() as f32),
                        0.
                    );
                    assert_eq!(this.main_width(w), w.viewport_size().width.to_f64() as f32);
                    this.close_app_settings(cx);
                    assert_eq!(this.view, origin);
                }
                this.view = MainView::Requests;
                assert_eq!(this.open_tabs, tabs);
                assert_eq!(this.requests.len(), count);
                assert!(this.projects.catalog == catalog);
                this.organize(Mode::ProjectName(None), w, cx);
                this.apply_organization_name(w, cx);
                assert!(this.organization.error.is_some());
                assert!(this.projects.catalog == catalog);
                this.close_overlay(w, cx);
                eprintln!("ACW_FULL_PAGE_SETTINGS_RETURN_AND_EMPTY_FORM_OK");
            }),
            "motioncheck" => {
                self.appearance.reduced_motion = true;
                self.appearance.transparency = false;
                self.mark_dirty(cx);
                cx.refresh_windows();
            }
            "motionassert" => {
                assert!(theme::reduced_motion());
                assert_eq!(theme::motion_duration(180).as_millis(), 1);
                assert_eq!(theme::chrome_background().a, 1.);
                self.reset_typography(cx);
                assert!(self.appearance.reduced_motion && !self.appearance.transparency);
                eprintln!("ACW_REDUCED_MOTION_SOLID_CHROME_OK");
            }
            "motionduring" => {
                assert!(self.appearance.reduced_motion && theme::reduced_motion());
                assert!(self.active_draft().in_flight.is_some());
                eprintln!("ACW_REDUCED_MOTION_REQUEST_IN_FLIGHT_OK");
            }
            "motioncomplete" => {
                assert!(self.active_draft().in_flight.is_none());
                assert!(self.active_draft().shown_body.is_some());
                eprintln!("ACW_REDUCED_MOTION_REQUEST_COMPLETED_OK");
            }
            "motionrestore" => {
                assert!(self.appearance.reduced_motion && !self.appearance.transparency);
                eprintln!("ACW_MOTION_RESTART_OK");
            }
            "dialogshow" => self.with_window(cx, |this, w, cx| {
                this.organize(Mode::ProjectName(None), w, cx)
            }),
            _ => return false,
        }
        true
    }
}
