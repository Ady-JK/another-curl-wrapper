//! Opening a connection, with each phase timed: DNS, TCP (including a proxy
//! tunnel), and TLS.

use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, lookup_host};
use url::Url;

use super::proxy::ProxyEndpoint;
use super::tls::TlsConnector;
use crate::domain::{ConnectionInfo, RunError, Timings};

/// Anything a connection can run over, so plain TCP and TLS share one code path.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

pub struct Established {
    pub io: Box<dyn Io>,
    pub info: ConnectionInfo,
    /// The server agreed to HTTP/2 during the TLS handshake.
    pub http2: bool,
}

/// Longest proxy answer to a `CONNECT` that is accepted.
const MAX_PROXY_REPLY: usize = 16 * 1024;

pub async fn establish(
    url: &Url,
    proxy: Option<&ProxyEndpoint>,
    tls: &TlsConnector,
    verify_tls: bool,
    timings: &mut Timings,
) -> Result<Established, RunError> {
    let target_host = url
        .host_str()
        .ok_or_else(|| RunError::Failed("the URL has no host".to_owned()))?;
    let target_port = url
        .port_or_known_default()
        .ok_or_else(|| RunError::Failed("the URL has no port".to_owned()))?;
    let https = url.scheme() == "https";

    // Connect to the proxy if there is one, otherwise straight to the target.
    let (dial_host, dial_port) = match proxy {
        Some(proxy) => (proxy.host.as_str(), proxy.port),
        None => (target_host, target_port),
    };

    let addresses = resolve(dial_host, dial_port, timings).await?;

    let started = Instant::now();
    let connected = connect_any(&addresses).await;
    timings.tcp = Some(started.elapsed());
    let (mut stream, remote_addr) = connected?;

    if let (Some(proxy), true) = (proxy, https) {
        let tunnel_started = Instant::now();
        let result = tunnel(&mut stream, target_host, target_port, proxy).await;
        // The tunnel is part of getting connected.
        timings.tcp = Some(timings.tcp.unwrap_or_default() + tunnel_started.elapsed());
        result?;
    }

    let mut info = ConnectionInfo {
        reused: false,
        remote_addr: Some(remote_addr),
        proxy: proxy.map(ProxyEndpoint::address),
        tls: None,
    };

    if !https {
        return Ok(Established {
            io: Box::new(stream),
            info,
            http2: false,
        });
    }

    let started = Instant::now();
    let handshake = tls
        .handshake(target_host.trim_matches(['[', ']']), stream, verify_tls)
        .await;
    timings.tls = Some(started.elapsed());
    let (stream, tls_info) = handshake?;

    let http2 = tls_info.alpn.as_deref() == Some("h2");
    info.tls = Some(tls_info);
    Ok(Established {
        io: Box::new(stream),
        info,
        http2,
    })
}

/// Resolves `host`. IP addresses need no lookup, so DNS time stays `None` for them.
async fn resolve(
    host: &str,
    port: u16,
    timings: &mut Timings,
) -> Result<Vec<SocketAddr>, RunError> {
    let bare = host.trim_matches(['[', ']']);
    if let Ok(address) = bare.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(address, port)]);
    }

    let started = Instant::now();
    let looked_up = lookup_host((bare, port)).await;
    timings.dns = Some(started.elapsed());

    let addresses: Vec<SocketAddr> = looked_up
        .map_err(|error| RunError::Dns(format!("{bare}: {error}")))?
        .collect();
    if addresses.is_empty() {
        return Err(RunError::Dns(format!("{bare}: no addresses found")));
    }
    Ok(addresses)
}

/// Tries each address in order and keeps the first that accepts.
async fn connect_any(addresses: &[SocketAddr]) -> Result<(TcpStream, SocketAddr), RunError> {
    let mut last_error = None;
    for address in addresses {
        match TcpStream::connect(address).await {
            Ok(stream) => {
                // Requests are small and latency matters more than batching.
                stream.set_nodelay(true).ok();
                return Ok((stream, *address));
            }
            Err(error) => last_error = Some((address, error)),
        }
    }
    let detail = match last_error {
        Some((address, error)) => format!("{address}: {error}"),
        None => "no addresses to try".to_owned(),
    };
    Err(RunError::Connect(detail))
}

/// Asks an HTTP proxy to open a tunnel to `host:port`.
async fn tunnel(
    stream: &mut TcpStream,
    host: &str,
    port: u16,
    proxy: &ProxyEndpoint,
) -> Result<(), RunError> {
    let mut request = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let Some(credentials) = &proxy.credentials {
        request.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            STANDARD.encode(credentials)
        ));
    }
    request.push_str("\r\n");

    let proxy_error =
        |error: std::io::Error| RunError::Proxy(format!("{}: {error}", proxy.address()));
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(proxy_error)?;

    // Read until the blank line that ends the reply's headers.
    let mut reply = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !reply.windows(4).any(|window| window == b"\r\n\r\n") {
        if reply.len() > MAX_PROXY_REPLY {
            return Err(RunError::Proxy("the proxy's reply was too long".to_owned()));
        }
        let read = stream.read(&mut chunk).await.map_err(proxy_error)?;
        if read == 0 {
            return Err(RunError::Proxy(
                "the proxy closed the connection before answering".to_owned(),
            ));
        }
        reply.extend_from_slice(&chunk[..read]);
    }

    check_connect_reply(&reply).map_err(RunError::Proxy)
}

/// Accepts a 2xx status line; explains anything else.
fn check_connect_reply(reply: &[u8]) -> Result<(), String> {
    let text = String::from_utf8_lossy(reply);
    let status_line = text.lines().next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| format!("the proxy sent an unreadable reply: {status_line}"))?;

    match status {
        200..=299 => Ok(()),
        407 => Err("the proxy requires authentication (407)".to_owned()),
        _ => Err(format!("the proxy refused the tunnel: {status_line}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_2xx_reply_opens_the_tunnel() {
        assert!(check_connect_reply(b"HTTP/1.1 200 Connection established\r\n\r\n").is_ok());
        assert!(check_connect_reply(b"HTTP/1.0 200 OK\r\nVia: x\r\n\r\n").is_ok());
    }

    #[test]
    fn a_407_says_the_proxy_wants_credentials() {
        let error = check_connect_reply(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
            .expect_err("refused");
        assert!(error.contains("requires authentication"), "{error}");
    }

    #[test]
    fn other_statuses_quote_the_status_line() {
        let error = check_connect_reply(b"HTTP/1.1 403 Forbidden\r\n\r\n").expect_err("refused");
        assert!(error.contains("403 Forbidden"), "{error}");
    }

    #[test]
    fn garbage_is_reported_not_trusted() {
        assert!(check_connect_reply(b"not http at all\r\n\r\n").is_err());
    }
}
