//! Metadata-only observation for explicit native debug scripts. Release is identity.
use gpui::{StatefulInteractiveElement, UniformList};

pub fn observe<E: StatefulInteractiveElement>(element: E, label: &'static str) -> E {
    #[cfg(debug_assertions)]
    if enabled() {
        return element.track_scroll(&handle(label));
    }
    let _ = label;
    element
}
pub fn uniform(element: UniformList, label: &'static str) -> UniformList {
    #[cfg(debug_assertions)]
    if enabled() {
        let h = STATE.with(|s| {
            s.borrow_mut()
                .uniforms
                .entry(label.into())
                .or_default()
                .clone()
        });
        return decorate(element.track_scroll(h), label);
    }
    let _ = label;
    element
}
pub fn decorate(element: UniformList, label: &'static str) -> UniformList {
    #[cfg(debug_assertions)]
    if enabled() {
        return element.with_decoration(Decoration(label));
    }
    let _ = label;
    element
}
#[cfg(debug_assertions)]
struct Decoration(&'static str);
#[cfg(debug_assertions)]
impl gpui::UniformListDecoration for Decoration {
    fn compute(
        &self,
        range: std::ops::Range<usize>,
        _: gpui::Bounds<gpui::Pixels>,
        _: gpui::Point<gpui::Pixels>,
        height: gpui::Pixels,
        count: usize,
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) -> gpui::AnyElement {
        use gpui::IntoElement;
        STATE.with(|s| {
            s.borrow_mut().uniform_meta.insert(
                self.0.into(),
                (count, range.end.saturating_sub(1), height.to_f64()),
            );
        });
        gpui::div().into_any_element()
    }
}
#[cfg(debug_assertions)]
pub use debug::*;
#[cfg(debug_assertions)]
mod debug {
    use gpui::{Bounds, EntityId, Pixels, Point, ScrollHandle, UniformListScrollHandle};
    use std::{cell::RefCell, collections::HashMap};
    #[derive(Default)]
    pub(super) struct Audit {
        enabled: bool,
        tabs: Option<[usize; 3]>,
        pub(super) handles: HashMap<String, ScrollHandle>,
        pub uniforms: HashMap<String, UniformListScrollHandle>,
        pub uniform_meta: HashMap<String, (usize, usize, f64)>,
        pub variables: HashMap<String, gpui::ListState>,
        watches: HashMap<EntityId, &'static str>,
        fields: HashMap<String, Snapshot>,
    }
    thread_local! {pub(super) static STATE:RefCell<Audit>=RefCell::default();}
    #[derive(Clone, Debug)]
    pub struct Snapshot {
        pub bounds: Bounds<Pixels>,
        pub offset: Point<Pixels>,
        pub max: gpui::Size<Pixels>,
        pub items: usize,
        pub bottom: usize,
        pub first_height: f64,
    }
    pub fn record_tabs(start: usize, end: usize, count: usize) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if s.enabled {
                s.tabs = Some([start, end, count]);
            }
        });
    }
    pub fn tab_range() -> Option<[usize; 3]> {
        STATE.with(|s| s.borrow().tabs)
    }
    pub fn enabled() -> bool {
        STATE.with(|s| s.borrow().enabled)
    }
    pub fn enable() {
        STATE.with(|s| s.borrow_mut().enabled = true);
    }
    pub fn handle(label: &str) -> ScrollHandle {
        STATE.with(|s| {
            s.borrow_mut()
                .handles
                .entry(label.into())
                .or_default()
                .clone()
        })
    }
    pub fn existing(label: &str, h: ScrollHandle) {
        if enabled() {
            STATE.with(|s| {
                s.borrow_mut().handles.insert(label.into(), h);
            });
        }
    }
    pub fn existing_uniform(label: &str, h: UniformListScrollHandle) {
        if enabled() {
            STATE.with(|s| {
                s.borrow_mut().uniforms.insert(label.into(), h);
            });
        }
    }
    pub fn watch_field(id: EntityId, label: &'static str) {
        STATE.with(|s| {
            s.borrow_mut().watches.insert(id, label);
        });
    }
    pub fn field(
        id: EntityId,
        bounds: Bounds<Pixels>,
        offset: Point<Pixels>,
        max: gpui::Size<Pixels>,
        items: usize,
    ) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(label) = s.watches.get(&id).copied() {
                s.fields.insert(
                    label.into(),
                    Snapshot {
                        bounds,
                        offset,
                        max,
                        items,
                        bottom: if max.height > gpui::px(0.) {
                            (((offset.y + bounds.size.height).to_f64()
                                / ((max.height + bounds.size.height).to_f64()
                                    / items.max(1) as f64))
                                .ceil() as usize)
                                .saturating_sub(1)
                                .min(items.saturating_sub(1))
                        } else {
                            items.saturating_sub(1)
                        },
                        first_height: 0.,
                    },
                );
            }
        });
    }
    pub fn variable(label: &str, state: gpui::ListState) {
        if enabled() {
            STATE.with(|s| {
                s.borrow_mut().variables.insert(label.into(), state);
            });
        }
    }
    pub fn snapshot(label: &str) -> Option<Snapshot> {
        STATE.with(|s| {
            let s = s.borrow();
            if let Some(v) = s.fields.get(label) {
                return Some(v.clone());
            }
            if let Some(v) = s.variables.get(label) {
                let bounds = v.viewport_bounds();
                let start = v.logical_scroll_top().item_ix;
                let bottom = (start..v.item_count())
                    .take_while(|i| {
                        v.bounds_for_item(*i)
                            .is_some_and(|b| b.top() < bounds.bottom())
                    })
                    .last()
                    .unwrap_or(start);
                let offset = v.scroll_px_offset_for_scrollbar();
                let max = v.max_offset_for_scrollbar();
                return Some(Snapshot {
                    bounds: v.viewport_bounds(),
                    offset,
                    max,
                    items: v.item_count(),
                    bottom,
                    first_height: v
                        .bounds_for_item(v.logical_scroll_top().item_ix)
                        .map_or(0., |b| b.size.height.to_f64()),
                });
            }
            let h = s
                .uniforms
                .get(label)
                .map(|h| h.0.borrow().base_handle.clone())
                .or_else(|| s.handles.get(label).cloned())?;
            let mut high = 1;
            while h.bounds_for_item(high - 1).is_some() {
                high *= 2;
            }
            let mut low = 0;
            while low < high {
                let mid = (low + high) / 2;
                if h.bounds_for_item(mid).is_some() {
                    low = mid + 1;
                } else {
                    high = mid;
                }
            }
            Some(Snapshot {
                bounds: h.bounds(),
                offset: h.offset(),
                max: h.max_offset(),
                items: s.uniform_meta.get(label).map_or(low, |v| v.0),
                bottom: s.uniform_meta.get(label).map_or(h.bottom_item(), |v| v.1),
                first_height: s.uniform_meta.get(label).map_or_else(
                    || h.bounds_for_item(0).map_or(0., |b| b.size.height.to_f64()),
                    |v| v.2,
                ),
            })
        })
    }
    pub fn all() -> Vec<(String, Snapshot)> {
        let keys = STATE.with(|s| {
            let s = s.borrow();
            s.handles
                .keys()
                .chain(s.uniforms.keys())
                .chain(s.fields.keys())
                .chain(s.variables.keys())
                .cloned()
                .collect::<Vec<_>>()
        });
        keys.into_iter()
            .filter_map(|k| snapshot(&k).map(|v| (k, v)))
            .collect()
    }
}

#[cfg(debug_assertions)]
pub fn nudge(key: &str, delta: gpui::Point<gpui::Pixels>) {
    if let Some(v) = STATE.with(|s| s.borrow().variables.get(key).cloned()) {
        if delta.y.abs() > gpui::px(100_000.) {
            v.scroll_to(gpui::ListOffset {
                item_ix: if delta.y < gpui::px(0.) {
                    v.item_count()
                } else {
                    0
                },
                offset_in_item: gpui::px(0.),
            });
        } else {
            v.scroll_by(-delta.y);
        }
        return;
    }
    let h = STATE
        .with(|s| {
            let s = s.borrow();
            s.uniforms
                .get(key)
                .map(|h| h.0.borrow().base_handle.clone())
                .or_else(|| s.handles.get(key).cloned())
        })
        .unwrap();
    let delta = if matches!(
        key,
        "request-tabs"
            | "request-editor-tabs"
            | "response-editor-tabs"
            | "flow-detail-url"
            | "flow-detail-next-url"
    ) && delta.x == gpui::px(0.)
    {
        gpui::point(delta.y, gpui::px(0.))
    } else {
        delta
    };
    h.set_offset(h.offset() + delta);
}
