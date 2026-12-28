//! Outgoing HTTP: the APIs the widgets read and the pings that say whether an app is up.
//!
//! Homelab services often have a self-signed certificate, so an integration can say its
//! certificate is not checked, and pings never check one: a ping asks whether something answers,
//! not who vouches for it. Those connections are still real TLS — only nobody vouches for the
//! name.

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error as TlsError, SignatureScheme};
use std::sync::Arc;
use std::time::Duration;

/// The most a response body may be: feeds and APIs are small, anything bigger is a mistake.
pub const MAX_BODY: usize = 8 << 20;

pub struct Net {
    /// For APIs whose certificate is checked.
    pub verified: reqwest::Client,
    /// For APIs whose certificate is not.
    pub unverified: reqwest::Client,
    /// For pings: no certificate checks, no redirects (a redirect is an answer), a short wait.
    pub ping: reqwest::Client,
}

impl Net {
    pub fn new() -> anyhow::Result<Self> {
        let agent = concat!("UwUDash/", env!("CARGO_PKG_VERSION"));
        let base = || {
            reqwest::Client::builder()
                .user_agent(agent)
                .connect_timeout(Duration::from_secs(5))
                .pool_max_idle_per_host(2)
        };
        Ok(Self {
            verified: base()
                .tls_backend_preconfigured(verified_tls()?)
                .timeout(Duration::from_secs(15))
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()?,
            unverified: base()
                .tls_backend_preconfigured(any_certificate())
                .timeout(Duration::from_secs(15))
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()?,
            ping: base()
                .tls_backend_preconfigured(any_certificate())
                .timeout(Duration::from_secs(8))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }

    pub fn client(&self, insecure: bool) -> &reqwest::Client {
        if insecure { &self.unverified } else { &self.verified }
    }
}

/// The body of `response`, as long as it is not bigger than [`MAX_BODY`].
pub async fn body(mut response: reqwest::Response) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err("die Antwort ist zu groß".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// A request's answer as JSON, or what went wrong, said briefly.
pub async fn json(request: reqwest::RequestBuilder) -> Result<serde_json::Value, String> {
    let response = request.send().await.map_err(describe)?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("antwortet mit {status}"));
    }
    serde_json::from_slice(&body(response).await?).map_err(|_| "antwortet nicht mit JSON".into())
}

/// A request's answer as text.
pub async fn text(request: reqwest::RequestBuilder) -> Result<String, String> {
    let response = request.send().await.map_err(describe)?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("antwortet mit {status}"));
    }
    String::from_utf8(body(response).await?).map_err(|_| "antwortet nicht mit Text".into())
}

/// What went wrong, without the URL (the widget knows it) and without the error chain's noise.
pub fn describe(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "keine Antwort rechtzeitig".into()
    } else if error.is_connect() {
        let mut source: Option<&dyn std::error::Error> = std::error::Error::source(&error);
        while let Some(inner) = source {
            let text = inner.to_string();
            if text.contains("certificate") {
                return "dem Zertifikat wird nicht vertraut".into();
            }
            source = inner.source();
        }
        "keine Verbindung".into()
    } else {
        "Anfrage fehlgeschlagen".into()
    }
}

fn verified_tls() -> anyhow::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn any_certificate() -> rustls::ClientConfig {
    let provider = Arc::new(ring::default_provider());
    rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("ring speaks the versions rustls asks for")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate { provider }))
        .with_no_client_auth()
}

/// Takes any certificate, but still checks that the handshake was signed by the key in it.
#[derive(Debug)]
struct AnyCertificate {
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}
