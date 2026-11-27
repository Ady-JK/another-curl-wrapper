//! Explicit scope and recovery guidance before removing an item.
use super::overlay::card;
use crate::{
    app::{AcwApp, organization::Target, removal::RemovalTarget},
    ui::{
        components::{icon_button, primary_button, secondary_button},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_removal_card(
        &self,
        target: &RemovalTarget,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (title, scope, recovery, action) = match target {
            RemovalTarget::Project(id) => {
                let project = self.projects.catalog.projects.iter().find(|p| &p.id == id);
                (
                    format!(
                        "Move {} to Trash?",
                        project.map_or("project", |p| p.name.as_str())
                    ),
                    project.map_or_else(|| "Project no longer exists.".into(), |p| p.summary()),
                    "Restore this project from Projects → Trash, even after restarting. Its saved workspace stays on this device.",
                    "Move to Trash",
                )
            }
            RemovalTarget::Item(target) => {
                let scope = match target {
                    Target::Request(_) => {
                        "This request will be removed from its collection.".into()
                    }
                    Target::Folder(id) => {
                        let ids = acw::domain::organization::subtree_ids(&self.folders, id);
                        let requests = self
                            .requests
                            .iter()
                            .filter(|r| r.folder.as_ref().is_some_and(|id| ids.contains(id)))
                            .count();
                        format!(
                            "{} requests · {} nested folders will be removed.",
                            requests,
                            ids.len().saturating_sub(1)
                        )
                    }
                    Target::Root => "".into(),
                };
                (
                    format!("Delete {}?", self.target_label(target, cx)),
                    scope,
                    "Undo from the collection menu or command palette before closing ACW. Up to 20 organization changes can be undone.",
                    "Delete",
                )
            }
        };
        card(500., cx)
            .child(
                div()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .child(icon(Icon::Trash, px(24.), theme::BAD))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                icon_button("removal-close", Icon::Close).on_click(
                                    cx.listener(|this, _, w, cx| this.close_overlay(w, cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(scope),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(recovery),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_3()
                    .px_6()
                    .py_4()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        secondary_button("removal-cancel", "Cancel")
                            .h(px(36.))
                            .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                    )
                    .child(
                        primary_button("removal-confirm", action, None)
                            .on_click(cx.listener(|this, _, w, cx| this.confirm_removal(w, cx))),
                    ),
            )
    }
}
