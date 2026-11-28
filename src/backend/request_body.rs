//! Backpressured request bodies. At most one 64 KiB file chunk is exposed per poll.
use super::upload::UploadProgress;
use crate::domain::{RequestSpec, body::UploadSegment};
use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};
use std::{
    collections::VecDeque,
    io,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, ReadBuf};

pub(super) const CHUNK_BYTES: usize = 64 * 1024;
pub(super) enum RequestBody {
    Inline(Option<Bytes>),
    Upload(Stream),
}
enum Opened {
    Memory(Bytes),
    File { reader: tokio::fs::File, left: u64 },
}
pub(super) struct Stream {
    segments: VecDeque<Opened>,
    remaining: u64,
    buffer: Box<[u8]>,
    progress: UploadProgress,
    complete: Arc<AtomicBool>,
}
impl RequestBody {
    /// Observe consumption without retaining the body or its selected files.
    pub fn upload_completion(&self) -> Option<Arc<AtomicBool>> {
        match self {
            Self::Upload(stream) => Some(stream.complete.clone()),
            Self::Inline(_) => None,
        }
    }
    pub async fn prepare(
        spec: &RequestSpec,
        progress: Option<&UploadProgress>,
    ) -> Result<Self, String> {
        let Some(upload) = &spec.upload else {
            return Ok(Self::Inline(spec.body.clone().map(Bytes::from)));
        };
        if spec.body.is_some() {
            return Err("Choose either a text body or a file upload.".into());
        }
        let mut segments = VecDeque::new();
        let mut total_files = 0u64;
        for segment in upload.segments()? {
            segments.push_back(match segment {
                UploadSegment::Bytes(bytes) => Opened::Memory(Bytes::copy_from_slice(&bytes)),
                UploadSegment::File(file) => {
                    let mut options = tokio::fs::OpenOptions::new();
                    options.read(true);
                    #[cfg(unix)]
                    options.custom_flags(libc::O_NONBLOCK);
                    let reader = options
                        .open(file.path())
                        .await
                        .map_err(|_| "Could not open a selected upload file. Choose it again.")?;
                    let metadata = reader
                        .metadata()
                        .await
                        .map_err(|_| "Could not inspect an upload file.")?;
                    if !metadata.is_file()
                        || metadata.len() != file.size
                        || file
                            .modified
                            .is_some_and(|m| metadata.modified().ok() != Some(m))
                    {
                        return Err(
                            "A selected file changed. Choose it again before sending.".into()
                        );
                    }
                    total_files = total_files
                        .checked_add(file.size)
                        .ok_or("Selected files are too large.")?;
                    Opened::File {
                        reader,
                        left: file.size,
                    }
                }
            });
        }
        let progress = progress.cloned().unwrap_or_default();
        progress.begin(total_files);
        let remaining = upload.content_length()?;
        Ok(Self::Upload(Stream {
            segments,
            remaining,
            complete: Arc::new(AtomicBool::new(remaining == 0)),
            buffer: vec![0; CHUNK_BYTES].into_boxed_slice(),
            progress,
        }))
    }
}
impl Body for RequestBody {
    type Data = Bytes;
    type Error = io::Error;
    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        match self.get_mut() {
            Self::Inline(bytes) => Poll::Ready(
                bytes
                    .take()
                    .filter(|b| !b.is_empty())
                    .map(|b| Ok(Frame::data(b))),
            ),
            Self::Upload(stream) => stream.poll_frame(cx),
        }
    }
    fn is_end_stream(&self) -> bool {
        match self {
            Self::Inline(b) => b.as_ref().is_none_or(Bytes::is_empty),
            Self::Upload(s) => s.remaining == 0,
        }
    }
    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(match self {
            Self::Inline(b) => b.as_ref().map_or(0, |b| b.len() as u64),
            Self::Upload(s) => s.remaining,
        })
    }
}
impl Stream {
    fn poll_frame(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, io::Error>>> {
        if self.progress.register(cx.waker()) {
            return Poll::Ready(Some(Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Upload canceled",
            ))));
        }
        loop {
            let Some(front) = self.segments.front_mut() else {
                return Poll::Ready(None);
            };
            let bytes = match front {
                Opened::Memory(bytes) => {
                    if bytes.is_empty() {
                        self.segments.pop_front();
                        continue;
                    }
                    bytes.split_to(bytes.len().min(CHUNK_BYTES))
                }
                Opened::File { reader, left } => {
                    if *left == 0 {
                        self.segments.pop_front();
                        continue;
                    }
                    let want = (*left).min(CHUNK_BYTES as u64) as usize;
                    let mut buffer = ReadBuf::new(&mut self.buffer[..want]);
                    match Pin::new(reader).poll_read(cx, &mut buffer) {
                        Poll::Pending => return Poll::Pending,
                        Poll::Ready(Err(_)) => {
                            return Poll::Ready(Some(Err(io::Error::other(
                                "Could not read a selected upload file",
                            ))));
                        }
                        Poll::Ready(Ok(())) => {}
                    }
                    let count = buffer.filled().len();
                    if count == 0 {
                        return Poll::Ready(Some(Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "Upload file changed while reading",
                        ))));
                    }
                    *left -= count as u64;
                    self.progress.record(count);
                    Bytes::copy_from_slice(buffer.filled())
                }
            };
            self.remaining -= bytes.len() as u64;
            if self.remaining == 0 {
                self.complete.store(true, Ordering::Release);
            }
            return Poll::Ready(Some(Ok(Frame::data(bytes))));
        }
    }
}
