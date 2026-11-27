//! Native file pickers and preview for explicit, additive local collections.
use super::{AcwApp, overlay::Overlay};
use acw::collections::{Collection, export_directory, import_directory};
use gpui::{AppContext, Context, PathPromptOptions, Window};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct CollectionDialog {
    pub generation: u64,
    pub title: &'static str,
    pub status: &'static str,
    pub preview: Option<Collection>,
    pub error: Option<String>,
}
impl AcwApp {
    pub(super) fn clear_collection_dialog(&mut self) {
        self.collection_dialog.generation += 1;
        self.collection_dialog.preview = None;
        self.collection_dialog.error = None;
    }
    pub(super) fn start_collection_dialog(
        &mut self,
        title: &'static str,
        status: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.close_overlay(window, cx);
        self.clear_collection_dialog();
        self.collection_dialog.title = title;
        self.collection_dialog.status = status;
        self.overlay = Some(Overlay::Collection);
        window.focus(&self.focus_handle);
        cx.notify();
        self.collection_dialog.generation
    }
    pub(super) fn import_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects.active.is_none() {
            self.show_toast("Open a project first.", cx);
            return;
        }
        let generation = self.start_collection_dialog(
            "Import collection",
            "Choose a local collection folder…",
            window,
            cx,
        );
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose an ACW collection folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(mut paths))) if paths.len() == 1 => paths.pop(),
                Ok(Ok(None)) => None,
                _ => {
                    this.update(cx, |this, cx| {
                        this.finish_collection_read(
                            generation,
                            Err("Could not open the folder picker.".into()),
                            cx,
                        )
                    })
                    .ok();
                    return;
                }
            };
            this.update(cx, |this, cx| {
                if let Some(path) = path {
                    this.read_collection_path(path, generation, cx);
                } else if this.collection_dialog.generation == generation {
                    this.with_window(cx, move |this, window, cx| {
                        if this.collection_dialog.generation == generation {
                            this.close_overlay(window, cx)
                        }
                    });
                }
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn read_collection_path(
        &mut self,
        path: PathBuf,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        if self.collection_dialog.generation != generation
            || self.overlay != Some(Overlay::Collection)
        {
            return;
        }
        self.collection_dialog.status = "Reading and validating…";
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { import_directory(&path) })
                .await;
            this.update(cx, |this, cx| {
                this.finish_collection_read(generation, result, cx)
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    pub(super) fn finish_collection_read(
        &mut self,
        generation: u64,
        result: Result<Collection, String>,
        cx: &mut Context<Self>,
    ) {
        if self.collection_dialog.generation != generation
            || self.overlay != Some(Overlay::Collection)
        {
            return;
        }
        self.collection_dialog.status = "";
        match result {
            Ok(collection) => self.collection_dialog.preview = Some(collection),
            Err(error) => self.collection_dialog.error = Some(error),
        }
        cx.notify();
    }
    pub(super) fn apply_collection_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(collection) = self.collection_dialog.preview.take() else {
            return;
        };
        let ids = self
            .requests
            .iter()
            .map(|d| d.stable_id.clone())
            .chain(self.folders.iter().map(|f| f.id.clone()))
            .collect();
        let names = self.environments.iter().map(|e| e.name.clone()).collect();
        let collection = match collection.prepare_merge(ids, names) {
            Ok(c) => c,
            Err(error) => {
                self.collection_dialog.error = Some(error);
                cx.notify();
                return;
            }
        };
        self.remember_organization();
        self.organization_undo
            .last_mut()
            .unwrap()
            .imported_environments = collection
            .environments
            .iter()
            .map(|e| e.name.clone())
            .collect();
        self.folders.extend(collection.folders);
        self.environments.extend(collection.environments);
        let mut first = None;
        for request in &collection.requests {
            let id = self.restore_draft(request, cx);
            self.organization_undo.last_mut().unwrap().added.push(id);
            first.get_or_insert(id);
        }
        self.close_overlay(window, cx);
        if let Some(id) = first {
            self.open_request(id, cx);
        }
        self.organization_changed("Collection imported · Undo available", cx);
    }
    pub(super) fn export_collection(
        &mut self,
        scope: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let generation = self.start_collection_dialog(
            "Export collection",
            "Choose a new destination folder…",
            window,
            cx,
        );
        let snapshot = self.snapshot(cx);
        let directory = acw::platform::home_directory();
        let prompt = cx.prompt_for_new_path(&directory, Some("ACW Collection"));
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => {
                    this.update(cx, |this, cx| {
                        if this.collection_dialog.generation == generation {
                            this.with_window(cx, move |this, window, cx| {
                                if this.collection_dialog.generation == generation {
                                    this.close_overlay(window, cx)
                                }
                            })
                        }
                    })
                    .ok();
                    return;
                }
                _ => {
                    this.update(cx, |this, cx| {
                        this.finish_collection_read(
                            generation,
                            Err("Could not open the destination picker.".into()),
                            cx,
                        )
                    })
                    .ok();
                    return;
                }
            };
            let current = this
                .update(cx, |this, cx| {
                    if this.collection_dialog.generation != generation {
                        return false;
                    }
                    this.collection_dialog.status =
                        "Exporting… Closing this dialog will not stop the write.";
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !current {
                return;
            }
            let result = cx
                .background_spawn(async move {
                    Collection::from_workspace(&snapshot, scope.as_deref())
                        .and_then(|c| export_directory(&path, &c))
                })
                .await;
            this.update(cx, |this, cx| {
                if this.collection_dialog.generation != generation {
                    return;
                }
                this.collection_dialog.status = if result.is_ok() {
                    "Collection exported. Secrets were removed."
                } else {
                    ""
                };
                this.collection_dialog.error = result.err();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
