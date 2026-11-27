//! Prepared immutable labels and one scroll handle per displayed flow.
use super::{AcwApp, MainView, request::ResponseTab};
use acw::{
    domain::{PhaseState, RedirectStep},
    format::{flow_url_preview, format_duration},
};
use gpui::{Context, ScrollHandle, SharedString, UniformListScrollHandle};
use std::sync::Arc;
pub(super) struct FlowRow {
    pub step: Arc<RedirectStep>,
    pub preview: SharedString,
    pub full_url: SharedString,
    pub next_url: Option<SharedString>,
    pub elapsed: SharedString,
    pub phases: Vec<(&'static str, SharedString)>,
    pub connection: SharedString,
    pub ratio: f32,
}
#[cfg(debug_assertions)]
#[derive(Default)]
pub(super) struct FlowLayout {
    pub list_right: f32,
    pub timing_right: f32,
}
#[derive(Default)]
pub(super) struct FlowView {
    pub viewport_height: std::rc::Rc<std::cell::Cell<f32>>,
    #[cfg(debug_assertions)]
    pub layout: std::rc::Rc<std::cell::RefCell<FlowLayout>>,
    pub anchor: Option<u64>,
    pub rows: Arc<Vec<FlowRow>>,
    pub selected: Option<u64>,
    pub scroll: UniformListScrollHandle,
    pub details_scroll: ScrollHandle,
    pub url_scroll: ScrollHandle,
    #[cfg(debug_assertions)]
    pub prepared_count: usize,
    #[cfg(debug_assertions)]
    pub last_range: Option<(usize, usize)>,
}
impl AcwApp {
    /// Called before rendering, not from the list's scroll callback.
    pub(super) fn sync_flow_view(&mut self) {
        if self.view != MainView::Requests {
            return;
        }
        let draft = self.active_draft();
        if draft.response_tab != ResponseTab::Redirects {
            return;
        }
        let Some(shown) = draft.shown_run else {
            return;
        };
        let anchor = self.redirect_flow_number(draft, shown);
        if self.flow_view.anchor == Some(anchor) {
            return;
        }
        let Some(flow) = self.history.flow(anchor) else {
            return;
        };
        let longest = flow
            .hops
            .iter()
            .map(|s| s.elapsed)
            .max()
            .unwrap_or_default()
            .as_secs_f64();
        let rows = flow
            .hops
            .iter()
            .map(|step| FlowRow {
                step: step.clone(),
                preview: flow_url_preview(&step.url).into(),
                full_url: step.url.clone().into(),
                next_url: step.next.as_ref().map(|n| n.url.clone().into()),
                elapsed: format_duration(step.elapsed).into(),
                phases: step
                    .phases
                    .iter()
                    .map(|p| {
                        (
                            p.kind.label(),
                            match p.state {
                                PhaseState::Measured { length, .. } => {
                                    format_duration(length).into()
                                }
                                PhaseState::Skipped(why) => match why {
                                    "no lookup needed (IP address)" => "IP address",
                                    "not used (plain HTTP)" => "Not used · HTTP",
                                    "reused connection" => "Reused",
                                    "no response" => "No response",
                                    _ => "Not reached",
                                }
                                .into(),
                            },
                        )
                    })
                    .collect(),
                connection: step
                    .http_version
                    .as_ref()
                    .map(|v| {
                        format!(
                            "{v} · {}",
                            if step.reused {
                                "Reused connection"
                            } else {
                                "New connection"
                            }
                        )
                    })
                    .unwrap_or_else(|| "No HTTP response recorded".into())
                    .into(),
                ratio: if longest > 0. {
                    (step.elapsed.as_secs_f64() / longest) as f32
                } else {
                    0.
                },
            })
            .collect();
        self.flow_view.anchor = Some(anchor);
        self.flow_view.rows = Arc::new(rows);
        self.flow_view.selected = None;
        self.flow_view.scroll = UniformListScrollHandle::new();
        self.flow_view.details_scroll = ScrollHandle::new();
        self.flow_view.url_scroll = ScrollHandle::new();
        #[cfg(debug_assertions)]
        {
            self.flow_view.prepared_count += 1;
            self.flow_view.last_range = None;
        }
    }
    pub(super) fn select_flow_step(&mut self, anchor: u64, number: u64, cx: &mut Context<Self>) {
        if self.flow_view.anchor != Some(anchor) {
            return;
        }
        let Some(index) = self
            .flow_view
            .rows
            .iter()
            .position(|r| r.step.number == number)
        else {
            return;
        };
        self.flow_view.selected = Some(number);
        self.flow_view
            .scroll
            .scroll_to_item(index, gpui::ScrollStrategy::Bottom);
        self.flow_view.details_scroll = ScrollHandle::new();
        self.flow_view.url_scroll = ScrollHandle::new();
        cx.notify();
    }
    pub(super) fn close_flow_details(&mut self, cx: &mut Context<Self>) {
        self.flow_view.selected = None;
        cx.notify();
    }
}
