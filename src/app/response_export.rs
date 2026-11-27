//! Explicit original-body saving. File I/O never runs on the GPUI thread.
use super::AcwApp;
use acw::domain::RunOutcome;
use gpui::{AppContext, Context};

impl AcwApp {
    pub(super) fn save_original_body(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self
            .active_draft()
            .shown_run
            .and_then(|n| self.history.share(n))
        else {
            self.show_toast("No response body to save", cx);
            return;
        };
        if !matches!(entry.run.outcome, RunOutcome::Completed(_)) {
            self.show_toast("No response body to save", cx);
            return;
        }
        let directory = acw::platform::home_directory();
        let prompt = cx.prompt_for_new_path(&directory, Some("response.bin"));
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                _ => { this.update(cx, |this, cx| this.show_toast("Could not open the Save dialog", cx)).ok(); return; }
            };
            let result = cx.background_spawn(async move {
                let RunOutcome::Completed(response) = &entry.run.outcome else { unreachable!() };
                acw::export::save_body(&path, &response.body)
            }).await;
            this.update(cx, |this, cx| {
                let message = match result {
                    Ok(()) => "Original response body saved".to_owned(),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => "That file already exists. Choose a new name; existing files are not overwritten.".to_owned(),
                    Err(_) => "Could not save the original response body".to_owned(),
                };
                this.show_toast(message, cx);
            }).ok();
        }).detach();
    }
}
