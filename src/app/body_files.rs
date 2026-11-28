//! Native selection and background metadata checks; stale callbacks cannot retarget files.
use super::AcwApp;
use acw::domain::body::PartKind;
use gpui::{AppContext, Context, PathPromptOptions};
use std::path::PathBuf;
impl AcwApp {
    pub(super) fn begin_body_file_choice(&mut self, id: u64, row: Option<u64>) -> Option<u64> {
        let Some(d) = self.draft_mut(id) else {
            return None;
        };
        let generation = if let Some(row) = row {
            let Some(r) = d
                .body_editor
                .multipart
                .iter_mut()
                .find(|r| r.row.id == row && r.kind == PartKind::File)
            else {
                return None;
            };
            r.pending = false;
            r.generation += 1;
            r.generation
        } else {
            d.body_editor.file_pending = false;
            d.body_editor.file_generation += 1;
            d.body_editor.file_generation
        };
        Some(generation)
    }
    pub(super) fn choose_body_file(&mut self, id: u64, row: Option<u64>, cx: &mut Context<Self>) {
        let Some(generation) = self.begin_body_file_choice(id, row) else {
            return;
        };
        cx.notify();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a file to upload".into()),
        });
        let project = self.projects.active.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = prompt.await
                && paths.len() == 1
            {
                let path = paths.pop().unwrap();
                this.update(cx, |this, cx| {
                    let current = this.draft(id).is_some_and(|d| {
                        if let Some(row) = row {
                            d.body_editor.multipart.iter().any(|r| {
                                r.row.id == row
                                    && r.kind == PartKind::File
                                    && r.generation == generation
                            })
                        } else {
                            d.body_editor.file_generation == generation
                        }
                    });
                    if this.projects.active == project && current {
                        this.read_body_file(id, row, path, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }
    pub(super) fn read_body_file(
        &mut self,
        id: u64,
        row: Option<u64>,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let project = self.projects.active.clone();
        let Some(d) = self.draft_mut(id) else {
            return;
        };
        let generation = if let Some(row) = row {
            let Some(r) = d
                .body_editor
                .multipart
                .iter_mut()
                .find(|r| r.row.id == row && r.kind == PartKind::File)
            else {
                return;
            };
            r.generation += 1;
            r.pending = true;
            r.generation
        } else {
            d.body_editor.file_generation += 1;
            d.body_editor.file_pending = true;
            d.body_editor.file_generation
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { acw::backend::inspect_upload_file_blocking(path) })
                .await;
            this.update(cx, |this, cx| {
                if this.projects.active != project {
                    return;
                }
                let Some(d) = this.draft_mut(id) else {
                    return;
                };
                let destination = if let Some(row) = row {
                    let Some(r) = d.body_editor.multipart.iter_mut().find(|r| {
                        r.row.id == row && r.kind == PartKind::File && r.generation == generation
                    }) else {
                        return;
                    };
                    r.pending = false;
                    &mut r.file
                } else {
                    if d.body_editor.file_generation != generation {
                        return;
                    }
                    d.body_editor.file_pending = false;
                    &mut d.body_editor.settings.file
                };
                match result {
                    Ok(file) => {
                        *destination = Some(file);
                        d.error = None;
                    }
                    Err(error) => d.error = Some(error),
                }
                this.mark_dirty(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    pub(super) fn clear_body_file(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(d) = self.draft_mut(id) {
            d.body_editor.file_generation += 1;
            d.body_editor.file_pending = false;
            d.body_editor.settings.file = None;
        }
        self.mark_dirty(cx);
        cx.notify();
    }
}
