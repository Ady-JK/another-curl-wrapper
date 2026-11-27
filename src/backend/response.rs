//! Bound received and decoded bodies independently, without writing traffic to disk.
use std::time::Instant;
use std::{
    io,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};

use async_compression::tokio::bufread::{BrotliDecoder, GzipDecoder};
use http_body_util::BodyExt;
use hyper::{Response, Version, body::Incoming, header::CONNECTION};
use tokio::io::{AsyncRead, AsyncReadExt, BufReader, ReadBuf};

use crate::domain::{DecodedBody, Header, ResponseSnapshot, RunError};

pub(super) async fn read_response(
    response: Response<Incoming>,
    limit: usize,
) -> Result<(ResponseSnapshot, bool), RunError> {
    let status = response.status().as_u16();
    let version = response.version();
    let keep_alive = version == Version::HTTP_11
        && !response
            .headers()
            .get_all(CONNECTION)
            .iter()
            .any(|v| v.as_bytes().eq_ignore_ascii_case(b"close"));
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| Header {
            name: name.as_str().into(),
            value: String::from_utf8_lossy(value.as_bytes()).into_owned(),
        })
        .collect();
    let mut incoming = response.into_body();
    let mut body = Vec::new();
    while let Some(frame) = incoming.frame().await {
        let frame = frame
            .map_err(|_| RunError::Failed("could not read the complete response body".into()))?;
        if let Ok(chunk) = frame.into_data() {
            if chunk.len() > limit.saturating_sub(body.len()) {
                return Err(RunError::BodyTooLarge {
                    limit,
                    decoded: false,
                });
            }
            let required = body.len() + chunk.len();
            if required > body.capacity() {
                let capacity = body.capacity().saturating_mul(2).max(required).min(limit);
                body.reserve_exact(capacity - body.len());
            }
            body.extend_from_slice(&chunk);
        }
    }
    Ok((
        ResponseSnapshot {
            status,
            http_version: version_name(version).into(),
            headers,
            body,
            decoded: None,
            decoding_error: None,
        },
        keep_alive,
    ))
}

/// Called only after network timing has stopped. Work yields between bounded
/// reads, so cancelling the request also cancels decoding without detached work.
pub(super) async fn decode_response(
    response: &mut ResponseSnapshot,
    limit: usize,
) -> Result<(), RunError> {
    let encodings: Vec<_> = response
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("content-encoding"))
        .flat_map(|h| h.value.split(','))
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| v != "identity")
        .collect();
    if encodings.is_empty() {
        return Ok(());
    }
    if encodings.len() > 4
        || encodings
            .iter()
            .any(|e| !matches!(e.as_str(), "gzip" | "x-gzip" | "br"))
    {
        response.decoding_error = Some(
            "Unsupported Content-Encoding. Original bytes are available in Raw or Save.".into(),
        );
        return Ok(());
    }
    let started = Instant::now();
    let exceeded = Arc::new(AtomicBool::new(false));
    let mut reader: Box<dyn AsyncRead + Unpin + Send + '_> = Box::new(response.body.as_slice());
    for encoding in encodings.iter().rev() {
        let buffered = BufReader::new(reader);
        reader = if encoding == "br" {
            Box::new(BrotliDecoder::new(buffered))
        } else {
            let mut decoder = GzipDecoder::new(buffered);
            decoder.multiple_members(true);
            Box::new(decoder)
        };
        reader = Box::new(DecodedLimit {
            inner: reader,
            read: 0,
            limit,
            exceeded: exceeded.clone(),
            yield_next: false,
        });
    }
    let mut body = Vec::new();
    let mut buffer = [0u8; 32 * 1024];
    loop {
        let n = match reader.read(&mut buffer).await {
            Ok(n) => n,
            Err(_) => {
                if exceeded.load(Ordering::Relaxed) {
                    return Err(RunError::BodyTooLarge {
                        limit,
                        decoded: true,
                    });
                }
                response.decoding_error = Some(
                    "Could not decode the response. Original bytes are available in Raw or Save."
                        .into(),
                );
                return Ok(());
            }
        };
        if n == 0 {
            break;
        }
        if n > limit.saturating_sub(body.len()) {
            return Err(RunError::BodyTooLarge {
                limit,
                decoded: true,
            });
        }
        let required = body.len() + n;
        if required > body.capacity() {
            let capacity = body.capacity().saturating_mul(2).max(required).min(limit);
            body.reserve_exact(capacity - body.len());
        }
        body.extend_from_slice(&buffer[..n]);
        tokio::task::yield_now().await;
    }
    drop(reader);
    response.decoded = Some(DecodedBody {
        encoding: encodings.join(", "),
        body,
        duration: started.elapsed(),
    });
    Ok(())
}

/// Every layer is bounded, including intermediate representations in a stacked
/// encoding. Yield between reads even if all underlying data is already ready.
struct DecodedLimit<R> {
    inner: R,
    read: usize,
    limit: usize,
    exceeded: Arc<AtomicBool>,
    yield_next: bool,
}

impl<R: AsyncRead + Unpin> AsyncRead for DecodedLimit<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.yield_next {
            self.yield_next = false;
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        let before = buffer.filled().len();
        match Pin::new(&mut self.inner).poll_read(cx, buffer) {
            Poll::Ready(Ok(())) => {
                let n = buffer.filled().len() - before;
                if n > self.limit.saturating_sub(self.read) {
                    self.exceeded.store(true, Ordering::Relaxed);
                    return Poll::Ready(Err(io::Error::other("decoded response limit exceeded")));
                }
                self.read += n;
                self.yield_next = n > 0;
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

fn version_name(version: Version) -> &'static str {
    match version {
        Version::HTTP_09 => "HTTP/0.9",
        Version::HTTP_10 => "HTTP/1.0",
        Version::HTTP_11 => "HTTP/1.1",
        Version::HTTP_2 => "HTTP/2",
        Version::HTTP_3 => "HTTP/3",
        _ => "HTTP",
    }
}
