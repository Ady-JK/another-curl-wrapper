use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

#[derive(Clone, PartialEq, Eq)]
pub struct SelectedFile {
    path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
}
impl SelectedFile {
    /// Snapshot of an explicit user selection. Inspect and validate on a worker.
    pub fn from_metadata(path: PathBuf, size: u64, modified: Option<SystemTime>) -> Self {
        Self {
            path,
            size,
            modified,
        }
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "upload.bin".into())
    }
}
impl std::fmt::Debug for SelectedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectedFile")
            .field("size", &self.size)
            .field("path", &"<hidden>")
            .finish()
    }
}
#[derive(Clone, PartialEq, Eq)]
pub enum UploadPart {
    Text { name: String, value: Arc<str> },
    File { name: String, file: SelectedFile },
}
#[derive(Clone, PartialEq, Eq)]
pub enum UploadSpec {
    Binary(SelectedFile),
    Multipart {
        boundary: String,
        parts: Vec<UploadPart>,
    },
}
impl std::fmt::Debug for UploadSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UploadSpec(<hidden>)")
    }
}
#[derive(Clone)]
pub enum UploadSegment {
    Bytes(Arc<[u8]>),
    File(SelectedFile),
}
impl UploadSpec {
    pub fn has_files(&self) -> bool {
        match self {
            Self::Binary(_) => true,
            Self::Multipart { parts, .. } => {
                parts.iter().any(|p| matches!(p, UploadPart::File { .. }))
            }
        }
    }
    pub fn segments(&self) -> Result<Vec<UploadSegment>, String> {
        match self {
            Self::Binary(file) => Ok(vec![UploadSegment::File(file.clone())]),
            Self::Multipart { boundary, parts } => super::multipart::segments(boundary, parts),
        }
    }
    pub fn content_length(&self) -> Result<u64, String> {
        self.segments()?.iter().try_fold(0u64, |total, s| {
            total
                .checked_add(match s {
                    UploadSegment::Bytes(b) => b.len() as u64,
                    UploadSegment::File(f) => f.size,
                })
                .ok_or_else(|| "The selected body is too large to represent.".into())
        })
    }
    pub fn retained_bytes(&self) -> usize {
        match self {
            Self::Binary(_) => 0,
            Self::Multipart { parts, .. } => parts
                .iter()
                .map(|p| match p {
                    UploadPart::Text { name, value } => name.len().saturating_add(value.len()),
                    UploadPart::File { name, .. } => name.len(),
                })
                .fold(0usize, usize::saturating_add),
        }
    }
}
