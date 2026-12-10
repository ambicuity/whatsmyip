// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The real probe: rustls with the aws-lc-rs provider. Handshake one verifies the chain
//! against the system's CA bundle (Debian's `ca-certificates` in the image); handshake two
//! uses [`Recorder`], which accepts any chain and only keeps a copy of it, so an expired or
//! self-signed certificate can still be described. The recorder is built inside
//! [`recorded`] for that one connection and is used nowhere else. No application data is
//! sent on either connection; both are dropped after the handshake.

use super::{MAX_CHAIN, TLS_TIMEOUT, TlsError, TlsProbe, TlsRaw};
use crate::dns::BoxFut;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, ProtocolVersion, RootCertStore,
    SignatureScheme,
};
use shared::validate::is_public;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

/// Where Linux and macOS keep the CA bundle; `SSL_CERT_FILE` is tried first.
pub const CA_BUNDLES: [&str; 4] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/cert.pem",
    "/usr/local/etc/openssl/cert.pem",
];
const ALPN: [&[u8]; 2] = [b"h2", b"http/1.1"];

pub struct RustlsProbe {
    provider: Arc<CryptoProvider>,
    verified: Arc<ClientConfig>,
    /// Longest wait for the TCP connect, and again for each handshake.
    wait: Duration,
}

/// Trusted roots from the first CA bundle that has any.
fn roots(paths: &[String]) -> Result<RootCertStore, String> {
    for path in paths {
        let Ok(certs) = CertificateDer::pem_file_iter(path) else {
            continue;
        };
        let mut store = RootCertStore::empty();
        store.add_parsable_certificates(certs.flatten());
        if !store.is_empty() {
            return Ok(store);
        }
    }
    Err("no CA bundle with trusted roots was found".into())
}

fn bundle_paths() -> Vec<String> {
    std::env::var("SSL_CERT_FILE")
        .into_iter()
        .chain(CA_BUNDLES.iter().map(|p| p.to_string()))
        .collect()
}

fn with_alpn(mut c: ClientConfig) -> Arc<ClientConfig> {
    c.alpn_protocols = ALPN.iter().map(|p| p.to_vec()).collect();
    Arc::new(c)
}

fn verifying(
    provider: &Arc<CryptoProvider>,
    roots: RootCertStore,
) -> Result<Arc<ClientConfig>, String> {
    let c = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(with_alpn(c))
}

impl RustlsProbe {
    /// Fails when the server has no CA bundle: trust could not be measured.
    pub fn new() -> Result<Self, String> {
        Self::from_bundles(&bundle_paths(), TLS_TIMEOUT)
    }

    fn from_bundles(paths: &[String], wait: Duration) -> Result<Self, String> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let verified = verifying(&provider, roots(paths)?)?;
        Ok(Self {
            provider,
            verified,
            wait,
        })
    }
}

/// Accepts any chain and keeps the first [`MAX_CHAIN`] certificates. Handshake signatures are
/// still checked against the presented leaf.
#[derive(Debug)]
struct Recorder {
    chain: Mutex<Vec<Vec<u8>>>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Recorder {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let chain = std::iter::once(end_entity)
            .chain(intermediates)
            .take(MAX_CHAIN)
            .map(|c| c.to_vec())
            .collect();
        if let Ok(mut kept) = self.chain.lock() {
            *kept = chain;
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// Why a handshake did not complete.
enum Fail {
    /// The certificate was rejected; the reason in plain words.
    Cert(String),
    Other(TlsError),
}

fn cert_reason(e: &CertificateError) -> &'static str {
    match e {
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => {
            "certificate has expired"
        }
        CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
            "certificate is not valid yet"
        }
        CertificateError::UnknownIssuer => {
            "issuer is not trusted (self-signed or unknown authority)"
        }
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
            "certificate is not valid for this name"
        }
        CertificateError::Revoked => "certificate is revoked",
        CertificateError::BadSignature => "certificate signature is invalid",
        _ => "certificate was rejected",
    }
}

/// Our own words for a failed handshake; nothing the server sent is copied.
fn classify(e: &std::io::Error) -> Fail {
    let inner = e.get_ref().and_then(|i| i.downcast_ref::<rustls::Error>());
    let why = match inner {
        Some(rustls::Error::InvalidCertificate(c)) => return Fail::Cert(cert_reason(c).into()),
        Some(rustls::Error::AlertReceived(a)) => format!("the server sent the alert {a:?}"),
        Some(rustls::Error::PeerIncompatible(_)) => "no TLS version or cipher in common".into(),
        Some(_) => "the server's answer was not valid TLS".into(),
        None => "the connection closed during the handshake".into(),
    };
    Fail::Other(TlsError::Handshake(why))
}

async fn handshake(
    config: Arc<ClientConfig>,
    name: ServerName<'static>,
    addr: SocketAddr,
    wait: Duration,
) -> Result<TlsStream<TcpStream>, Fail> {
    let tcp = tokio::time::timeout(wait, TcpStream::connect(addr))
        .await
        .map_err(|_| Fail::Other(TlsError::Timeout))?
        .map_err(|_| Fail::Other(TlsError::Connect))?;
    tokio::time::timeout(wait, TlsConnector::from(config).connect(name, tcp))
        .await
        .map_err(|_| Fail::Other(TlsError::Timeout))?
        .map_err(|e| classify(&e))
}

fn protocol(v: Option<ProtocolVersion>) -> String {
    match v {
        Some(ProtocolVersion::TLSv1_3) => "TLSv1.3".into(),
        Some(ProtocolVersion::TLSv1_2) => "TLSv1.2".into(),
        Some(other) => format!("{other:?}"),
        None => "not available".into(),
    }
}

/// The second handshake: records the chain without verifying it.
async fn recorded(
    provider: &Arc<CryptoProvider>,
    name: ServerName<'static>,
    addr: SocketAddr,
    wait: Duration,
) -> Result<TlsRaw, TlsError> {
    let recorder = Arc::new(Recorder {
        chain: Mutex::new(Vec::new()),
        algorithms: provider.signature_verification_algorithms,
    });
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|_| TlsError::Handshake("no TLS version in common".into()))?
        .dangerous()
        .with_custom_certificate_verifier(recorder.clone())
        .with_no_client_auth();
    let stream = handshake(with_alpn(config), name, addr, wait)
        .await
        .map_err(|f| match f {
            Fail::Cert(why) => TlsError::Handshake(why),
            Fail::Other(e) => e,
        })?;
    let (_, conn) = stream.get_ref();
    let chain_der = recorder.chain.lock().map(|c| c.clone()).unwrap_or_default();
    Ok(TlsRaw {
        protocol: protocol(conn.protocol_version()),
        cipher: conn
            .negotiated_cipher_suite()
            .map_or_else(|| "not available".into(), |s| format!("{:?}", s.suite())),
        alpn: conn
            .alpn_protocol()
            .map(|p| String::from_utf8_lossy(p).into_owned()),
        trust_error: None,
        chain_der,
    })
}

impl RustlsProbe {
    async fn run(&self, host: &str, addr: SocketAddr) -> Result<TlsRaw, TlsError> {
        let name = ServerName::try_from(host.to_string())
            .map_err(|_| TlsError::Handshake("not a valid server name".into()))?;
        let trust_error =
            match handshake(self.verified.clone(), name.clone(), addr, self.wait).await {
                Ok(_) => None,
                Err(Fail::Cert(why)) => Some(why),
                Err(Fail::Other(e)) => return Err(e),
            };
        let raw = recorded(&self.provider, name, addr, self.wait).await?;
        Ok(TlsRaw { trust_error, ..raw })
    }
}

impl TlsProbe for RustlsProbe {
    fn check<'a>(
        &'a self,
        host: &'a str,
        ip: IpAddr,
        port: u16,
    ) -> BoxFut<'a, Result<TlsRaw, TlsError>> {
        Box::pin(async move {
            // The route checked this already; a second check costs nothing.
            if !is_public(ip) {
                return Err(TlsError::Refused);
            }
            self.run(host, SocketAddr::new(ip, port)).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn probe(wait: Duration) -> RustlsProbe {
        RustlsProbe::from_bundles(&bundle_paths(), wait).unwrap()
    }

    fn name() -> ServerName<'static> {
        ServerName::try_from("example.test").unwrap()
    }

    #[test]
    fn roots_come_from_the_first_bundle_with_certificates() {
        assert!(roots(&["/nonexistent/bundle.pem".into()]).is_err());
        assert!(
            roots(&bundle_paths()).is_ok(),
            "this machine has a CA bundle"
        );
    }

    #[tokio::test]
    async fn private_addresses_are_never_connected() {
        let p = probe(Duration::from_millis(200));
        for ip in ["127.0.0.1", "10.0.0.5", "::1"] {
            let got = p.check("example.test", ip.parse().unwrap(), 443).await;
            assert_eq!(got, Err(TlsError::Refused), "{ip}");
        }
    }

    #[tokio::test]
    async fn a_server_that_never_answers_times_out() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            while s.read(&mut buf).await.is_ok_and(|n| n > 0) {}
        });
        let p = probe(Duration::from_millis(300));
        let start = std::time::Instant::now();
        let got = p.run("example.test", addr).await;
        assert_eq!(got, Err(TlsError::Timeout));
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn a_flood_of_bytes_ends_the_handshake() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            // A handshake record header claiming the largest length, then endless filler.
            let _ = s.write_all(&[0x16, 0x03, 0x03, 0xff, 0xff]).await;
            let junk = vec![0xAAu8; 64 * 1024];
            for _ in 0..160 {
                if s.write_all(&junk).await.is_err() {
                    break;
                }
            }
        });
        let p = probe(Duration::from_secs(5));
        let start = std::time::Instant::now();
        let got = p.run("example.test", addr).await;
        assert!(matches!(got, Err(TlsError::Handshake(_))), "{got:?}");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn a_refused_port_reads_could_not_connect() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        let p = probe(Duration::from_secs(2));
        let got = handshake(p.verified.clone(), name(), addr, p.wait).await;
        assert!(matches!(got, Err(Fail::Other(TlsError::Connect))));
    }

    #[test]
    fn protocol_names_are_readable() {
        assert_eq!(protocol(Some(ProtocolVersion::TLSv1_3)), "TLSv1.3");
        assert_eq!(protocol(Some(ProtocolVersion::TLSv1_2)), "TLSv1.2");
        assert_eq!(protocol(None), "not available");
        assert_eq!(
            cert_reason(&CertificateError::UnknownIssuer),
            "issuer is not trusted (self-signed or unknown authority)"
        );
        assert_eq!(
            cert_reason(&CertificateError::Expired),
            "certificate has expired"
        );
    }
}
