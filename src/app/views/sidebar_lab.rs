//! Development-only checks are absent from the release sidebar.
#[cfg(feature = "dev-lab")]
use super::sidebar::spinner;
use crate::app::AcwApp;
#[cfg(feature = "dev-lab")]
use crate::ui::{
    components::{dot, secondary_button},
    icons::{Icon, icon},
    theme::{self, rgb},
};
#[cfg(feature = "dev-lab")]
use acw::checks::{CheckResult, TEST_LAB_BASE_URL, TEST_LAB_CHECKS};
use gpui::Context;
#[cfg(feature = "dev-lab")]
use gpui::prelude::*;
#[cfg(feature = "dev-lab")]
use gpui::{Animation, AnimationExt, SharedString, div, ease_out_quint, px, relative};
impl AcwApp {
    pub(super) fn development_lab(&self, _cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        #[cfg(feature = "dev-lab")]
        {
            Some(self.render_test_lab(_cx).into_any_element())
        }
        #[cfg(not(feature = "dev-lab"))]
        {
            None
        }
    }
    #[cfg(feature = "dev-lab")]
    fn render_test_lab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lab = &self.lab;
        let total = TEST_LAB_CHECKS.len();
        let (summary, tone) = if lab.running {
            ("Running…".to_owned(), theme::ACCENT)
        } else if !lab.has_run() {
            ("Not run yet".to_owned(), theme::TEXT_DIM)
        } else if lab.failed() > 0 {
            (format!("{} failing", lab.failed()), theme::BAD)
        } else {
            (format!("{}/{total} passing", lab.passed()), theme::GOOD)
        };

        let header = div()
            .id("lab-toggle")
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .cursor_pointer()
            .child(dot(tone, 8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .child(div().text_sm().child("Test lab"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!("{} · {summary}", &TEST_LAB_BASE_URL[7..])),
                    ),
            )
            .child(icon(
                if lab.expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                px(14.0),
                theme::TEXT_DIM,
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.lab.expanded = !this.lab.expanded;
                cx.notify();
            }));

        let mut card = div()
            .flex()
            .flex_col()
            .rounded_lg()
            .bg(rgb(theme::BG_PANEL))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .child(header);

        if lab.expanded {
            let mut checks = div().flex().flex_col().gap_2().px_3().pb_3();
            let first_pending = lab.results.iter().position(Option::is_none);

            for (index, check) in TEST_LAB_CHECKS.iter().enumerate() {
                let result = &lab.results[index];
                let marker = match result {
                    Some(CheckResult::Pass) => {
                        icon(Icon::Check, px(13.0), theme::GOOD).into_any_element()
                    }
                    Some(CheckResult::Fail(_)) => {
                        icon(Icon::Alert, px(13.0), theme::BAD).into_any_element()
                    }
                    None if lab.running && Some(index) == first_pending => {
                        spinner(px(13.0), theme::ACCENT).into_any_element()
                    }
                    None => dot(theme::TEXT_DIM, 5.0).into_any_element(),
                };

                let mut row = div().flex().flex_col().gap_1().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .w(px(14.0))
                                .justify_center()
                                .child(marker),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(if result.is_some() {
                                    theme::TEXT
                                } else {
                                    theme::TEXT_MUTED
                                }))
                                .child(check.label),
                        ),
                );
                if let Some(CheckResult::Fail(reason)) = result {
                    row = row.child(
                        div()
                            .pl(px(22.0))
                            .text_xs()
                            .text_color(rgb(theme::BAD))
                            .child(SharedString::from(reason.clone())),
                    );
                }

                // Each result fades in when it arrives.
                let animation_key =
                    lab.generation * 1000 + index as u64 * 2 + u64::from(result.is_some());
                checks = checks.child(row.with_animation(
                    ("lab-check", animation_key as usize),
                    Animation::new(theme::motion_duration(240)).with_easing(ease_out_quint()),
                    |row, progress| row.opacity(0.35 + 0.65 * progress),
                ));
            }

            card = card.child(checks).child(
                div().px_3().pb_3().child(
                    secondary_button(
                        "lab-run",
                        if lab.running {
                            "Running…"
                        } else {
                            "Run all checks"
                        },
                    )
                    .w(relative(1.0))
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| this.run_lab(cx))),
                ),
            );
        }

        card
    }
}
