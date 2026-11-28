//! A calm launcher and collection overview, including the zero-open-tab state.
use crate::ui::theme::rgb;
use crate::{
    app::{AcwApp, organization::OrganizationMode as Mode},
    ui::{
        components::{icon_button, menu_item, primary_button},
        icons::{Icon, icon},
        theme,
    },
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_project_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.project_search.read(cx).text().trim().to_lowercase();
        let mut projects = if self.projects.show_trash {
            self.projects.catalog.trashed_projects.iter().collect()
        } else {
            self.projects.catalog.recent()
        };
        if self.projects.all {
            projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }
        let projects = projects
            .into_iter()
            .filter(|p| p.name.to_lowercase().contains(&query))
            .cloned()
            .collect::<Vec<_>>();
        let count = projects.len();
        let stamp = crate::app::virtual_lists::hash((
            projects.iter().map(|p| &p.id).collect::<Vec<_>>(),
            self.projects.show_trash,
        ));
        let state = self.lists.state(
            "project-list",
            stamp,
            count,
            self.viewport_width.min(780.) - 64.,
            0,
            || vec![None; count],
        );
        let mut rows = div().flex().flex_col().flex_1().min_h_0();
        if count > 0 {
            rows = rows.child(
                gpui::list(
                    state,
                    cx.processor(move |this, index: usize, _, cx| {
                        div()
                            .w_full()
                            .pb_1()
                            .child(this.render_project_row(&projects[index], cx))
                            .into_any_element()
                    }),
                )
                .flex_1()
                .min_h_0(),
            );
        }
        if count == 0 {
            rows = rows.child(
                div()
                    .py_12()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .child(icon(Icon::Projects, px(36.), theme::TEXT_DIM))
                    .child(div().text_base().child(if query.is_empty() {
                        if self.projects.show_trash {
                            "Trash is empty"
                        } else {
                            "A place for every API"
                        }
                    } else {
                        "No projects match"
                    }))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                        if query.is_empty() {
                            if self.projects.show_trash {
                                "Removed projects appear here and can be restored."
                            } else {
                                "Create a project, then organize your requests into collections."
                            }
                        } else {
                            "Try another project name."
                        },
                    )),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG_WINDOW))
            .child(
                super::window_frame::chrome()
                    .gap_3()
                    .child(self.render_window_controls(cx))
                    .child(
                        div()
                            .window_control_area(gpui::WindowControlArea::Drag)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_sm()
                            .child("ACW"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(gpui::WindowControlArea::Drag),
                    )
                    .child(
                        icon_button("launcher-settings", Icon::Gear)
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_settings(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .pt(px(70.))
                    .pb_8()
                    .px_8()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .max_w(px(780.))
                            .min_h_0()
                            .gap_5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_3xl()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(if self.projects.show_trash {
                                                        "Project Trash"
                                                    } else {
                                                        "Projects"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .child("Your APIs, thoughtfully organized."),
                                            ),
                                    )
                                    .child(
                                        primary_button("create-project", "New project", None)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.organize(Mode::ProjectName(None), window, cx)
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .h(px(40.))
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .px_3()
                                    .rounded_lg()
                                    .bg(rgb(theme::BG_INPUT))
                                    .border_1()
                                    .border_color(rgb(theme::BORDER))
                                    .child(icon(Icon::Search, px(16.), theme::TEXT_DIM))
                                    .child(div().flex_1().child(self.project_search.clone())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .child(
                                        menu_item("recent-projects", Icon::Clock, "Recent")
                                            .when(
                                                !self.projects.all && !self.projects.show_trash,
                                                |s| s.bg(rgb(theme::BG_ACTIVE)),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.projects.all = false;
                                                this.projects.show_trash = false;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        menu_item("all-projects", Icon::Projects, "All projects")
                                            .when(
                                                self.projects.all && !self.projects.show_trash,
                                                |s| s.bg(rgb(theme::BG_ACTIVE)),
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.projects.all = true;
                                                this.projects.show_trash = false;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        menu_item(
                                            "project-trash",
                                            Icon::Trash,
                                            format!(
                                                "Trash ({})",
                                                self.projects.catalog.trashed_projects.len()
                                            ),
                                        )
                                        .when(self.projects.show_trash, |s| {
                                            s.bg(rgb(theme::BG_ACTIVE))
                                        })
                                        .on_click(
                                            cx.listener(|this, _, w, cx| {
                                                this.show_project_trash(w, cx)
                                            }),
                                        ),
                                    )
                                    .when(self.projects.loading, |s| {
                                        s.child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(theme::TEXT_MUTED))
                                                .child("Opening project…"),
                                        )
                                    }),
                            )
                            .child(rows)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child(self.save_status()),
                            ),
                    ),
            )
    }
}
