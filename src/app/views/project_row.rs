//! Project row actions are separate from opening the workspace.
use crate::{
    app::{AcwApp, organization::OrganizationMode as Mode},
    ui::{
        components::icon_button,
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_project_row(
        &self,
        project: &acw::projects::Project,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = project.id.clone();
        let menu = id.clone();
        let restore = id.clone();
        let age = acw::projects::now().saturating_sub(project.last_opened);
        let recent = if age < 60 {
            "Just opened".into()
        } else if age < 3600 {
            format!("{} min ago", age / 60)
        } else if age < 86400 {
            format!("{} hr ago", age / 3600)
        } else {
            format!("{} days ago", age / 86400)
        };
        div()
            .id(SharedString::from(format!("project-{id}")))
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .py_4()
            .rounded_lg()
            .when(!self.projects.show_trash, |s| s.cursor_pointer())
            .hover(|s| s.bg(rgb(theme::BG_HOVER)))
            .child(
                div()
                    .size(px(40.))
                    .rounded_lg()
                    .bg(rgb(theme::BG_ACTIVE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::Folder, px(20.), theme::TEXT_MUTED)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(project.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(project.summary()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(recent),
            )
            .when(!self.projects.show_trash, |row| {
                row.child(
                    icon_button(SharedString::from(format!("project-menu-{id}")), Icon::More)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            this.organize(Mode::ProjectMenu(menu.clone()), w, cx);
                        })),
                )
            })
            .when(self.projects.show_trash, |row| {
                row.child(
                    crate::ui::components::secondary_button(
                        SharedString::from(format!("restore-{id}")),
                        "Restore",
                    )
                    .child(icon(Icon::Restore, px(15.), theme::TEXT_MUTED))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.restore_trashed_project(&restore, cx);
                    })),
                )
            })
            .when(!self.projects.show_trash, |s| {
                s.child(icon(Icon::ChevronRight, px(16.), theme::TEXT_DIM))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.projects.loading && !this.projects.show_trash {
                    this.select_project(id.clone(), cx);
                }
            }))
    }
}
