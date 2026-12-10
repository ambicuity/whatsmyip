// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/tls/{host}?port=`: `tls::describe` over DER fixtures, and the route with a fake
//! probe (no network). The real probe is covered by `real_tls` (ignored, needs the internet).
//!
//! The fixtures in `tests/data/tls/` were made once with OpenSSL 4.1 (`bash gen-tls.sh`); the
//! private keys were thrown away and are not in the repository:
//!
//! ```text
//! openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout root.key \
//!   -subj "/CN=Test Root CA" -not_before 20250101000000Z -not_after 20450101000000Z \
//!   -addext basicConstraints=critical,CA:TRUE -out root.pem
//! openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout int.key \
//!   -subj "/O=Test/CN=Test Intermediate CA" -out int.csr
//! printf "basicConstraints=critical,CA:TRUE\n" > int.ext
//! openssl x509 -req -in int.csr -CA root.pem -CAkey root.key -set_serial 0x1001 \
//!   -not_before 20250101000000Z -not_after 20400101000000Z -extfile int.ext -out int.pem
//! # leaf NAME SUBJECT SANS NOT_BEFORE NOT_AFTER SERIAL KEYARGS...:
//! #   openssl req -new KEYARGS -nodes -keyout NAME.key -subj SUBJECT -out NAME.csr
//! #   printf "subjectAltName=%s\n" SANS > NAME.ext
//! #   openssl x509 -req -in NAME.csr -CA int.pem -CAkey int.key -set_serial SERIAL \
//! #     -not_before NOT_BEFORE -not_after NOT_AFTER -extfile NAME.ext -out NAME.pem
//! leaf valid "/CN=example.test" "DNS:example.test,DNS:*.example.test" \
//!   20260101000000Z 20270101000000Z 0x0a1b -newkey rsa:2048
//! leaf expired "/CN=old.example.test" "DNS:old.example.test" \
//!   20200101000000Z 20210101000000Z 0x0a1c -newkey ec -pkeyopt ec_paramgen_curve:P-256
//! leaf wrong "/CN=other.test" "DNS:other.test" \
//!   20260101000000Z 20270101000000Z 0x0a1d -newkey ec -pkeyopt ec_paramgen_curve:P-256
//! leaf many "/CN=many.example.test" "DNS:h1.example.test,…,DNS:h5000.example.test" \
//!   20260101000000Z 20270101000000Z 0x0a1e -newkey ec -pkeyopt ec_paramgen_curve:P-256
//! for c in root int valid expired wrong many; do
//!   openssl x509 -in $c.pem -outform DER -out tests/data/tls/$c.der; done
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::tls::{MAX_CHAIN, MAX_SANS, TlsError, TlsProbe, TlsRaw, describe};
use axum::http::StatusCode;
use common::{get, json};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 2026-12-10 as days since 1970-01-01.
const TODAY: i64 = 20797;

fn der(name: &str) -> Vec<u8> {
    std::fs::read(format!("tests/data/tls/{name}.der")).unwrap()
}

fn raw(chain: &[&str], trust_error: Option<&str>) -> TlsRaw {
    TlsRaw {
        protocol: "TLSv1.3".into(),
        cipher: "TLS13_AES_128_GCM_SHA256".into(),
        alpn: Some("h2".into()),
        trust_error: trust_error.map(str::to_string),
        chain_der: chain.iter().map(|c| der(c)).collect(),
    }
}

fn ip() -> IpAddr {
    "93.184.216.34".parse().unwrap()
}

#[test]
fn describe_reads_the_chain_leaf_first() {
    let r = describe(
        "example.test",
        ip(),
        443,
        &raw(&["valid", "int"], None),
        TODAY,
    );
    assert_eq!(
        (r.host.as_str(), r.ip.as_str(), r.port),
        ("example.test", "93.184.216.34", 443)
    );
    assert_eq!(
        (r.protocol.as_str(), r.alpn.as_deref()),
        ("TLSv1.3", Some("h2"))
    );
    assert!(r.trusted && r.trust_error.is_none() && r.name_matches);
    assert_eq!(r.days_left, Some(22));
    assert_eq!(r.chain.len(), 2);
    let leaf = &r.chain[0];
    assert_eq!(leaf.subject, "CN=example.test");
    assert_eq!(leaf.issuer, "O=Test, CN=Test Intermediate CA");
    assert_eq!(leaf.sans, ["example.test", "*.example.test"]);
    assert_eq!(
        (leaf.not_before.as_str(), leaf.not_after.as_str()),
        ("2026-01-01", "2027-01-01")
    );
    assert_eq!(leaf.serial, "0a:1b");
    assert_eq!(leaf.signature, "ecdsa-with-SHA256");
    assert_eq!(leaf.key, "RSA 2048");
    let int = &r.chain[1];
    assert_eq!(int.subject, "O=Test, CN=Test Intermediate CA");
    assert_eq!(int.key, "EC P-256");
    assert!(int.sans.is_empty(), "SANs only on the leaf");
}

#[test]
fn days_left_is_negative_once_expired() {
    let r = describe(
        "old.example.test",
        ip(),
        443,
        &raw(&["expired", "int"], Some("certificate has expired")),
        TODAY,
    );
    assert_eq!(r.days_left, Some(18628 - TODAY));
    assert!(!r.trusted);
    assert_eq!(r.trust_error.as_deref(), Some("certificate has expired"));
    assert!(r.name_matches);
    assert_eq!(r.chain[0].not_after, "2021-01-01");
}

#[test]
fn wildcard_covers_exactly_one_label() {
    let chain = raw(&["valid"], None);
    for (host, ok) in [
        ("example.test", true),
        ("www.example.test", true),
        ("WWW.Example.Test", true),
        ("a.b.example.test", false),
        ("example.test.evil", false),
        ("badexample.test", false),
        ("other.test", false),
    ] {
        let r = describe(host, ip(), 443, &chain, TODAY);
        assert_eq!(r.name_matches, ok, "{host}");
    }
    let wrong = describe("example.test", ip(), 443, &raw(&["wrong"], None), TODAY);
    assert!(!wrong.name_matches);
}

#[test]
fn chain_and_sans_are_capped() {
    let names: Vec<&str> = std::iter::once("many")
        .chain(std::iter::repeat_n("int", 40))
        .collect();
    let r = describe("h4999.example.test", ip(), 443, &raw(&names, None), TODAY);
    assert_eq!(r.chain.len(), MAX_CHAIN);
    assert_eq!(r.chain[0].sans.len(), MAX_SANS);
    assert!(r.name_matches, "every SAN is matched, only the list is cut");
}

#[test]
fn unreadable_certificate_reads_not_available() {
    let r = describe(
        "example.test",
        ip(),
        443,
        &TlsRaw {
            chain_der: vec![b"<script>not a cert</script>".to_vec()],
            ..raw(&[], None)
        },
        TODAY,
    );
    assert_eq!(r.chain.len(), 1);
    assert_eq!(r.chain[0].subject, "not available");
    assert_eq!(
        r.days_left, None,
        "no day count from an unreadable certificate"
    );
    assert!(
        !r.trusted,
        "the verifier said yes, but nothing readable was described"
    );
    assert!(!r.name_matches);
    let v = serde_json::to_value(&r).unwrap();
    assert!(v["days_left"].is_null(), "{v}");
    let empty = describe("example.test", ip(), 443, &raw(&[], None), TODAY);
    assert!(empty.chain.is_empty() && !empty.name_matches && !empty.trusted);
    assert_eq!(empty.days_left, None);
    // An unreadable leaf before a readable intermediate is still unreadable.
    let mixed = describe(
        "example.test",
        ip(),
        443,
        &TlsRaw {
            chain_der: vec![b"junk".to_vec(), der("int")],
            ..raw(&[], None)
        },
        TODAY,
    );
    assert_eq!((mixed.trusted, mixed.days_left), (false, None));
}

#[derive(Default)]
struct FakeProbe {
    calls: Mutex<Vec<(String, IpAddr, u16)>>,
    chain: Vec<&'static str>,
    stall: bool,
    fail: Option<fn() -> TlsError>,
}

impl TlsProbe for FakeProbe {
    fn check<'a>(
        &'a self,
        host: &'a str,
        ip: IpAddr,
        port: u16,
    ) -> BoxFut<'a, Result<TlsRaw, TlsError>> {
        Box::pin(async move {
            self.calls
                .lock()
                .unwrap()
                .push((host.to_string(), ip, port));
            if self.stall {
                std::future::pending::<()>().await;
            }
            if let Some(f) = self.fail {
                return Err(f());
            }
            Ok(raw(&self.chain, None))
        })
    }
}

#[derive(Default)]
struct FakeDns(HashMap<&'static str, Vec<&'static str>>);

impl DnsLookup for FakeDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        _: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            match self.0.get(name) {
                Some(v) if v.is_empty() => Err(DnsError::NoRecords),
                Some(v) => Ok(v.iter().map(|s| s.to_string()).collect()),
                None => Err(DnsError::NxDomain),
            }
        })
    }
}

fn with(probe: Arc<FakeProbe>) -> api::State {
    api::State {
        tls: probe,
        dns: Arc::new(FakeDns(HashMap::from([
            ("example.test", vec!["93.184.216.34"]),
            ("private.example", vec!["10.0.0.5"]),
            ("loopback.example", vec!["127.0.0.1"]),
            ("mixed.example", vec!["93.184.216.34", "192.168.1.1"]),
        ]))),
        ..common::state()
    }
}

fn probe(chain: &[&'static str]) -> Arc<FakeProbe> {
    Arc::new(FakeProbe {
        chain: chain.to_vec(),
        ..FakeProbe::default()
    })
}

fn calls(p: &FakeProbe) -> Vec<(String, IpAddr, u16)> {
    p.calls.lock().unwrap().clone()
}

#[tokio::test]
async fn a_host_is_described_on_port_443_by_default() {
    let p = probe(&["valid", "int"]);
    let (status, _, body) = get(with(p.clone()), "/api/tls/Example.test", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(calls(&p), [("example.test".into(), ip(), 443)]);
    let v = json(&body);
    assert_eq!(v["host"], "example.test");
    assert_eq!(v["ip"], "93.184.216.34");
    assert_eq!(v["port"], 443);
    assert_eq!(v["trusted"], true);
    assert_eq!(v["chain"].as_array().unwrap().len(), 2);
    assert_eq!(v["chain"][0]["sans"][1], "*.example.test");
    let (status, _, body) = get(with(p.clone()), "/api/tls/example.test?port=993", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(calls(&p)[1].2, 993);
}

#[tokio::test]
async fn ports_outside_the_tls_list_are_refused() {
    for bad in ["22", "80", "0", "65536", "abc", "", "443.0"] {
        let p = probe(&["valid"]);
        let uri = format!("/api/tls/example.test?port={bad}");
        let (status, _, body) = get(with(p.clone()), &uri, &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert!(body.contains("443, 465, 636, 853, 993, 995"), "{body}");
        assert!(calls(&p).is_empty(), "{bad} reached the probe");
    }
}

#[tokio::test]
async fn ip_literals_and_bad_names_are_refused() {
    let long = "a".repeat(300);
    for target in [
        "93.184.216.34",
        "[2606:4700::1111]",
        "127.0.0.1",
        "localhost",
        "-x",
        "a;b",
        "nowhere.example",
        long.as_str(),
    ] {
        let p = probe(&["valid"]);
        let (status, _, body) = get(with(p.clone()), &format!("/api/tls/{target}"), &[]).await;
        assert!(status.is_client_error(), "{target}: {status} {body}");
        assert!(calls(&p).is_empty(), "{target} reached the probe");
    }
    let (_, _, body) = get(with(probe(&[])), "/api/tls/93.184.216.34", &[]).await;
    assert!(body.contains("host name"), "{body}");
}

#[tokio::test]
async fn name_resolving_to_private_address_is_refused() {
    for name in ["private.example", "loopback.example", "mixed.example"] {
        let p = probe(&["valid"]);
        let (status, _, body) = get(with(p.clone()), &format!("/api/tls/{name}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {body}");
        assert!(body.contains("refused"), "{name}: {body}");
        assert!(calls(&p).is_empty(), "{name} reached the probe");
    }
}

#[tokio::test]
async fn a_handshake_that_never_finishes_answers_504() {
    let p = Arc::new(FakeProbe {
        stall: true,
        ..FakeProbe::default()
    });
    let st = api::State {
        tls_timeout: Duration::from_millis(200),
        ..with(p.clone())
    };
    let (status, _, body) = get(st.clone(), "/api/tls/example.test", &[]).await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{body}");
    assert!(
        body.contains("did not finish the TLS handshake in"),
        "{body}"
    );
    let (status, _, _) = get(st, "/api/tls/example.test", &[]).await;
    assert_eq!(
        status,
        StatusCode::GATEWAY_TIMEOUT,
        "slot and claim came back"
    );
}

#[tokio::test]
async fn the_default_limit_is_eight_seconds() {
    assert_eq!(api::State::for_tests().tls_timeout, Duration::from_secs(8));
    assert_eq!(api::tls::TLS_TIMEOUT, Duration::from_secs(8));
}

#[tokio::test]
async fn probe_failures_read_as_plain_messages() {
    type Case = (fn() -> TlsError, StatusCode, &'static str);
    let cases: [Case; 4] = [
        (
            || TlsError::Connect,
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not connect",
        ),
        (
            || TlsError::Handshake("no shared protocol".into()),
            StatusCode::SERVICE_UNAVAILABLE,
            "no shared protocol",
        ),
        (
            || TlsError::Timeout,
            StatusCode::GATEWAY_TIMEOUT,
            "did not finish",
        ),
        (
            || TlsError::Unavailable,
            StatusCode::SERVICE_UNAVAILABLE,
            "not available",
        ),
    ];
    for (fail, want, text) in cases {
        let p = Arc::new(FakeProbe {
            fail: Some(fail),
            ..FakeProbe::default()
        });
        let (status, _, body) = get(with(p), "/api/tls/example.test", &[]).await;
        assert_eq!(status, want, "{body}");
        assert!(body.contains(text), "{body}");
    }
    let (status, _, body) = get(common::state(), "/api/tls/example.test", &[]).await;
    assert!(
        status.is_server_error() || status.is_client_error(),
        "{body}"
    );
}

#[tokio::test]
async fn slow_or_oversized_server_is_bounded() {
    // Oversized: 41 certificates, the leaf with 5,000 names.
    let mut chain = vec!["many"];
    chain.extend(std::iter::repeat_n("int", 40));
    let p = probe(&chain);
    let (status, _, body) = get(with(p), "/api/tls/example.test", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["chain"].as_array().unwrap().len(), MAX_CHAIN);
    assert_eq!(v["chain"][0]["sans"].as_array().unwrap().len(), MAX_SANS);
    assert!(body.len() < 64 * 1024, "{} bytes", body.len());
    // Slow: the whole check ends at the limit.
    let slow = Arc::new(FakeProbe {
        stall: true,
        ..FakeProbe::default()
    });
    let st = api::State {
        tls_timeout: Duration::from_millis(300),
        ..with(slow)
    };
    let start = Instant::now();
    let (status, _, _) = get(st, "/api/tls/example.test", &[]).await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn second_check_from_one_visitor_waits_for_the_first() {
    let p = Arc::new(FakeProbe {
        stall: true,
        ..FakeProbe::default()
    });
    let st = with(p.clone());
    let me = [("x-forwarded-for", "203.0.113.20")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/tls/example.test", &me).await })
    };
    for _ in 0..400 {
        if !calls(&p).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st, "/api/tls/example.test", &me).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(calls(&p).len(), 1);
    first.abort();
}

/// The recording verifier (it wraps the real one) exists once, in the probe, and nothing
/// else in the API replaces certificate checks.
#[test]
fn only_the_probe_records_without_verifying() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut all = Vec::new();
    files(std::path::Path::new("src"), &mut all);
    let hits: Vec<String> = all
        .iter()
        .filter(|p| {
            let t = std::fs::read_to_string(p).unwrap();
            t.contains("impl ServerCertVerifier") || t.contains(".dangerous()")
        })
        .map(|p| p.display().to_string())
        .collect();
    assert_eq!(hits, ["src/tls/probe.rs"], "{hits:?}");
}

/// Real network: `cargo test -p api real_tls -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs the internet"]
async fn real_tls() {
    let st = api::State {
        dns: Arc::new(api::dns::HickoryDns::new().unwrap()),
        tls: Arc::new(api::tls::RustlsProbe::new().unwrap()),
        ..common::state()
    };
    let cases = [
        ("example.com", true, true),
        ("expired.badssl.com", false, true),
        ("wrong.host.badssl.com", false, false),
        ("self-signed.badssl.com", false, true),
    ];
    for (host, trusted, matches) in cases {
        let (status, _, body) = get(st.clone(), &format!("/api/tls/{host}"), &[]).await;
        println!("{host}: {status} {body}");
        assert_eq!(status, StatusCode::OK, "{body}");
        let v = json(&body);
        assert_eq!(v["trusted"], trusted, "{host}");
        assert_eq!(v["name_matches"], matches, "{host}");
        if host.starts_with("expired") {
            assert!(v["days_left"].as_i64().unwrap() < 0);
        }
    }
}
