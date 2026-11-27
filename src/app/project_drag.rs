//! Native GPUI drag payloads contain stable identities and a display label only.
use super::AcwApp;
use crate::ui::theme;
use crate::ui::theme::rgb;
use acw::domain::organization::drag::{self, Destination, Item, RequestPosition};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
#[derive(Clone)]
pub(super) struct ProjectDrag {
    pub project: String,
    pub item: Item,
    pub label: String,
}
impl Render for ProjectDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(theme::BG_RAISED))
            .border_1()
            .border_color(rgb(theme::BORDER_STRONG))
            .shadow_lg()
            .text_sm()
            .text_color(rgb(theme::TEXT))
            .child(self.label.clone())
    }
}
impl AcwApp {
    pub(super) fn drop_item(
        &mut self,
        payload: &ProjectDrag,
        destination: Destination,
        cx: &mut Context<Self>,
    ) {
        if self.projects.active.as_deref() != Some(&payload.project) {
            return;
        }
        let mut folders = self.folders.clone();
        let mut positions: Vec<_> = self
            .requests
            .iter()
            .filter(|d| Some(d.id) != self.projects.scratch)
            .map(|d| RequestPosition {
                id: d.stable_id.clone(),
                folder: d.folder.clone(),
            })
            .collect();
        if let Err(e) = drag::apply(&mut folders, &mut positions, &payload.item, &destination) {
            self.show_toast(e, cx);
            return;
        }
        self.remember_organization();
        self.folders = folders;
        let parents: std::collections::HashMap<_, _> = positions
            .iter()
            .map(|p| (p.id.as_str(), &p.folder))
            .collect();
        for d in &mut self.requests {
            if let Some(parent) = parents.get(d.stable_id.as_str()) {
                d.folder = (*parent).clone();
            }
        }
        let order: std::collections::HashMap<_, _> = positions
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.as_str(), i))
            .collect();
        self.requests.sort_by_key(|d| {
            order
                .get(d.stable_id.as_str())
                .copied()
                .unwrap_or(usize::MAX)
        });
        if let Destination::Inside(id) = destination {
            self.collapsed_folders.remove(&id);
        }
        self.organization_changed("Moved · Undo available", cx);
    }
}
