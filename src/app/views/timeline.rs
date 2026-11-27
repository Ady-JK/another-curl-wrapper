use crate::ui::theme::rgb;
use std::time::Duration;

use acw::domain::{Phase, PhaseKind, PhaseState, RequestRun, phases};
use acw::format::format_duration;
use gpui::{Animation, AnimationExt, div, ease_out_quint, prelude::*, px, relative};

use crate::app::AcwApp;
use crate::ui::theme;

const LABEL_WIDTH: f32 = 110.0;

impl AcwApp {
    /// A waterfall of every phase: DNS, TCP, TLS, waiting, and download. A phase
    /// that did not run says why instead of showing a made-up bar.
    pub(in crate::app) fn render_timeline(
        &self,
        run: &RequestRun,
        number: u64,
    ) -> impl IntoElement {
        let total = run.timings.total.as_secs_f32().max(0.0001);

        let ruler = div()
            .flex()
            .items_center()
            .child(div().flex_none().w(px(LABEL_WIDTH)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_between()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .children((0..=4).map(|tick| {
                        format_duration(Duration::from_secs_f32(total * tick as f32 / 4.0))
                    })),
            );

        let mut waterfall = div().flex().flex_col().gap_1();
        for (index, phase) in phases(run).into_iter().enumerate() {
            waterfall = waterfall.child(render_row(phase, total, number, index));
        }

        div()
            .id("timeline")
            .map(|s| crate::ui::scroll_audit::observe(s, "timeline"))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("REQUEST TIMELINE"),
            )
            .child(ruler)
            .child(waterfall)
            .child(
                div()
                    .pt_2()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "Waiting is sending the request plus the server's time. Total {}.",
                        format_duration(run.timings.total)
                    )),
            )
    }
}

fn phase_color(kind: PhaseKind) -> u32 {
    match kind {
        PhaseKind::Dns => theme::PHASE_DNS,
        PhaseKind::Tcp => theme::PHASE_TCP,
        PhaseKind::Tls => theme::PHASE_TLS,
        PhaseKind::Waiting => theme::PHASE_WAIT,
        PhaseKind::Download => theme::PHASE_DOWNLOAD,
    }
}

fn render_row(phase: Phase, total: f32, number: u64, index: usize) -> impl IntoElement {
    let track = match phase.state {
        PhaseState::Skipped(reason) => div()
            .flex()
            .items_center()
            .h_full()
            .px_2()
            .text_xs()
            .text_color(rgb(theme::TEXT_DIM))
            .child(reason)
            .into_any_element(),
        PhaseState::Measured { start, length } => {
            let start = start.as_secs_f32() / total;
            let length = length.as_secs_f32() / total;
            let end = start + length;
            // A long bar holds its value inside; a short one puts it just after, or
            // before when it ends near the right edge.
            let inside = length >= 0.4;
            let value_text = format_duration(Duration::from_secs_f32(length * total));

            let mut bar = div()
                .absolute()
                .top(px(5.0))
                .h(px(14.0))
                .left(relative(start))
                .min_w(px(3.0))
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_end()
                .pr_2()
                .rounded_sm()
                .bg(rgb(phase_color(phase.kind)))
                .text_xs()
                .text_color(rgb(theme::ACCENT_TEXT));
            if inside {
                bar = bar.child(value_text.clone());
            }
            let bar = bar.with_animation(
                ("timeline-bar", (number * 10) as usize + index),
                Animation::new(theme::motion_duration(520)).with_easing(ease_out_quint()),
                move |bar, progress| bar.w(relative(length * progress)),
            );

            let mut track = div().relative().w_full().h_full().child(bar);
            if !inside {
                let value_label = div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .when(end <= 0.8, |label| label.left(relative(end)).ml(px(8.0)))
                    .when(end > 0.8, |label| {
                        label.right(relative(1.0 - start)).mr(px(8.0))
                    })
                    .child(value_text);
                track = track.child(value_label);
            }
            track.into_any_element()
        }
    };

    div()
        .flex()
        .items_center()
        .h(px(24.0))
        .child(
            div()
                .flex_none()
                .w(px(LABEL_WIDTH))
                .pr_3()
                .text_right()
                .text_sm()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(phase.kind.label()),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .border_l_1()
                .border_color(rgb(theme::BORDER))
                .child(track),
        )
}
