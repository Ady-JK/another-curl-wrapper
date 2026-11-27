use crate::ui::theme::rgb;
use gpui::{Animation, AnimationExt, div, ease_out_quint, prelude::*, px};

use crate::app::AcwApp;
use crate::ui::{
    icons::{Icon, icon},
    theme,
};

impl AcwApp {
    /// A short confirmation near the bottom that fades in and rises slightly.
    pub(in crate::app) fn render_toast(&self) -> Option<impl IntoElement> {
        let toast = self.toast.as_ref()?;
        let pill = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(34.0))
            .px_4()
            .rounded_full()
            .bg(rgb(theme::BG_ACTIVE))
            .border_1()
            .border_color(rgb(theme::BORDER_STRONG))
            .text_sm()
            .child(icon(Icon::Check, px(14.0), theme::GOOD))
            .child(toast.text.clone());

        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(52.0))
                .flex()
                .justify_center()
                .child(pill)
                .with_animation(
                    ("toast", toast.id as usize),
                    Animation::new(theme::motion_duration(220)).with_easing(ease_out_quint()),
                    |toast, progress| toast.opacity(progress).bottom(px(44.0 + 8.0 * progress)),
                ),
        )
    }
}
