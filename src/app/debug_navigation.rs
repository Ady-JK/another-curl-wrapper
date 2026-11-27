//! Native navigation geometry, reversal, reduced motion, and preference roundtrips.
use super::AcwApp;
use gpui::{Context, px, size};
impl AcwApp {
    pub(super) fn debug_navigation_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "compactwindow" => self.with_window(cx, |_, w, _| w.resize(size(px(960.), px(720.)))),
            "widewindow" => self.with_window(cx, |_, w, _| w.resize(size(px(1400.), px(900.)))),
            "drawerstart" => {
                self.appearance.reduced_motion = false;
                self.sidebar_motion = None;
                self.view_preferences.sidebar_collapsed = false;
                self.toggle_sidebar(cx);
                assert!(self.sidebar_motion.is_some());
            }
            "drawermid" => {
                let extent = self.sidebar_motion.expect("transition still active");
                assert!(extent > 44. && extent < self.sidebar_width(self.viewport_width) + 8.);
                assert_eq!(self.sidebar_extent(self.viewport_width), extent);
                eprintln!("ACW_DRAWER_MID_TRANSITION_OK");
            }
            "drawerclosed" => {
                assert!(self.view_preferences.sidebar_collapsed);
                assert!(self.sidebar_motion.is_none());
                assert_eq!(self.sidebar_extent(self.viewport_width), 44.);
                eprintln!("ACW_DRAWER_CLOSED_GEOMETRY_OK");
            }
            "draweropen" => self.toggle_sidebar(cx),
            "drawerreverse" => {
                let before = self.sidebar_motion.expect("opening");
                self.toggle_sidebar(cx);
                assert!(self.view_preferences.sidebar_collapsed);
                assert_eq!(self.sidebar_motion, Some(before));
                eprintln!("ACW_DRAWER_REVERSAL_OK");
            }
            "drawermotionoff" => {
                self.appearance.reduced_motion = true;
                self.toggle_sidebar(cx);
                assert!(!self.view_preferences.sidebar_collapsed);
                assert!(self.sidebar_motion.is_none());
                assert_eq!(
                    self.sidebar_extent(self.viewport_width),
                    self.sidebar_width(self.viewport_width) + 8.
                );
                self.appearance.reduced_motion = false;
                self.mark_dirty(cx);
                eprintln!("ACW_DRAWER_REDUCED_MOTION_OK");
            }
            "recentcollapse" => {
                assert!(!self.history.is_empty());
                self.view_preferences.history_height = 230.;
                self.view_preferences.history_collapsed = false;
                self.toggle_recent_runs(cx);
                assert!(self.view_preferences.history_collapsed);
                self.toggle_recent_runs(cx);
                assert!(!self.view_preferences.history_collapsed);
                assert_eq!(self.view_preferences.history_height, 230.);
                self.toggle_recent_runs(cx);
                eprintln!("ACW_RECENT_COLLAPSE_RETAINS_SIZE_OK");
            }
            "recentrestore" => {
                assert!(self.view_preferences.history_collapsed);
                assert_eq!(self.view_preferences.history_height, 230.);
                eprintln!("ACW_RECENT_COLLAPSE_RESTART_OK");
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
