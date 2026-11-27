//! HTTPS for the test server, with a certificate generated on start. The
//! certificate is self-signed, so ACW's default verification rejects it, which
//! is exactly what the TLS tests and the "skip verification" option need.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use hyper_util::service::TowerToHyperService;
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::ServerConfig;
use rustls::crypto::ring;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use crate::router;

/// Names the generated certificate is valid for.
const CERTIFICATE_NAMES: [&str; 2] = ["localhost", "127.0.0.1"];

pub struct TlsIdentity {
    pub certificate_der: Vec<u8>,
    key_der: Vec<u8>,
}

impl TlsIdentity {
    pub fn generate() -> io::Result<Self> {
        let CertifiedKey { cert, key_pair } =
            generate_simple_self_signed(CERTIFICATE_NAMES.map(str::to_owned).to_vec())
                .map_err(io::Error::other)?;
        Ok(Self {
            certificate_der: cert.der().to_vec(),
            key_der: key_pair.serialize_der(),
        })
    }
}

/// Serves the router over TLS. With `http2` the server offers `h2` through ALPN;
/// without it, only HTTP/1.1.
pub async fn serve_tls(
    listener: TcpListener,
    identity: &TlsIdentity,
    http2: bool,
) -> io::Result<()> {
    let mut config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(identity.certificate_der.clone())],
            PrivatePkcs8KeyDer::from(identity.key_der.clone()).into(),
        )
        .map_err(io::Error::other)?;
    config.alpn_protocols = if http2 {
        vec![b"h2".to_vec(), b"http/1.1".to_vec()]
    } else {
        vec![b"http/1.1".to_vec()]
    };

    let acceptor = TlsAcceptor::from(Arc::new(config));
    let app = router();

    loop {
        let (stream, _) = listener.accept().await?;
        let acceptor = acceptor.clone();
        let app = app.clone();
        tokio::spawn(async move {
            let Ok(tls) = acceptor.accept(stream).await else {
                return;
            };
            let mut builder = auto::Builder::new(TokioExecutor::new());
            if !http2 {
                builder = builder.http1_only();
            }
            let _ = builder
                .serve_connection(TokioIo::new(tls), TowerToHyperService::new(app))
                .await;
        });
    }
}

pub struct TlsServer {
    pub addr: SocketAddr,
    /// The server's certificate, so tests can compare it with what ACW reports.
    pub certificate_der: Vec<u8>,
}

/// Starts an HTTPS server on an ephemeral loopback port, on its own thread.
pub fn spawn_tls_ephemeral(http2: bool) -> io::Result<TlsServer> {
    let identity = TlsIdentity::generate()?;
    let certificate_der = identity.certificate_der.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    listener.set_nonblocking(true)?;

    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .and_then(|runtime| {
                runtime.block_on(async {
                    serve_tls(TcpListener::from_std(listener)?, &identity, http2).await
                })
            });
        if let Err(error) = result {
            eprintln!("acw-test-server (tls) stopped: {error}");
        }
    });

    Ok(TlsServer {
        addr,
        certificate_der,
    })
}
