//! TLS for HTTPS requests: certificate verification through the operating system
//! (so the keychain's trusted roots apply, including any corporate inspection CA),
//! plus the details of the session for the TLS tab.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, ProtocolVersion, SignatureScheme,
};
use rustls_platform_verifier::Verifier;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::TlsConnector as RustlsConnector;
use tokio_rustls::client::TlsStream;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer, X509Certificate};

use crate::domain::{CertInfo, RunError, TlsInfo};

const ALPN_H2: &[u8] = b"h2";
const ALPN_HTTP11: &[u8] = b"http/1.1";

/// Two ready-made client configurations: one that verifies, one that does not.
#[derive(Clone)]
pub struct TlsConnector {
    verifying: RustlsConnector,
    unverified: RustlsConnector,
}

impl TlsConnector {
    pub fn new() -> Result<Self, String> {
        let provider = Arc::new(ring::default_provider());
        let verifying = config(
            &provider,
            Arc::new(Verifier::new().with_provider(provider.clone())),
        )?;
        let unverified = config(&provider, Arc::new(AcceptAnyCertificate(provider.clone())))?;
        Ok(Self {
            verifying: RustlsConnector::from(Arc::new(verifying)),
            unverified: RustlsConnector::from(Arc::new(unverified)),
        })
    }

    /// Runs the handshake and describes the session.
    pub async fn handshake<S>(
        &self,
        host: &str,
        stream: S,
        verify: bool,
    ) -> Result<(TlsStream<S>, TlsInfo), RunError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let name = ServerName::try_from(host.to_owned())
            .map_err(|error| RunError::Tls(format!("invalid server name `{host}`: {error}")))?;
        let connector = if verify {
            &self.verifying
        } else {
            &self.unverified
        };

        let stream = connector
            .connect(name, stream)
            .await
            .map_err(|error| RunError::Tls(error_text(&error)))?;
        let info = describe(stream.get_ref().1, verify);
        Ok((stream, info))
    }
}

fn config(
    provider: &Arc<CryptoProvider>,
    verifier: Arc<dyn ServerCertVerifier>,
) -> Result<ClientConfig, String> {
    let mut config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|error| error.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    config.alpn_protocols = vec![ALPN_H2.to_vec(), ALPN_HTTP11.to_vec()];
    Ok(config)
}

/// Used only when a request turns verification off.
#[derive(Debug)]
struct AcceptAnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

fn describe(connection: &ClientConnection, verified: bool) -> TlsInfo {
    TlsInfo {
        version: connection
            .protocol_version()
            .map(version_name)
            .unwrap_or_else(|| "unknown".to_owned()),
        cipher: connection
            .negotiated_cipher_suite()
            .map(|suite| format!("{:?}", suite.suite()))
            .unwrap_or_else(|| "unknown".to_owned()),
        alpn: connection
            .alpn_protocol()
            .map(|protocol| String::from_utf8_lossy(protocol).into_owned()),
        verified,
        chain: connection
            .peer_certificates()
            .map(|certs| {
                certs
                    .iter()
                    .filter_map(|der| certificate_info(der))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn version_name(version: ProtocolVersion) -> String {
    match version {
        ProtocolVersion::TLSv1_2 => "TLS 1.2".to_owned(),
        ProtocolVersion::TLSv1_3 => "TLS 1.3".to_owned(),
        other => format!("{other:?}"),
    }
}

/// Reads the fields the TLS tab shows from a DER certificate.
pub fn certificate_info(der: &[u8]) -> Option<CertInfo> {
    let (_, certificate) = X509Certificate::from_der(der).ok()?;
    let dns_names = certificate
        .subject_alternative_name()
        .ok()
        .flatten()
        .map(|extension| {
            extension
                .value
                .general_names
                .iter()
                .filter_map(|name| match name {
                    GeneralName::DNSName(name) => Some((*name).to_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    Some(CertInfo {
        subject: certificate.subject().to_string(),
        issuer: certificate.issuer().to_string(),
        not_before: certificate.validity().not_before.timestamp(),
        not_after: certificate.validity().not_after.timestamp(),
        dns_names,
    })
}

/// The error and its causes, so a certificate problem names the actual reason.
fn error_text(error: &std::io::Error) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        let cause_text = cause.to_string();
        if !text.contains(&cause_text) {
            text.push_str(": ");
            text.push_str(&cause_text);
        }
        source = cause.source();
    }
    text
}
