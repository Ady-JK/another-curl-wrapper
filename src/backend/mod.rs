//! Network boundary. The UI submits a `RequestSpec` and receives a `RequestRun`
//! and never touches a client library directly.

mod abort;
mod connect;
mod hyper_backend;
mod pool;
mod proxy;
mod response;
mod tls;

use std::future::Future;

use crate::domain::{RequestRun, RequestSpec};

pub use hyper_backend::HyperBackend;
pub use proxy::{ProxyConfig, ProxyEndpoint};
pub use tls::certificate_info;

pub trait HttpBackend {
    /// Executes one request. Failures are reported inside the returned run.
    fn execute(&self, spec: RequestSpec) -> impl Future<Output = RequestRun> + Send;
}
