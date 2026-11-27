//! Ordered background saves and a final flush of every visited project before quit.
use super::AcwApp;
use gpui::{AppContext, Context, Task};
use std::time::Duration;
impl AcwApp {
    pub(super) fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.update_project_counts();
        if self.projects.store.is_none() && self.store.is_none() {
            cx.notify();
            return;
        }
        self.save_revision += 1;
        cx.notify();
        if self.save_pending {
            return;
        }
        self.save_pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            this.update(cx, |this, cx| this.save_now(cx)).ok();
        })
        .detach();
    }
    fn save_now(&mut self, cx: &mut Context<Self>) {
        self.save_pending = false;
        let jobs = self.save_jobs(cx);
        let catalog = self.projects.catalog.clone();
        let store = self.projects.store.clone();
        let revision = self.save_revision;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { flush(jobs, store, catalog, revision) })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.saved_revision = this.saved_revision.max(revision);
                        if revision >= this.save_revision {
                            this.save_error = false;
                        }
                    }
                    Err(_) => {
                        this.save_error = true;
                        this.show_toast(
                            "Could not save. Check the local data folder and retry.",
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(crate) fn request_quit(&mut self, cx: &mut Context<Self>) {
        if self.quit_pending {
            return;
        }
        self.commit_preference_inputs_on_quit(cx);
        self.quit_pending = true;
        self.save_revision += 1;
        self.update_project_counts();
        let jobs = self.save_jobs(cx);
        let catalog = self.projects.catalog.clone();
        let store = self.projects.store.clone();
        let revision = self.save_revision;
        cx.notify();
        cx.spawn(async move |this,cx|{
            let result=cx.background_spawn(async move {flush(jobs,store,catalog,revision)}).await;
            this.update(cx,|this,cx|{if result.is_ok(){cx.quit();}else{this.quit_pending=false;this.save_error=true;this.show_toast("Could not save before closing. ACW stayed open so your changes remain available.",cx);cx.notify();}}).ok();
        }).detach();
    }
    pub(super) fn save_on_app_quit(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let jobs = if self.quit_pending {
            Vec::new()
        } else {
            self.save_jobs(cx)
        };
        let catalog = self.projects.catalog.clone();
        let store = if self.quit_pending {
            None
        } else {
            self.projects.store.clone()
        };
        let revision = self.save_revision + 1;
        cx.background_spawn(async move {
            if flush(jobs, store, catalog, revision).is_err() {
                eprintln!("ACW could not finish the final project save.");
            }
        })
    }
    pub(super) fn save_status(&self) -> &'static str {
        if self.projects.store.is_none() {
            "Session only"
        } else if self.save_error {
            "Changes not saved"
        } else if self.saved_revision < self.save_revision {
            "Saving…"
        } else {
            "All changes saved"
        }
    }
}
fn flush(
    jobs: Vec<(
        std::sync::Arc<acw::persist::Store>,
        std::sync::Arc<acw::persist::SavedWorkspace>,
        u64,
    )>,
    store: Option<std::sync::Arc<acw::projects::CatalogStore>>,
    catalog: acw::projects::Catalog,
    revision: u64,
) -> std::io::Result<()> {
    // Workspaces land first: a new catalog never points to a half-written project.
    for (store, snapshot, rev) in jobs {
        store.save_at_revision(&snapshot, rev)?;
    }
    if let Some(store) = store {
        store.save_at_revision(&catalog, revision)?;
    }
    Ok(())
}
