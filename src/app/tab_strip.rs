//! Measure tab labels only when their content/font changes; mount the viewport only.
use crate::ui::theme;
use gpui::{ScrollHandle, TextRun, Window, font, point, px};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ops::Range,
};
#[derive(Default)]
pub(super) struct TabStrip(RefCell<State>);
#[derive(Default)]
struct State {
    workspace: Option<String>,
    revision: u64,
    labels: HashMap<u64, (String, String, f32)>,
    prefix: Vec<f32>,
    active: Option<u64>,
    scroll: ScrollHandle,
}
pub(super) struct WindowedTabs {
    pub range: Range<usize>,
    pub left: f32,
    pub right: f32,
    pub scroll: ScrollHandle,
    pub widths: Vec<f32>,
    pub ids: Vec<u64>,
}
impl TabStrip {
    pub fn prepare(
        &self,
        workspace: &Option<String>,
        tabs: Vec<(u64, String, String)>,
        active: u64,
        viewport: f32,
        w: &Window,
    ) -> WindowedTabs {
        let mut s = self.0.borrow_mut();
        let rev = theme::font_revision();
        if s.workspace != *workspace {
            s.workspace = workspace.clone();
            s.scroll = ScrollHandle::new();
            s.active = None;
            s.labels.clear();
        }
        if s.revision != rev {
            s.labels.clear();
            s.revision = rev;
        }
        let ids = tabs.iter().map(|t| t.0).collect::<HashSet<_>>();
        s.labels.retain(|id, _| ids.contains(id));
        let measure = |text: &str, mono: bool| {
            let run = TextRun {
                len: text.len(),
                font: font(if mono {
                    theme::font_mono()
                } else {
                    theme::font_ui()
                }),
                color: theme::rgb(theme::TEXT).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            w.text_system()
                .shape_line(
                    text.to_owned().into(),
                    w.rem_size() * if mono { 0.75 } else { 0.875 },
                    &[run],
                    None,
                )
                .width
                .to_f64() as f32
        };
        let mut widths = Vec::with_capacity(tabs.len());
        let mut prefix = vec![0.];
        for (id, label, method) in &tabs {
            if !s
                .labels
                .get(id)
                .is_some_and(|(l, m, _)| l == label && m == method)
            {
                let width = measure(label, false).min(160.) + measure(method, true) + 62.;
                s.labels.insert(*id, (label.clone(), method.clone(), width));
            }
            let width = s.labels[id].2;
            widths.push(width);
            prefix.push(prefix.last().unwrap() + width);
        }
        let mut offset = -s.scroll.offset().x.to_f64() as f32;
        if s.active != Some(active) {
            if let Some(i) = tabs.iter().position(|t| t.0 == active) {
                if prefix[i] < offset {
                    offset = prefix[i];
                } else if prefix[i + 1] > offset + viewport {
                    offset = (prefix[i + 1] - viewport).max(0.);
                }
                s.scroll.set_offset(point(px(-offset), px(0.)));
            }
            s.active = Some(active);
        }
        let range = acw::domain::layout::horizontal::visible(&prefix, offset, viewport, 200.);
        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::record_tabs(range.start, range.end, tabs.len());
        let left = prefix[range.start];
        let right = prefix.last().unwrap() - prefix[range.end];
        s.prefix = prefix;
        WindowedTabs {
            ids: tabs.iter().map(|t| t.0).collect(),
            range,
            left,
            right,
            widths,
            scroll: s.scroll.clone(),
        }
    }
}
