//! The capture proxy: a forward proxy on loopback that records the traffic of
//! whatever is pointed at it. It never decrypts anything: plain HTTP is recorded
//! in full, and HTTPS tunnels only as host, size, and time.

use std::convert::Infallible;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method as HyperMethod, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::{JoinHandle, JoinSet};
use url::Url;

use super::entry::{
    CaptureEntry, CapturedExchange, CapturedTunnel, MAX_FORWARDED_BODY, is_hop_by_hop, limit_body,
};
use crate::backend::{HttpBackend, HyperBackend};
use crate::domain::{Header, Method, RequestSpec, RunOutcome};

/// Aborts its task when dropped.
struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub struct CaptureServer {
    pub addr: SocketAddr,
    /// Everything recorded, as it finishes.
    pub entries: UnboundedReceiver<CaptureEntry>,
    _accepting: AbortOnDrop,
}

struct Context {
    backend: HyperBackend,
    entries: UnboundedSender<CaptureEntry>,
    next_id: AtomicU64,
    /// Tunnels live as long as the server: dropping it closes them.
    tunnels: Mutex<JoinSet<()>>,
}

impl CaptureServer {
    /// Starts listening. Only loopback addresses are accepted, so nothing outside
    /// this machine can use the proxy.
    pub async fn start(runtime: &Handle, addr: SocketAddr) -> io::Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the capture proxy only listens on loopback addresses",
            ));
        }
        let listener = TcpListener::bind(addr).await?;
        let addr = listener.local_addr()?;
        let (entries_tx, entries) = unbounded_channel();

        let context = Arc::new(Context {
            backend: HyperBackend::new(runtime.clone()),
            entries: entries_tx,
            next_id: AtomicU64::new(1),
            tunnels: Mutex::new(JoinSet::new()),
        });

        let accepting = runtime.spawn(async move {
            let mut connections = JoinSet::new();
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let context = context.clone();
                connections.spawn(async move {
                    let service = service_fn(move |request| handle(context.clone(), request));
                    let connection = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .with_upgrades();
                    let _ = connection.await;
                });
                // Forget connections that have ended.
                while connections.try_join_next().is_some() {}
            }
        });

        Ok(Self {
            addr,
            entries,
            _accepting: AbortOnDrop(accepting),
        })
    }
}

type Reply = Response<Full<Bytes>>;

fn text_reply(status: StatusCode, text: impl Into<String>) -> Reply {
    let mut reply = Response::new(Full::new(Bytes::from(text.into())));
    *reply.status_mut() = status;
    reply.headers_mut().insert(
        hyper::header::CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    reply
}

async fn handle(context: Arc<Context>, request: Request<Incoming>) -> Result<Reply, Infallible> {
    Ok(if request.method() == HyperMethod::CONNECT {
        tunnel(&context, request).await
    } else {
        forward(&context, request).await
    })
}

/// `CONNECT host:port`: open the upstream connection, then shuttle bytes.
async fn tunnel(context: &Arc<Context>, request: Request<Incoming>) -> Reply {
    let Some(authority) = request.uri().authority().cloned() else {
        return text_reply(StatusCode::BAD_REQUEST, "CONNECT needs host:port");
    };
    let host = authority.host().trim_matches(['[', ']']).to_owned();
    let port = authority.port_u16().unwrap_or(443);
    let id = context.next_id.fetch_add(1, Ordering::Relaxed);
    let started = Instant::now();

    let upstream = match TcpStream::connect((host.as_str(), port)).await {
        Ok(upstream) => upstream,
        Err(error) => {
            let _ = context.entries.send(CaptureEntry::Tunnel(CapturedTunnel {
                id,
                host,
                port,
                bytes_up: 0,
                bytes_down: 0,
                duration: started.elapsed(),
                error: Some(error.to_string()),
            }));
            return text_reply(
                StatusCode::BAD_GATEWAY,
                format!("could not reach {authority}: {error}"),
            );
        }
    };

    let entries = context.entries.clone();
    context
        .tunnels
        .lock()
        .expect("tunnel lock")
        .spawn(async move {
            let mut upstream = upstream;
            let outcome = match hyper::upgrade::on(request).await {
                Ok(upgraded) => copy_bidirectional(&mut TokioIo::new(upgraded), &mut upstream)
                    .await
                    .map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let (bytes_up, bytes_down, error) = match outcome {
                Ok((up, down)) => (up, down, None),
                Err(error) => (0, 0, Some(error)),
            };
            let _ = entries.send(CaptureEntry::Tunnel(CapturedTunnel {
                id,
                host,
                port,
                bytes_up,
                bytes_down,
                duration: started.elapsed(),
                error,
            }));
        });

    Response::new(Full::new(Bytes::new()))
}

/// A proxied plain-HTTP request: send it on with ACW's own client and record both sides.
async fn forward(context: &Arc<Context>, request: Request<Incoming>) -> Reply {
    let (parts, body) = request.into_parts();

    // A proxy request names its target in full; anything else is a client that
    // was pointed at the proxy as if it were a web server.
    if parts.uri.scheme().is_none() || parts.uri.authority().is_none() {
        return text_reply(
            StatusCode::BAD_REQUEST,
            "This is the ACW capture proxy. Set it as your HTTP proxy instead of opening it directly.",
        );
    }
    let Ok(url) = Url::parse(&parts.uri.to_string()) else {
        return text_reply(StatusCode::BAD_REQUEST, "the request URL is not valid");
    };
    let Some(method) = Method::parse(parts.method.as_str()) else {
        return text_reply(
            StatusCode::NOT_IMPLEMENTED,
            format!("ACW cannot forward {} requests", parts.method),
        );
    };
    let request_body = match Limited::new(body, MAX_FORWARDED_BODY).collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(_) => {
            return text_reply(
                StatusCode::PAYLOAD_TOO_LARGE,
                "the request body is too large",
            );
        }
    };

    let request_headers: Vec<Header> = parts
        .headers
        .iter()
        .map(|(name, value)| Header {
            name: name.as_str().to_owned(),
            value: String::from_utf8_lossy(value.as_bytes()).into_owned(),
        })
        .collect();

    let mut spec = RequestSpec::get(url.clone());
    spec.method = method;
    spec.headers = request_headers
        .iter()
        .filter(|header| !is_hop_by_hop(&header.name))
        .cloned()
        .collect();
    spec.body = (!request_body.is_empty()).then(|| request_body.to_vec());

    let run = context.backend.execute(spec).await;

    let (request_body_kept, request_body_truncated) = limit_body(&request_body);
    let mut exchange = CapturedExchange {
        id: context.next_id.fetch_add(1, Ordering::Relaxed),
        method: parts.method.as_str().to_owned(),
        url: url.to_string(),
        request_headers,
        request_body: request_body_kept,
        request_body_truncated,
        status: None,
        response_headers: Vec::new(),
        response_body: Vec::new(),
        response_body_truncated: false,
        duration: run.timings.total,
        error: None,
    };

    let reply = match run.outcome {
        RunOutcome::Completed(response) => {
            let (kept, truncated) = limit_body(&response.body);
            exchange.status = Some(response.status);
            exchange.response_headers = response.headers.clone();
            exchange.response_body = kept;
            exchange.response_body_truncated = truncated;

            let mut reply = Response::new(Full::new(Bytes::from(response.body)));
            *reply.status_mut() =
                StatusCode::from_u16(response.status).unwrap_or(StatusCode::BAD_GATEWAY);
            for header in &response.headers {
                // The body is sent whole, so length and framing are set by hyper.
                if is_hop_by_hop(&header.name) || header.name.eq_ignore_ascii_case("content-length")
                {
                    continue;
                }
                if let (Ok(name), Ok(value)) = (
                    hyper::header::HeaderName::from_bytes(header.name.as_bytes()),
                    hyper::header::HeaderValue::from_str(&header.value),
                ) {
                    reply.headers_mut().append(name, value);
                }
            }
            reply
        }
        RunOutcome::Failed(error) => {
            exchange.error = Some(error.to_string());
            text_reply(
                StatusCode::BAD_GATEWAY,
                format!("ACW capture proxy: {error}"),
            )
        }
    };

    let _ = context.entries.send(CaptureEntry::Exchange(exchange));
    reply
}
