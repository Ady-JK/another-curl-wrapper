//! A compact tree: names stay visible; occasional actions live behind the row menu.
use crate::ui::theme::rgb;
use crate::{
    app::{
        AcwApp,
        organization::{OrganizationMode as Mode, Target},
    },
    ui::{
        components::icon_button,
        icons::{Icon, icon},
        theme,
    },
};
use gpui::{Context, FontWeight, MouseButton, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_request_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let visible: std::collections::HashSet<_> =
            self.matching_requests(cx).into_iter().collect();
        let searching = !self.search.read(cx).text().trim().is_empty();
        let requests = self
            .requests
            .iter()
            .enumerate()
            .filter(|(_, d)| visible.contains(&d.id))
            .map(|(i, d)| (i, d.folder.as_deref()))
            .collect::<Vec<_>>();
        let rows = acw::domain::organization::visible::rows(
            &self.folders,
            &requests,
            &self.collapsed_folders,
            searching,
        );
        let empty_search = rows.is_empty() && searching;
        let key = super::super::virtual_lists::hash(&self.projects.active);
        let content = super::super::virtual_lists::hash(&rows);
        let state = self.lists.state(
            "request-tree",
            key,
            rows.len(),
            self.sidebar_width(self.viewport_width),
            content,
            || vec![None; rows.len()],
        );
        let tree = gpui::list(
            state,
            cx.processor(move |this, index: usize, _, cx| {
                let row = rows[index];
                match row.item {
                    acw::domain::organization::visible::Item::Folder(i) => this
                        .render_tree_folder(i, row.depth, searching, cx)
                        .into_any_element(),
                    acw::domain::organization::visible::Item::Request(i) => this
                        .render_tree_request(i, row.depth, cx)
                        .into_any_element(),
                }
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let tree = if empty_search {
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child("No requests match")
                .into_any_element()
        } else {
            tree.into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child("COLLECTIONS"),
                    )
                    .child(
                        icon_button("collection-menu", Icon::Plus).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.organize(Mode::Menu(Target::Root), window, cx)
                            },
                        )),
                    ),
            )
            .child(tree)
    }
    fn render_tree_folder(
        &self,
        index: usize,
        depth: usize,
        searching: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let folder = &self.folders[index];
        let collapsed = !searching && self.collapsed_folders.contains(&folder.id);
        let mut list = div().w_full().flex().flex_col().gap_1().pb_1();
        let id = folder.id.clone();
        let target = Target::Folder(id.clone());
        let menu_target = target.clone();
        let payload = crate::app::project_drag::ProjectDrag {
            project: self.projects.active.clone().unwrap_or_default(),
            item: acw::domain::organization::drag::Item::Folder(folder.id.clone()),
            label: folder.name.clone(),
        };
        let inside = folder.id.clone();
        let before = folder.id.clone();
        list = list.child(
            div()
                .id(gpui::SharedString::from(format!(
                    "folder-insert-{}",
                    folder.id
                )))
                .h(px(4.))
                .rounded_full()
                .drag_over::<crate::app::project_drag::ProjectDrag>(|s, _, _, _| {
                    s.bg(rgb(theme::ACCENT))
                })
                .on_drop(cx.listener(
                    move |this, p: &crate::app::project_drag::ProjectDrag, _, cx| {
                        this.drop_item(
                            p,
                            acw::domain::organization::drag::Destination::BeforeFolder(
                                before.clone(),
                            ),
                            cx,
                        )
                    },
                )),
        );
        list = list.child(
            div()
                .id(gpui::SharedString::from(format!(
                    "folder-row-{}",
                    folder.id
                )))
                .flex()
                .items_center()
                .gap_1()
                .h(px(30.))
                .pl(px(depth as f32 * 12.))
                .rounded_md()
                .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                .drag_over::<crate::app::project_drag::ProjectDrag>(|s, _, _, _| {
                    s.bg(rgb(theme::BG_ACTIVE))
                        .border_1()
                        .border_color(rgb(theme::BORDER_STRONG))
                })
                .on_drag(
                    payload,
                    |p: &crate::app::project_drag::ProjectDrag, _, _, cx| cx.new(|_| p.clone()),
                )
                .on_drop(cx.listener(
                    move |this, p: &crate::app::project_drag::ProjectDrag, _, cx| {
                        this.drop_item(
                            p,
                            acw::domain::organization::drag::Destination::Inside(inside.clone()),
                            cx,
                        )
                    },
                ))
                .child(
                    icon_button(
                        gpui::SharedString::from(format!("folder-collapse-{}", folder.id)),
                        if collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_folder(&id, cx);
                    })),
                )
                .child(icon(Icon::Folder, px(14.), theme::TEXT_DIM))
                .child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "folder-toggle-{}",
                            folder.id
                        )))
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(folder.name.clone())
                        .on_click({
                            let id = folder.id.clone();
                            cx.listener(move |this, _, _, cx| {
                                this.select_collection(id.clone(), cx)
                            })
                        }),
                )
                .child(self.organization_menu_button(
                    target,
                    gpui::SharedString::from(format!("folder-menu-{}", folder.id)),
                    cx,
                ))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        this.organize(Mode::Menu(menu_target.clone()), window, cx)
                    }),
                ),
        );
        list
    }
    fn render_tree_request(&self, index: usize, depth: usize, cx: &mut Context<Self>) -> gpui::Div {
        let draft = &self.requests[index];
        let id = draft.id;
        let target = Target::Request(id);
        let payload = crate::app::project_drag::ProjectDrag {
            project: self.projects.active.clone().unwrap_or_default(),
            item: acw::domain::organization::drag::Item::Request(draft.stable_id.clone()),
            label: draft.label(cx),
        };
        let before = draft.stable_id.clone();
        div().pb_1().child(
            div()
                .id(("request-row", id as usize))
                .flex()
                .items_center()
                .gap_1()
                .h(px(32.))
                .pl(px(8. + depth as f32 * 12.))
                .rounded_md()
                .cursor_pointer()
                .when(
                    id == self.active && !self.projects.overview && self.open_tabs.contains(&id),
                    |row| row.bg(rgb(theme::BG_ACTIVE)),
                )
                .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                .border_t_1()
                .border_color(rgb(theme::BG_SIDEBAR))
                .drag_over::<crate::app::project_drag::ProjectDrag>(|s, _, _, _| {
                    s.border_color(rgb(theme::ACCENT))
                })
                .on_drag(
                    payload,
                    |p: &crate::app::project_drag::ProjectDrag, _, _, cx| cx.new(|_| p.clone()),
                )
                .on_drop(cx.listener(
                    move |this, p: &crate::app::project_drag::ProjectDrag, _, cx| {
                        this.drop_item(
                            p,
                            acw::domain::organization::drag::Destination::BeforeRequest(
                                before.clone(),
                            ),
                            cx,
                        )
                    },
                ))
                .child(
                    div()
                        .w(px(43.))
                        .flex_none()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::method_color(draft.method)))
                        .child(draft.method.as_str()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_sm()
                        .child(draft.label(cx)),
                )
                .child(self.organization_menu_button(
                    target.clone(),
                    ("request-menu", id as usize),
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.open_request(id, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, window, cx| {
                        this.organize(Mode::Menu(target.clone()), window, cx)
                    }),
                ),
        )
    }
    fn organization_menu_button(
        &self,
        target: Target,
        id: impl Into<gpui::ElementId>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .px_1()
            .rounded_md()
            .cursor_pointer()
            .text_color(rgb(theme::TEXT_DIM))
            .hover(|s| s.bg(rgb(theme::BG_ACTIVE)).text_color(rgb(theme::TEXT)))
            .child("···")
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.organize(Mode::Menu(target.clone()), window, cx);
            }))
    }
}
