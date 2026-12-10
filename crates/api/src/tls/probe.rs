// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.2.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The real probe: rustls with the aws-lc-rs provider and ONE handshake. Its verifier,
//! [`Witness`], wraps the real `WebPkiServerVerifier` built from the system's CA bundle
//! (Debian's `ca-certificates` in the image): it records the chain the server presented,
//! asks the inner verifier about that same chain, remembers the answer, and lets the
//! handshake finish either way so protocol, cipher and ALPN can be read. The chain that is
//! described is therefore exactly the chain that was verified. Handshake signatures are
//! checked by the inner verifier. No application data is sent; the connection is dropped
//! after the handshake.

use super::{MAX_CHAIN, TLS_TIMEOUT, TlsError, TlsProbe, TlsRaw};
use crate::dns::BoxFut;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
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
/// ALPN is offered only where HTTPS is expected.
const HTTPS_PORTS: [u16; 2] = [443, 8443];
const ALPN: [&[u8]; 2] = [b"h2", b"http/1.1"];
/// Trust error when the verifier never saw a chain.
const NOT_CHECKED: &str = "certificate was not checked";

pub struct RustlsProbe {
    provider: Arc<CryptoProvider>,
    inner: Arc<WebPkiServerVerifier>,
    /// Longest wait for the TCP connect, and again for the handshake.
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

/// The ALPN protocols offered on `port`: HTTP ones on HTTPS ports, none elsewhere.
fn alpn(port: u16) -> Vec<Vec<u8>> {
    if HTTPS_PORTS.contains(&port) {
        ALPN.iter().map(|p| p.to_vec()).collect()
    } else {
        Vec::new()
    }
}

impl RustlsProbe {
    /// Fails when the server has no CA bundle: trust could not be measured.
    pub fn new() -> Result<Self, String> {
        Self::from_bundles(&bundle_paths(), TLS_TIMEOUT)
    }

    fn from_bundles(paths: &[String], wait: Duration) -> Result<Self, String> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let inner =
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots(paths)?), provider.clone())
                .build()
                .map_err(|e| e.to_string())?;
        Ok(Self {
            provider,
            inner,
            wait,
        })
    }

    /// A config for one connection, whose verifier is `witness`.
    fn config(&self, witness: Arc<Witness>, port: u16) -> Result<Arc<ClientConfig>, TlsError> {
        let mut c = ClientConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|_| TlsError::Handshake("no TLS version in common".into()))?
            .dangerous()
            .with_custom_certificate_verifier(witness)
            .with_no_client_auth();
        c.alpn_protocols = alpn(port);
        Ok(Arc::new(c))
    }
}

/// What the verifier saw: the presented chain and the inner verifier's answer for it,
/// always from the same presentation.
#[derive(Debug, Default)]
struct Seen {
    chain: Vec<Vec<u8>>,
    /// `None` until a chain is presented; then `Ok` or the reason it was rejected.
    verdict: Option<Result<(), String>>,
}

/// Records the presented chain (leaf first, at most [`MAX_CHAIN`]) and the real verifier's
/// answer for it, then lets the handshake finish. Built for one connection only.
#[derive(Debug)]
struct Witness {
    inner: Arc<WebPkiServerVerifier>,
    seen: Mutex<Seen>,
}

impl Witness {
    fn new(inner: Arc<WebPkiServerVerifier>) -> Self {
        Self {
            inner,
            seen: Mutex::new(Seen::default()),
        }
    }

    /// The recorded chain and why it is not trusted (`None` only when the inner verifier
    /// accepted that very chain).
    fn outcome(&self) -> (Vec<Vec<u8>>, Option<String>) {
        let Ok(seen) = self.seen.lock() else {
            return (Vec::new(), Some(NOT_CHECKED.into()));
        };
        let why = match &seen.verdict {
            Some(Ok(())) => None,
            Some(Err(why)) => Some(why.clone()),
            None => Some(NOT_CHECKED.into()),
        };
        (seen.chain.clone(), why)
    }
}

impl ServerCertVerifier for Witness {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let chain = std::iter::once(end_entity)
            .chain(intermediates)
            .take(MAX_CHAIN)
            .map(|c| c.to_vec())
            .collect();
        let verdict = self
            .inner
            .verify_server_cert(end_entity, intermediates, name, ocsp, now)
            .map(|_| ())
            .map_err(|e| rejected(&e));
        // If the record cannot be kept, the handshake fails rather than reading as trusted.
        let mut seen = self
            .seen
            .lock()
            .map_err(|_| rustls::Error::General(NOT_CHECKED.into()))?;
        *seen = Seen {
            chain,
            verdict: Some(verdict),
        };
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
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

/// Our words for the inner verifier's rejection.
fn rejected(e: &rustls::Error) -> String {
    match e {
        rustls::Error::InvalidCertificate(c) => cert_reason(c).into(),
        _ => "certificate was rejected".into(),
    }
}

/// Our own words for a failed handshake; nothing the server sent is copied.
fn classify(e: &std::io::Error) -> TlsError {
    let inner = e.get_ref().and_then(|i| i.downcast_ref::<rustls::Error>());
    let why = match inner {
        Some(rustls::Error::InvalidCertificate(c)) => cert_reason(c).into(),
        Some(rustls::Error::AlertReceived(a)) => format!("the server sent the alert {a:?}"),
        Some(rustls::Error::PeerIncompatible(_)) => "no TLS version or cipher in common".into(),
        Some(_) => "the server's answer was not valid TLS".into(),
        None => "the connection closed during the handshake".into(),
    };
    TlsError::Handshake(why)
}

async fn handshake(
    config: Arc<ClientConfig>,
    name: ServerName<'static>,
    addr: SocketAddr,
    wait: Duration,
) -> Result<TlsStream<TcpStream>, TlsError> {
    let tcp = tokio::time::timeout(wait, TcpStream::connect(addr))
        .await
        .map_err(|_| TlsError::Timeout)?
        .map_err(|_| TlsError::Connect)?;
    tokio::time::timeout(wait, TlsConnector::from(config).connect(name, tcp))
        .await
        .map_err(|_| TlsError::Timeout)?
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

impl RustlsProbe {
    async fn run(&self, host: &str, addr: SocketAddr) -> Result<TlsRaw, TlsError> {
        let name = ServerName::try_from(host.to_string())
            .map_err(|_| TlsError::Handshake("not a valid server name".into()))?;
        let witness = Arc::new(Witness::new(self.inner.clone()));
        let config = self.config(witness.clone(), addr.port())?;
        let stream = handshake(config, name, addr, self.wait).await?;
        let (_, conn) = stream.get_ref();
        let (chain_der, trust_error) = witness.outcome();
        Ok(TlsRaw {
            protocol: protocol(conn.protocol_version()),
            cipher: conn
                .negotiated_cipher_suite()
                .map_or_else(|| "not available".into(), |s| format!("{:?}", s.suite())),
            alpn: conn
                .alpn_protocol()
                .map(|p| String::from_utf8_lossy(p).into_owned()),
            trust_error,
            chain_der,
        })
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

    fn der(name: &str) -> CertificateDer<'static> {
        CertificateDer::from(std::fs::read(format!("tests/data/tls/{name}.der")).unwrap())
    }

    /// Standard base64 with padding, enough to write a PEM file in a test.
    fn base64(bytes: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let n = c
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
            for i in 0..4 {
                let pad = i > c.len();
                out.push(if pad {
                    '='
                } else {
                    A[(n >> (18 - 6 * i) & 63) as usize] as char
                });
            }
        }
        out
    }

    fn bundle(file: &str, certs: &[&str]) -> String {
        let pem: String = certs
            .iter()
            .map(|c| {
                let b = base64(&der(c));
                let lines: Vec<&str> = b
                    .as_bytes()
                    .chunks(64)
                    .map(|l| std::str::from_utf8(l).unwrap())
                    .collect();
                format!(
                    "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
                    lines.join("\n")
                )
            })
            .collect();
        let path = std::env::temp_dir().join(format!("wim-{}-{file}", std::process::id()));
        std::fs::write(&path, pem).unwrap();
        path.display().to_string()
    }

    #[test]
    fn roots_come_from_the_first_bundle_with_certificates() {
        assert!(roots(&["/nonexistent/bundle.pem".into()]).is_err());
        let empty = bundle("empty.pem", &[]);
        let one = bundle("one.pem", &["root"]);
        let two = bundle("two.pem", &["int", "root"]);
        let missing = "/nonexistent/bundle.pem".to_string();
        let got = |paths: &[&String]| {
            let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
            roots(&paths).map(|s| s.len())
        };
        assert_eq!(got(&[&missing, &empty, &one, &two]), Ok(1));
        assert_eq!(
            got(&[&two, &one]),
            Ok(2),
            "the first bundle wins, not the last"
        );
        assert!(got(&[&missing, &empty]).is_err());
        assert!(
            roots(&bundle_paths()).is_ok(),
            "this machine has a CA bundle"
        );
    }

    /// 2026-12-10, when the `valid` fixture is current and `expired` is not.
    fn now() -> UnixTime {
        UnixTime::since_unix_epoch(Duration::from_secs(20_797 * 86_400))
    }

    fn witness(anchors: &[&str]) -> Witness {
        let mut store = RootCertStore::empty();
        store.add_parsable_certificates(anchors.iter().map(|a| der(a)));
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let inner = WebPkiServerVerifier::builder_with_provider(Arc::new(store), provider)
            .build()
            .unwrap();
        Witness::new(inner)
    }

    fn present(w: &Witness, chain: &[&str], host: &str) {
        let certs: Vec<CertificateDer<'static>> = chain.iter().map(|c| der(c)).collect();
        let name = ServerName::try_from(host.to_string()).unwrap();
        let got = w.verify_server_cert(&certs[0], &certs[1..], &name, &[], now());
        assert!(
            got.is_ok(),
            "the handshake goes on so the chain can be described"
        );
    }

    fn report(w: &Witness, host: &str) -> shared::api::TlsReport {
        let (chain_der, trust_error) = w.outcome();
        let raw = TlsRaw {
            chain_der,
            trust_error,
            ..TlsRaw::default()
        };
        super::super::describe(host, "93.184.216.34".parse().unwrap(), 443, &raw, 20_797)
    }

    #[test]
    fn the_described_chain_is_the_one_the_inner_verifier_accepted() {
        let w = witness(&["root"]);
        present(&w, &["valid", "int"], "example.test");
        let (chain, why) = w.outcome();
        assert_eq!(why, None);
        assert_eq!(chain, [der("valid").to_vec(), der("int").to_vec()]);
        assert!(report(&w, "example.test").trusted);
    }

    #[test]
    fn a_chain_the_inner_verifier_rejects_is_never_trusted() {
        // Unknown issuer: the anchors do not include the chain's root.
        let w = witness(&["wrong"]);
        present(&w, &["valid", "int"], "example.test");
        let r = report(&w, "example.test");
        assert!(!r.trusted);
        assert_eq!(
            r.trust_error.as_deref(),
            Some("issuer is not trusted (self-signed or unknown authority)")
        );
        assert_eq!(r.chain[0].subject, "CN=example.test", "still described");
        // Expired, and a name the certificate does not cover.
        let w = witness(&["root"]);
        present(&w, &["expired", "int"], "old.example.test");
        assert_eq!(w.outcome().1.as_deref(), Some("certificate has expired"));
        let w = witness(&["root"]);
        present(&w, &["valid", "int"], "other.test");
        assert!(!report(&w, "other.test").trusted);
    }

    #[test]
    fn chain_and_verdict_always_come_from_the_same_presentation() {
        // A server that shows a good chain and then a forged one cannot mix the two.
        let w = witness(&["root"]);
        present(&w, &["valid", "int"], "example.test");
        present(&w, &["wrong", "int"], "example.test");
        let r = report(&w, "example.test");
        assert!(!r.trusted);
        assert_eq!(r.chain[0].subject, "CN=other.test");
    }

    #[test]
    fn a_chain_never_presented_is_not_trusted() {
        let w = witness(&["root"]);
        let (chain, why) = w.outcome();
        assert!(chain.is_empty());
        assert_eq!(why.as_deref(), Some("certificate was not checked"));
        assert!(!report(&w, "example.test").trusted);
    }

    #[test]
    fn the_recorded_chain_is_capped() {
        let w = witness(&["root"]);
        let mut chain = vec!["valid"];
        chain.extend(std::iter::repeat_n("int", 40));
        present(&w, &chain, "example.test");
        assert_eq!(w.outcome().0.len(), MAX_CHAIN);
    }

    #[test]
    fn alpn_is_offered_only_on_https_ports() {
        let h2 = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        assert_eq!(alpn(443), h2);
        assert_eq!(alpn(8443), h2);
        for port in [465, 636, 853, 993, 995] {
            assert!(alpn(port).is_empty(), "{port}");
        }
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
        let config = p
            .config(Arc::new(Witness::new(p.inner.clone())), 443)
            .unwrap();
        let got = handshake(config, name(), addr, p.wait).await;
        assert!(matches!(got, Err(TlsError::Connect)));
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
