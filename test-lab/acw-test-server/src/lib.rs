//! Deterministic HTTP endpoints for ACW tests and manual checks.
//!
//! The binary binds to loopback only. Tests bind to an ephemeral loopback port.
//!
//!   GET /ok               200, small JSON body
//!   GET /delay/<ms>       200 after sleeping <ms> milliseconds (max MAX_DELAY_MS)
//!   ANY /echo             200, JSON describing the request it received
//!   GET /status/<code>    responds with that status (200 to 599)
//!   GET /redirect/<n>     302 to /redirect/<n-1>; /redirect/0 is 200 (max MAX_REDIRECTS)
//!   ANY /redirect-to      302 (or `code`) to the `to` query parameter
//!   GET /redirect-loop    302 to itself, forever
//!   GET /bytes/<n>        200, n bytes of body (max MAX_BYTES)
//!   GET /slow-body/<ms>   headers now, the end of the body after <ms> milliseconds

mod tls;

use std::convert::Infallible;
use std::net::SocketAddr;

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::{Path, Query, Request},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use bytes::Bytes;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::net::TcpListener;
use tokio::time::{Duration, sleep};

pub use tls::{TlsIdentity, TlsServer, serve_tls, spawn_tls_ephemeral};
mod compression;

pub const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";
pub const DEFAULT_TLS_ADDRESS: &str = "127.0.0.1:8443";
pub const MAX_DELAY_MS: u64 = 60_000;
pub const MAX_ECHO_BODY_BYTES: usize = 1024 * 1024;
pub const MAX_REDIRECTS: u32 = 20;
pub const MAX_BYTES: usize = 10 * 1024 * 1024;

pub fn router() -> Router {
    Router::new()
        .route("/ok", get(ok))
        .route("/delay/{ms}", get(delay))
        .route("/echo", any(echo))
        .route("/status/{code}", get(status))
        .route("/redirect/{n}", get(redirect_chain))
        .route("/redirect-to", any(redirect_to))
        .route("/redirect-loop", get(redirect_loop))
        .route("/bytes/{n}", get(bytes))
        .route("/slow-body/{ms}", get(slow_body))
        .route("/compressed/{encoding}", get(compression::json))
        .route("/compressed/{encoding}/{n}", get(compression::bytes))
        .route("/chunked-bytes/{n}", get(compression::chunked))
}

async fn ok() -> Response {
    json_response(r#"{"hello":"world"}"#.to_owned())
}

async fn delay(Path(ms): Path<u64>) -> Response {
    if ms > MAX_DELAY_MS {
        return (StatusCode::BAD_REQUEST, "delay exceeds maximum\n").into_response();
    }

    sleep(Duration::from_millis(ms)).await;
    json_response(format!(r#"{{"delayed_ms":{ms}}}"#))
}

/// Reports back what the server received, so tests can check that a client sent
/// exactly the method, query, headers, and body it was asked to.
async fn echo(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let body = match to_bytes(body, MAX_ECHO_BODY_BYTES).await {
        Ok(body) => body,
        Err(_) => return (StatusCode::PAYLOAD_TOO_LARGE, "body too large\n").into_response(),
    };

    let headers: Map<String, Value> = parts
        .headers
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                Value::String(String::from_utf8_lossy(value.as_bytes()).into_owned()),
            )
        })
        .collect();

    json_response(
        json!({
            "method": parts.method.as_str(),
            "path": parts.uri.path(),
            "query": parts.uri.query().unwrap_or(""),
            "headers": headers,
            "body": String::from_utf8_lossy(&body),
        })
        .to_string(),
    )
}

fn json_response(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

async fn status(Path(code): Path<u16>) -> Response {
    match StatusCode::from_u16(code) {
        Ok(status) if (200..=599).contains(&code) => (status, format!("{code}\n")).into_response(),
        _ => (StatusCode::BAD_REQUEST, "status must be 200 to 599\n").into_response(),
    }
}

async fn redirect_chain(Path(remaining): Path<u32>) -> Response {
    if remaining > MAX_REDIRECTS {
        return (StatusCode::BAD_REQUEST, "too many redirects requested\n").into_response();
    }
    if remaining == 0 {
        return ok().await;
    }
    redirect(StatusCode::FOUND, &format!("/redirect/{}", remaining - 1))
}

#[derive(Deserialize)]
struct RedirectTo {
    to: String,
    code: Option<u16>,
}

async fn redirect_to(Query(query): Query<RedirectTo>, request: Request) -> Response {
    // This fixture tests redirect method/body replay over reusable connections.
    // Dropping an unread upload can close HTTP/1 after the response, racing the
    // next hop. Early rejection is tested separately with a raw loopback peer.
    if to_bytes(request.into_body(), MAX_ECHO_BODY_BYTES)
        .await
        .is_err()
    {
        return (StatusCode::PAYLOAD_TOO_LARGE, "body too large\n").into_response();
    }
    let code = query.code.unwrap_or(302);
    match StatusCode::from_u16(code) {
        Ok(status) if matches!(code, 301 | 302 | 303 | 307 | 308) => redirect(status, &query.to),
        _ => (
            StatusCode::BAD_REQUEST,
            "code must be 301, 302, 303, 307, or 308\n",
        )
            .into_response(),
    }
}

/// Redirects to itself forever, to exercise a client's hop limit.
async fn redirect_loop() -> Response {
    redirect(StatusCode::FOUND, "/redirect-loop")
}

fn redirect(status: StatusCode, location: &str) -> Response {
    (status, [(header::LOCATION, location)], "").into_response()
}

async fn bytes(Path(count): Path<usize>) -> Response {
    if count > MAX_BYTES {
        return (StatusCode::BAD_REQUEST, "too many bytes requested\n").into_response();
    }
    (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        vec![b'x'; count],
    )
        .into_response()
}

/// Sends the headers and the start of the body at once, and the rest after `ms`,
/// so a client's download phase is visibly separate from its waiting phase.
async fn slow_body(Path(ms): Path<u64>) -> Response {
    if ms > MAX_DELAY_MS {
        return (StatusCode::BAD_REQUEST, "delay exceeds maximum\n").into_response();
    }
    let stream = futures_util::stream::unfold(0_u8, move |step| async move {
        match step {
            0 => Some((Ok::<_, Infallible>(Bytes::from_static(b"start\n")), 1)),
            1 => {
                sleep(Duration::from_millis(ms)).await;
                Some((Ok(Bytes::from_static(b"end\n")), 2))
            }
            _ => None,
        }
    });
    Response::new(Body::from_stream(stream))
}

/// Serves the router until the listener fails.
pub async fn serve(listener: TcpListener) -> std::io::Result<()> {
    axum::serve(listener, router()).await
}

/// Starts a server on an ephemeral loopback port and returns its address.
///
/// The server runs on its own thread with its own Tokio runtime, so callers can
/// use any runtime, including a different copy of Tokio, and the two only talk
/// over the socket. The thread lives for the rest of the process.
pub fn spawn_ephemeral() -> std::io::Result<SocketAddr> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    listener.set_nonblocking(true)?;

    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .and_then(|runtime| {
                runtime.block_on(async { serve(TcpListener::from_std(listener)?).await })
            });
        if let Err(error) = result {
            eprintln!("acw-test-server stopped: {error}");
        }
    });

    Ok(addr)
}
