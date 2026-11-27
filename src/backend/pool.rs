//! Idle connections kept for reuse, so a repeat request skips DNS, TCP, and TLS.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::Full;
use hyper::client::conn::{http1, http2};
use url::Url;

use super::proxy::ProxyEndpoint;
use crate::domain::ConnectionInfo;

/// Idle connections older than this are dropped rather than reused.
const IDLE_LIMIT: Duration = Duration::from_secs(90);
const MAX_IDLE_PER_HOST: usize = 8;

/// What makes two requests able to share a connection.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PoolKey {
    scheme: String,
    authority: String,
    verify_tls: bool,
    proxy: Option<String>,
}

impl PoolKey {
    pub fn new(url: &Url, verify_tls: bool, proxy: Option<&ProxyEndpoint>) -> Self {
        Self {
            scheme: url.scheme().to_owned(),
            authority: format!(
                "{}:{}",
                url.host_str().unwrap_or_default(),
                url.port_or_known_default().unwrap_or_default()
            ),
            verify_tls,
            proxy: proxy.map(ProxyEndpoint::address),
        }
    }
}

pub enum Sender {
    Http1(http1::SendRequest<Full<Bytes>>),
    Http2(http2::SendRequest<Full<Bytes>>),
}

impl Sender {
    fn is_usable(&self) -> bool {
        match self {
            Self::Http1(sender) => !sender.is_closed(),
            Self::Http2(sender) => !sender.is_closed(),
        }
    }
}

pub struct Pooled {
    pub sender: Sender,
    pub info: ConnectionInfo,
    idle_since: Instant,
}

impl Pooled {
    pub fn new(sender: Sender, info: ConnectionInfo) -> Self {
        Self {
            sender,
            info,
            idle_since: Instant::now(),
        }
    }

    /// A second handle to an HTTP/2 connection, which many requests can share.
    pub fn share(&self) -> Option<Self> {
        match &self.sender {
            Sender::Http2(sender) => {
                Some(Self::new(Sender::Http2(sender.clone()), self.info.clone()))
            }
            Sender::Http1(_) => None,
        }
    }
}

#[derive(Default)]
pub struct Pool {
    idle: Mutex<HashMap<PoolKey, Vec<Pooled>>>,
}

impl Pool {
    /// A usable connection for `key`, if one is waiting. An HTTP/1 connection is
    /// handed over exclusively; an HTTP/2 connection stays and is shared.
    pub fn take(&self, key: &PoolKey) -> Option<Pooled> {
        let mut idle = self.idle.lock().expect("pool lock");
        let list = idle.get_mut(key)?;
        list.retain(|pooled| pooled.sender.is_usable() && pooled.idle_since.elapsed() < IDLE_LIMIT);

        if let Some(pooled) = list
            .iter_mut()
            .find(|pooled| matches!(pooled.sender, Sender::Http2(_)))
        {
            pooled.idle_since = Instant::now();
            return pooled.share();
        }
        list.pop()
    }

    pub fn put(&self, key: PoolKey, pooled: Pooled) {
        let mut idle = self.idle.lock().expect("pool lock");
        let list = idle.entry(key).or_default();
        list.retain(|existing| existing.sender.is_usable());

        let is_http2 = matches!(pooled.sender, Sender::Http2(_));
        let has_http2 = list
            .iter()
            .any(|existing| matches!(existing.sender, Sender::Http2(_)));
        if (is_http2 && has_http2) || list.len() >= MAX_IDLE_PER_HOST {
            return;
        }
        list.push(Pooled {
            idle_since: Instant::now(),
            ..pooled
        });
    }
}
