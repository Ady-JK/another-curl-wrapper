//! App display preferences are global, independent of the selected project.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub appearance: crate::domain::appearance::AppearancePreferences,
    pub view: crate::domain::layout::ViewPreferences,
    pub request_height: f32,
    pub show_compare: bool,
    pub vim: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: Default::default(),
            view: Default::default(),
            request_height: 300.,
            show_compare: true,
            vim: false,
        }
    }
}
impl Preferences {
    pub fn sanitize(&mut self) {
        self.view.sanitize();
        self.appearance.sanitize();
        if !self.request_height.is_finite() || self.request_height < 190. {
            self.request_height = 300.;
        }
        self.request_height = self.request_height.min(3000.);
    }
}
