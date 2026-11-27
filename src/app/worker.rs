//! Cancel CPU preparation/search cooperatively when an owner drops a UI task.
use gpui::Task;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub(super) struct CancellableWork {
    pub cancel: Arc<AtomicBool>,
    pub _task: Task<()>,
}
impl Drop for CancellableWork {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
