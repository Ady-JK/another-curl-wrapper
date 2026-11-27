//! A short confirmation that fades in and clears itself.

use std::time::Duration;

use gpui::{Context, SharedString};

use super::AcwApp;

const TOAST_LIFETIME: Duration = Duration::from_millis(1900);

pub struct Toast {
    pub id: u64,
    pub text: SharedString,
}

impl AcwApp {
    pub(super) fn show_toast(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let id = self.next_id();
        self.toast = Some(Toast {
            id,
            text: text.into(),
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_LIFETIME).await;
            this.update(cx, |this, cx| {
                // A newer toast replaces this one; only clear our own.
                if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
