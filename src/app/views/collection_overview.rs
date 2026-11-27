//! A calm launcher and collection overview, including the zero-open-tab state.
use crate::ui::theme::rgb;
use crate::{
    app::{AcwApp, organization::OrganizationMode as Mode, project_drag::ProjectDrag},
    ui::{
        components::{icon_button, primary_button},
        icons::{Icon, icon},
        theme,
    },
};
use acw::domain::organization::drag::{Destination, Item};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_collection_overview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.projects.collection.as_deref();
        let title = self
            .folders
            .iter()
            .find(|f| Some(f.id.as_str()) == selected)
            .map_or("Collections", |f| f.name.as_str());
        let mut ids = std::collections::HashSet::new();
        if let Some(id) = selected {
            ids.insert(id.to_owned());
        }
        loop {
            let n = ids.len();
            for f in &self.folders {
                if f.parent.as_ref().is_some_and(|p| ids.contains(p)) {
                    ids.insert(f.id.clone());
                }
            }
            if ids.len() == n {
                break;
            }
        }
        let requests: Vec<_> = self
            .requests
            .iter()
            .filter(|d| {
                Some(d.id) != self.projects.scratch
                    && d.folder.as_ref().is_some_and(|id| ids.contains(id))
            })
            .map(|d| d.id)
            .collect();
        let count = requests.len();
        let rows = gpui::uniform_list(
            gpui::SharedString::from(format!("collection-{}", selected.unwrap_or_default())),
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|i| {
                        requests
                            .get(i)
                            .and_then(|id| this.render_collection_row(*id, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .map(|s| crate::ui::scroll_audit::uniform(s, "collection-overview"))
        .flex_1()
        .min_h_0();
        let has_collection = selected.is_some();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_8()
            .gap_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon(Icon::Folder, px(28.), theme::TEXT_MUTED))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title.to_owned()),
                            )
                            .child(div().text_sm().text_color(rgb(theme::TEXT_DIM)).child(
                                format!(
                                    "{count} requests · Drag to reorder or move between collections"
                                ),
                            )),
                    )
                    .child(div().flex_1())
                    .child(
                        icon_button("overview-add", Icon::Plus).on_click(cx.listener(
                            move |this, _, window, cx| {
                                if has_collection {
                                    this.new_request(window, cx)
                                } else {
                                    this.organize(Mode::NewFolder(None), window, cx)
                                }
                            },
                        )),
                    ),
            )
            .when(count == 0, |s| {
                s.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(icon(Icon::File, px(36.), theme::TEXT_DIM))
                        .child(div().text_base().child(if has_collection {
                            "Make your first request"
                        } else {
                            "Start with a collection"
                        }))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child("Give it a name. Keep related work together."),
                        )
                        .child(
                            primary_button(
                                "overview-create",
                                if has_collection {
                                    "New request"
                                } else {
                                    "New collection"
                                },
                                None,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    if has_collection {
                                        this.new_request(window, cx)
                                    } else {
                                        this.organize(Mode::NewFolder(None), window, cx)
                                    }
                                },
                            )),
                        ),
                )
            })
            .when(count > 0, |s| s.child(rows))
    }
    fn render_collection_row(
        &self,
        id: u64,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let d = self.draft(id)?;
        let stable = d.stable_id.clone();
        let destination = Destination::BeforeRequest(stable.clone());
        let payload = ProjectDrag {
            project: self.projects.active.clone().unwrap_or_default(),
            item: Item::Request(stable),
            label: d.label(cx),
        };
        Some(
            div()
                .id(("overview-request", id as usize))
                .flex()
                .items_center()
                .gap_4()
                .h(px(56.))
                .px_4()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                .border_t_1()
                .border_color(rgb(theme::BORDER))
                .drag_over::<ProjectDrag>(|s, _, _, _| s.border_color(rgb(theme::ACCENT)))
                .on_drag(payload, |p: &ProjectDrag, _, _, cx| cx.new(|_| p.clone()))
                .on_drop(cx.listener(move |this, p: &ProjectDrag, _, cx| {
                    this.drop_item(p, destination.clone(), cx)
                }))
                .child(
                    div()
                        .w(px(60.))
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(rgb(theme::method_color(d.method)))
                        .child(d.method.as_str()),
                )
                .child(div().flex_1().text_sm().truncate().child(d.label(cx)))
                .child(
                    div()
                        .w(px(260.))
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .truncate()
                        .child(d.url.read(cx).text().to_owned()),
                )
                .child(icon(Icon::ChevronRight, px(14.), theme::TEXT_DIM))
                .on_click(cx.listener(move |this, _, _, cx| this.open_request(id, cx))),
        )
    }
}
