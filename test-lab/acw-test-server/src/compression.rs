//! Small deterministic compression fixtures; all listeners remain loopback-only.
use async_compression::tokio::write::{BrotliEncoder, GzipEncoder};
use axum::{
    body::Body,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tokio::io::AsyncWriteExt;

async fn encode(encoding: &str, body: &[u8]) -> std::io::Result<Vec<u8>> {
    if encoding == "br" {
        let mut encoder = BrotliEncoder::new(Vec::new());
        encoder.write_all(body).await?;
        encoder.shutdown().await?;
        Ok(encoder.into_inner())
    } else {
        let mut encoder = GzipEncoder::new(Vec::new());
        encoder.write_all(body).await?;
        encoder.shutdown().await?;
        Ok(encoder.into_inner())
    }
}

async fn fixture(encoding: String, body: Vec<u8>, content_type: &'static str) -> Response {
    let (encoding_header, encoded) = match encoding.as_str() {
        "gzip" | "br" => (encoding.as_str(), encode(&encoding, &body).await),
        "stacked" => (
            "gzip, gzip",
            match encode("gzip", &body).await {
                Ok(first) => encode("gzip", &first).await,
                Err(error) => Err(error),
            },
        ),
        "malformed" => ("gzip", Ok(b"not a gzip body".to_vec())),
        "intermediate" => (
            "gzip, gzip",
            match encode("gzip", &body).await {
                Ok(mut inner) => {
                    inner.extend_from_slice(&[0; 8192]);
                    encode("gzip", &inner).await
                }
                Err(error) => Err(error),
            },
        ),
        "unknown" => ("unknown", Ok(body)),
        _ => return (StatusCode::BAD_REQUEST, "unknown fixture encoding").into_response(),
    };
    match encoded {
        Ok(encoded) => (
            [
                ("Content-Encoding", encoding_header),
                ("Content-Type", content_type),
            ],
            encoded,
        )
            .into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "fixture encoding failed").into_response(),
    }
}

pub async fn json(Path(encoding): Path<String>) -> Response {
    fixture(
        encoding,
        br#"{"hello":"world"}"#.to_vec(),
        "application/json",
    )
    .await
}

pub async fn bytes(Path((encoding, n)): Path<(String, usize)>) -> Response {
    if n > super::MAX_BYTES {
        return StatusCode::BAD_REQUEST.into_response();
    }
    fixture(encoding, vec![b'x'; n], "application/octet-stream").await
}

pub async fn chunked(Path(n): Path<usize>) -> Response {
    if n > super::MAX_BYTES {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let chunks = (0..n).step_by(16).map(move |offset| {
        Ok::<_, std::convert::Infallible>(bytes::Bytes::from(vec![b'x'; (n - offset).min(16)]))
    });
    Response::new(Body::from_stream(futures_util::stream::iter(chunks)))
}
