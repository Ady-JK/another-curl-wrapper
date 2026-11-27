//! `HttpBackend` built on hyper's connection API. ACW opens and times each
//! connection itself (DNS, TCP, TLS), keeps idle connections for reuse, and speaks
//! HTTP/1.1 or HTTP/2 depending on what TLS negotiated.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::client::conn::{http1, http2};
use hyper::header::HOST;
use hyper::{Method as HyperMethod, Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::runtime::Handle;

use super::HttpBackend;
use super::connect::establish;
use super::pool::{Pool, PoolKey, Pooled, Sender};
use super::proxy::{ProxyConfig, ProxyEndpoint};
use super::response::{decode_response, read_response};
use super::tls::TlsConnector;
use crate::domain::{
    ConnectionInfo, Method, RequestRun, RequestSpec, ResponseSnapshot, RunError, RunOutcome,
    Timings,
};

struct Shared {
    pool: Pool,
    tls: TlsConnector,
    proxy: Mutex<ProxyConfig>,
}

/// Requests run as tasks on the given Tokio runtime, so the returned future can
/// be awaited from any executor, including GPUI's, without blocking it.
#[derive(Clone)]
pub struct HyperBackend {
    shared: Arc<Shared>,
    runtime: Handle,
}

impl HyperBackend {
    /// A backend that connects directly.
    pub fn new(runtime: Handle) -> Self {
        Self::with_proxy(runtime, ProxyConfig::default())
    }

    pub fn with_proxy(runtime: Handle, proxy: ProxyConfig) -> Self {
        let tls = TlsConnector::new().expect("TLS configuration is valid");
        Self {
            shared: Arc::new(Shared {
                pool: Pool::default(),
                tls,
                proxy: Mutex::new(proxy),
            }),
            runtime,
        }
    }

    /// Takes effect for the next request. Connections are keyed by proxy, so
    /// requests never reuse a connection made under different settings.
    pub fn set_proxy(&self, proxy: ProxyConfig) {
        *self.shared.proxy.lock().expect("proxy lock") = proxy;
    }

    pub fn proxy(&self) -> ProxyConfig {
        self.shared.proxy.lock().expect("proxy lock").clone()
    }

    /// The Tokio runtime requests run on, for features that start their own tasks.
    pub fn runtime(&self) -> &Handle {
        &self.runtime
    }
}

impl HttpBackend for HyperBackend {
    fn execute(&self, spec: RequestSpec) -> impl Future<Output = RequestRun> + Send {
        let shared = self.shared.clone();
        let runtime = self.runtime.clone();

        async move {
            let request = spec.clone();
            match super::abort::AbortOnDrop(runtime.spawn(send(shared, spec))).await {
                Ok(run) => run,
                Err(join_error) => RequestRun {
                    request,
                    timings: Timings::default(),
                    connection: ConnectionInfo::default(),
                    outcome: RunOutcome::Failed(RunError::Failed(join_error.to_string())),
                },
            }
        }
    }
}

/// What has been learned so far. Kept outside the request future so a timeout
/// still reports the phases that did finish.
#[derive(Default)]
struct Progress {
    timings: Timings,
    connection: ConnectionInfo,
}

async fn send(shared: Arc<Shared>, spec: RequestSpec) -> RequestRun {
    let started = Instant::now();
    let mut progress = Progress::default();

    let mut outcome = match tokio::time::timeout(
        spec.timeout,
        exchange(&shared, &spec, started, &mut progress),
    )
    .await
    {
        Ok(Ok(response)) => RunOutcome::Completed(response),
        Ok(Err(error)) => RunOutcome::Failed(error),
        Err(_elapsed) => RunOutcome::Failed(RunError::Timeout),
    };

    progress.timings.total = started.elapsed();
    // Keep CPU decoding time out of the measured network waterfall.
    if let RunOutcome::Completed(response) = &mut outcome {
        if spec.method != Method::Head && !matches!(response.status, 204 | 304) {
            if let Err(error) = decode_response(response, spec.response_body_limit).await {
                outcome = RunOutcome::Failed(error);
            }
        }
    }
    RequestRun {
        request: spec,
        timings: progress.timings,
        connection: progress.connection,
        outcome,
    }
}

async fn exchange(
    shared: &Shared,
    spec: &RequestSpec,
    started: Instant,
    progress: &mut Progress,
) -> Result<ResponseSnapshot, RunError> {
    let proxy = shared
        .proxy
        .lock()
        .expect("proxy lock")
        .for_url(&spec.url)
        .cloned();
    let key = PoolKey::new(&spec.url, spec.verify_tls, proxy.as_ref());
    let mut may_reuse = true;

    loop {
        let reused_connection = if may_reuse {
            shared.pool.take(&key)
        } else {
            None
        };
        let reused = reused_connection.is_some();

        let mut pooled = match reused_connection {
            Some(pooled) => {
                progress.timings = Timings::default();
                progress.connection = ConnectionInfo {
                    reused: true,
                    ..pooled.info.clone()
                };
                pooled
            }
            None => open(shared, spec, proxy.as_ref(), &key, progress).await?,
        };

        let via_plain_proxy = proxy.is_some() && spec.url.scheme() == "http";
        let request =
            build_request(spec, &pooled.sender, via_plain_proxy).map_err(RunError::Failed)?;

        match send_on(&mut pooled.sender, request).await {
            Ok(response) => {
                progress.timings.time_to_headers = started.elapsed();
                let (snapshot, keep_alive) =
                    read_response(response, spec.response_body_limit).await?;
                if keep_alive && matches!(pooled.sender, Sender::Http1(_)) {
                    shared.pool.put(key, pooled);
                }
                return Ok(snapshot);
            }
            // A pooled connection the server had already closed: the request was
            // never sent, so it is safe to try again on a new connection.
            Err(SendError::NotSent) if reused => may_reuse = false,
            Err(SendError::NotSent) => {
                return Err(RunError::Failed(
                    "the connection closed before the request was sent".to_owned(),
                ));
            }
            Err(SendError::Failed(detail)) => return Err(RunError::Failed(detail)),
        }
    }
}

/// Opens a new connection and starts the task that drives it.
async fn open(
    shared: &Shared,
    spec: &RequestSpec,
    proxy: Option<&ProxyEndpoint>,
    key: &PoolKey,
    progress: &mut Progress,
) -> Result<Pooled, RunError> {
    progress.timings = Timings::default();
    let established = establish(
        &spec.url,
        proxy,
        &shared.tls,
        spec.verify_tls,
        &mut progress.timings,
    )
    .await?;
    progress.connection = established.info.clone();

    let io = TokioIo::new(established.io);
    let sender = if established.http2 {
        let (sender, connection) =
            http2::handshake(TokioExecutor::new(), io)
                .await
                .map_err(|error| {
                    RunError::Failed(format!("HTTP/2 handshake: {}", error_chain(&error)))
                })?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Sender::Http2(sender)
    } else {
        let (sender, connection) = http1::handshake(io).await.map_err(|error| {
            RunError::Failed(format!("HTTP/1 handshake: {}", error_chain(&error)))
        })?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Sender::Http1(sender)
    };

    let pooled = Pooled::new(sender, established.info);
    // Share an HTTP/2 connection straight away, so other requests can use it too.
    if let Some(shared_handle) = pooled.share() {
        shared.pool.put(key.clone(), shared_handle);
    }
    Ok(pooled)
}

enum SendError {
    /// The connection was unusable and the request never left.
    NotSent,
    Failed(String),
}

async fn send_on(
    sender: &mut Sender,
    request: Request<Full<Bytes>>,
) -> Result<Response<Incoming>, SendError> {
    let ready = match sender {
        Sender::Http1(sender) => sender.ready().await,
        Sender::Http2(sender) => sender.ready().await,
    };
    if ready.is_err() {
        return Err(SendError::NotSent);
    }

    let result = match sender {
        Sender::Http1(sender) => sender.try_send_request(request).await,
        Sender::Http2(sender) => sender.try_send_request(request).await,
    };
    result.map_err(|error| {
        if error.message().is_some() {
            SendError::NotSent
        } else {
            SendError::Failed(error_chain(error.error()))
        }
    })
}

fn build_request(
    spec: &RequestSpec,
    sender: &Sender,
    absolute_form: bool,
) -> Result<Request<Full<Bytes>>, String> {
    let http2 = matches!(sender, Sender::Http2(_));
    // HTTP/2 and requests to a proxy carry the full URL; HTTP/1 normally sends the path.
    let uri = if http2 || absolute_form {
        spec.url.as_str().to_owned()
    } else {
        origin_form(&spec.url)
    };

    let mut builder = Request::builder()
        .method(hyper_method(spec.method))
        .uri(uri);
    for header in &spec.headers {
        builder = builder.header(header.name.as_str(), header.value.as_str());
    }
    let has_host = spec
        .headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case("host"));
    if !http2 && !has_host {
        builder = builder.header(HOST, authority(&spec.url));
    }

    let body = spec.body.clone().map(Bytes::from).unwrap_or_default();
    builder
        .body(Full::new(body))
        .map_err(|error| error.to_string())
}

/// `/path?query`, as HTTP/1 requests send it.
fn origin_form(url: &url::Url) -> String {
    match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    }
}

/// `host` or `host:port` (port only when it is not the scheme's default).
fn authority(url: &url::Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

/// The error and every underlying cause, so a bare "client error" also says why.
fn error_chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

fn hyper_method(method: Method) -> HyperMethod {
    match method {
        Method::Get => HyperMethod::GET,
        Method::Post => HyperMethod::POST,
        Method::Put => HyperMethod::PUT,
        Method::Patch => HyperMethod::PATCH,
        Method::Delete => HyperMethod::DELETE,
        Method::Head => HyperMethod::HEAD,
        Method::Options => HyperMethod::OPTIONS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> url::Url {
        url::Url::parse(text).expect("valid URL")
    }

    #[test]
    fn origin_form_keeps_path_and_query_only() {
        assert_eq!(
            origin_form(&url("http://h/a/b?x=1&y=2#frag")),
            "/a/b?x=1&y=2"
        );
        assert_eq!(origin_form(&url("http://h")), "/");
    }

    #[test]
    fn authority_omits_default_ports_only() {
        assert_eq!(authority(&url("http://h/")), "h");
        assert_eq!(authority(&url("https://h:443/")), "h");
        assert_eq!(authority(&url("http://h:8080/")), "h:8080");
        assert_eq!(authority(&url("http://[::1]:9000/")), "[::1]:9000");
    }
}
