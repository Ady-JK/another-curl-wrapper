//! File inspection and measured file-read progress. Paths and payloads stay private.
use crate::domain::body::SelectedFile;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::Waker,
};

#[derive(Default, Clone)]
pub struct UploadProgress(Arc<State>);
#[derive(Default)]
struct State {
    read: AtomicU64,
    total: AtomicU64,
    largest: AtomicU64,
    cancelled: AtomicBool,
    waker: Mutex<Option<Waker>>,
}
#[derive(Debug, Clone, Copy)]
pub struct UploadSnapshot {
    pub read: u64,
    pub total: u64,
    pub largest_read: u64,
    pub cancelled: bool,
}
impl UploadProgress {
    pub fn snapshot(&self) -> UploadSnapshot {
        UploadSnapshot {
            read: self.0.read.load(Ordering::Relaxed),
            total: self.0.total.load(Ordering::Relaxed),
            largest_read: self.0.largest.load(Ordering::Relaxed),
            cancelled: self.0.cancelled.load(Ordering::Acquire),
        }
    }
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
        if let Some(w) = self.0.waker.lock().unwrap().take() {
            w.wake();
        }
    }
    pub(super) fn begin(&self, total: u64) {
        self.0.read.store(0, Ordering::Relaxed);
        self.0.total.store(total, Ordering::Relaxed);
    }
    pub(super) fn record(&self, count: usize) {
        self.0.read.fetch_add(count as u64, Ordering::Relaxed);
        self.0.largest.fetch_max(count as u64, Ordering::Relaxed);
    }
    pub(super) fn register(&self, waker: &Waker) -> bool {
        *self.0.waker.lock().unwrap() = Some(waker.clone());
        self.0.cancelled.load(Ordering::Acquire)
    }
}
pub(super) struct CancelUpload {
    progress: UploadProgress,
    armed: bool,
}
impl CancelUpload {
    pub fn new(progress: UploadProgress) -> Self {
        Self {
            progress,
            armed: true,
        }
    }
    pub fn complete(&mut self) {
        self.progress.0.waker.lock().unwrap().take();
        self.armed = false;
    }
}
impl Drop for CancelUpload {
    fn drop(&mut self) {
        if self.armed {
            self.progress.cancel();
        }
    }
}

/// Only call for a file explicitly selected by the user. Never used by imports.
pub async fn inspect_upload_file(path: PathBuf) -> Result<SelectedFile, String> {
    super::abort::AbortOnDrop(tokio::task::spawn_blocking(move || {
        inspect_upload_file_blocking(path)
    }))
    .await
    .map_err(|_| "File inspection was interrupted.".to_owned())?
}
/// Synchronous metadata only; native callers must run this on a background executor.
pub fn inspect_upload_file_blocking(path: PathBuf) -> Result<SelectedFile, String> {
    if path.to_str().is_none() {
        return Err("Upload paths must be valid Unicode so previews remain accurate.".into());
    }
    let path = std::fs::canonicalize(path)
        .map_err(|_| "Could not locate the selected file. Choose it again.")?;
    let metadata = std::fs::metadata(&path)
        .map_err(|_| "Could not inspect the selected file. Choose it again.")?;
    if !metadata.is_file() {
        return Err("Choose a regular file, not a folder or device.".into());
    }
    Ok(SelectedFile::from_metadata(
        path,
        metadata.len(),
        metadata.modified().ok(),
    ))
}
