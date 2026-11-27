//! Persistent variable-height lists, invalidated when their content or metrics change.
use gpui::{FocusHandle, ListAlignment, ListState, px};
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash, Hasher},
};
#[derive(Default)]
pub(super) struct VirtualLists(
    RefCell<HashMap<&'static str, Cached>>,
    RefCell<HashMap<&'static str, usize>>,
);
struct Cached {
    key: u64,
    revision: u64,
    content: u64,
    width: i32,
    count: usize,
    state: ListState,
}
pub(super) fn hash(value: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}
impl VirtualLists {
    pub fn reveal(&self, label: &'static str, index: usize) {
        self.1.borrow_mut().insert(label, index);
    }

    pub fn state(
        &self,
        label: &'static str,
        key: u64,
        count: usize,
        width: f32,
        content: u64,
        focus: impl FnOnce() -> Vec<Option<FocusHandle>>,
    ) -> ListState {
        let revision = crate::ui::theme::font_revision();
        let width = (width * 10.).round() as i32;
        let mut entries = self.0.borrow_mut();
        let c = entries.entry(label).or_insert_with(|| Cached {
            key,
            revision,
            content,
            width,
            count: 0,
            state: ListState::new(0, ListAlignment::Top, px(40.)),
        });
        if c.key != key
            || c.revision != revision
            || c.width != width
            || c.count != count
            || c.content != content
        {
            let top = c.state.logical_scroll_top();
            c.state.splice_focusable(0..c.count, focus());
            // GPUI 0.2.2 clamps wheel deltas to measured heights. Measure once
            // per content/metric revision so fast gestures reach unvisited rows.
            c.state.clone().measure_all();
            if c.key == key {
                c.state.scroll_to(top);
            } else {
                c.state.scroll_to(gpui::ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                });
            }
            c.content = content;
            c.key = key;
            c.revision = revision;
            c.width = width;
            c.count = count;
        }
        if let Some(index) = self.1.borrow_mut().remove(label) {
            c.state.scroll_to(gpui::ListOffset {
                item_ix: index.min(count.saturating_sub(1)),
                offset_in_item: px(0.),
            });
        }
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::variable(label, c.state.clone());
        c.state.clone()
    }
}
