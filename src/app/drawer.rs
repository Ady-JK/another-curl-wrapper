//! One frame clock drives drawer and workbench geometry; no fixed-rate timer.
use super::{AcwApp, MainView};
use acw::domain::layout::{DrawerSpring, PaneLayout};
use gpui::{Context, Window};
use std::time::Instant;
pub(super) struct DrawerTransition {
    spring: DrawerSpring,
    started: Instant,
    pub layout: PaneLayout,
    pub target_extent: f32,
}
impl AcwApp {
    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let from = self.sidebar_extent(self.viewport_width);
        let velocity = self.sidebar_transition.as_ref().map_or(0., |m| {
            m.spring.sample(m.started.elapsed().as_secs_f32()).velocity
        });
        self.view_preferences.sidebar_collapsed = !self.view_preferences.sidebar_collapsed;
        let to = if self.view_preferences.sidebar_collapsed {
            44.
        } else {
            self.sidebar_width(self.viewport_width) + 8.
        };
        self.sidebar_motion_generation = self.sidebar_motion_generation.wrapping_add(1);
        self.sidebar_motion = None;
        self.sidebar_transition = None;
        if self.projects.active.is_some()
            && self.view != MainView::Settings
            && !self.appearance.reduced_motion
            && (from - to).abs() > 0.2
        {
            self.sidebar_motion = Some(from);
            self.sidebar_transition = Some(DrawerTransition {
                spring: DrawerSpring {
                    from,
                    target: to,
                    velocity,
                },
                started: Instant::now(),
                layout: self
                    .view_preferences
                    .effective_layout(self.viewport_width - to),
                target_extent: to,
            });
        }
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn advance_drawer(&mut self, _window: &Window) {
        let Some(motion) = &self.sidebar_transition else {
            return;
        };
        let sample = motion.spring.sample(motion.started.elapsed().as_secs_f32());
        if sample.settled
            || self.appearance.reduced_motion
            || self.projects.active.is_none()
            || self.view == MainView::Settings
        {
            self.sidebar_transition = None;
            self.sidebar_motion = None;
        } else {
            self.sidebar_motion = Some(
                sample
                    .position
                    .clamp(44., self.sidebar_width(self.viewport_width) + 8.),
            );
        }
        // The workbench AnimationElement schedules the next display frame. Sampling
        // once here keeps sidebar width and request layout on the same position.
    }
    pub(super) fn workbench_layout(&self, available: f32) -> PaneLayout {
        self.sidebar_transition.as_ref().map_or_else(
            || self.view_preferences.effective_layout(available),
            |m| m.layout,
        )
    }
    pub(super) fn capture_stacked(&self) -> bool {
        let extent = self.sidebar_transition.as_ref().map_or_else(
            || self.sidebar_extent(self.viewport_width),
            |m| m.target_extent,
        );
        self.viewport_width - extent < 620.
    }
    pub(super) fn toggle_recent_runs(&mut self, cx: &mut Context<Self>) {
        self.view_preferences.history_collapsed = !self.view_preferences.history_collapsed;
        self.mark_dirty(cx);
        cx.notify();
    }
}
