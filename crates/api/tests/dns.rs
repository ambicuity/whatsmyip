// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/dns/{domain}` against a fake resolver (no network in tests).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::dnssec::Dnssec;
use axum::http::StatusCode;
use common::{get, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct FakeDns {
    slow: bool,
    fail: bool,
    nx: bool,
    seen: Mutex<Vec<(String, RecordType, Resolver)>>,
}

impl DnsLookup for FakeDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        via: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            self.seen.lock().unwrap().push((name.to_string(), rt, via));
            if self.slow {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            if self.fail {
                return Err(DnsError::Upstream);
            }
            if self.nx {
                return Err(DnsError::NxDomain);
            }
            match rt {
                RecordType::A => Ok(vec!["185.199.108.153".into()]),
                RecordType::Mx => Ok(vec!["10 mail.example.com.".into()]),
                RecordType::Txt => Ok(vec![
                    "v=spf1 include:_spf.example.com ~all".into(),
                    "a, \"b\"\nc".into(),
                ]),
                _ => Err(DnsError::NoRecords),
            }
        })
    }

    fn lookup_ttl<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        via: Resolver,
    ) -> BoxFut<'a, Result<(Vec<String>, Option<u32>), DnsError>> {
        Box::pin(async move {
            let ttl = if rt == RecordType::Mx { 3600 } else { 300 };
            self.lookup(name, rt, via).await.map(|v| (v, Some(ttl)))
        })
    }
}

/// Answers a fixed DNSSEC status and records which resolver was asked.
struct FakeSec(Option<bool>, Mutex<Vec<Resolver>>);

impl Dnssec for FakeSec {
    fn signed<'a>(&'a self, _: &'a str, via: Resolver) -> BoxFut<'a, Option<bool>> {
        self.1.lock().unwrap().push(via);
        Box::pin(async move { self.0 })
    }
}

fn with(dns: FakeDns) -> (State, Arc<FakeDns>) {
    let dns = Arc::new(dns);
    let st = State {
        dns: dns.clone(),
        upstream_timeout: Duration::from_millis(50),
        ..common::state()
    };
    (st, dns)
}

#[tokio::test]
async fn dns_shape_matches_reference() {
    let (st, fake) = with(FakeDns::default());
    let (status, _, body) = get(st, "/api/dns/Example.COM", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["domain"], "example.com");
    assert_eq!(v["resolver"], "cloudflare");
    assert_eq!(v["A"][0], "185.199.108.153");
    assert_eq!(v["AAAA"], serde_json::json!([]));
    for k in ["MX", "TXT", "NS"] {
        assert!(v[k].is_array(), "{k}");
    }
    assert!(v["dnssec"].is_null());
    assert_eq!(v["ttl"]["A"], 300);
    assert_eq!(v["ttl"]["MX"], 3600);
    assert!(v["ttl"]["AAAA"].is_null(), "no records, no ttl");
    let seen = fake.seen.lock().unwrap();
    assert_eq!(seen.len(), 5);
    assert!(
        seen.iter()
            .all(|(n, _, r)| n == "example.com" && *r == Resolver::Cloudflare)
    );
}

#[tokio::test]
async fn type_and_resolver_params_are_used() {
    let (st, fake) = with(FakeDns::default());
    let (status, _, body) = get(st, "/api/dns/example.com?type=mx,TXT&resolver=quad9", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["resolver"], "quad9");
    assert!(v.get("A").is_none());
    assert_eq!(v["MX"][0], "10 mail.example.com.");
    let seen = fake.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|(_, _, r)| *r == Resolver::Quad9));
}

#[tokio::test]
async fn bad_type_or_resolver_is_400() {
    for q in ["?type=AXFR", "?resolver=8.8.8.8", "?type="] {
        let (st, _) = with(FakeDns::default());
        let (status, _, body) = get(st, &format!("/api/dns/example.com{q}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{q}");
        assert_eq!(json(&body)["error"]["code"], "invalid_input");
    }
}

#[tokio::test]
async fn invalid_domain_is_400() {
    for d in ["localhost", "a..com", "1.2.3.4"] {
        let (st, fake) = with(FakeDns::default());
        let (status, _, _) = get(st, &format!("/api/dns/{d}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{d}");
        assert!(fake.seen.lock().unwrap().is_empty(), "nothing sent for {d}");
    }
}

#[tokio::test]
async fn nxdomain_is_404() {
    let (st, _) = with(FakeDns {
        nx: true,
        ..FakeDns::default()
    });
    let (status, _, body) = get(st, "/api/dns/nothing-here.example", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json(&body)["error"]["code"], "not_found");
}

#[tokio::test]
async fn upstream_failure_or_timeout_is_503() {
    for fake in [
        FakeDns {
            fail: true,
            ..FakeDns::default()
        },
        FakeDns {
            slow: true,
            ..FakeDns::default()
        },
    ] {
        let (st, _) = with(fake);
        let started = std::time::Instant::now();
        let (status, _, body) = get(st, "/api/dns/example.com", &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(json(&body)["error"]["code"], "upstream_unavailable");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "timeout honoured"
        );
    }
}

#[tokio::test]
async fn txt_records_render_in_csv_and_text() {
    let (st, _) = with(FakeDns::default());
    let (_, _, csv) = get(st, "/api/dns/example.com?type=TXT&format=csv", &[]).await;
    assert_eq!(
        csv,
        "domain,resolver,TXT,ttl.TXT,dnssec\r\nexample.com,cloudflare,\"v=spf1 include:_spf.example.com ~all; a, \"\"b\"\"\nc\",300,\r\n"
    );
    let (st, _) = with(FakeDns::default());
    let (_, _, text) = get(st, "/api/dns/example.com?type=TXT&format=text", &[]).await;
    assert!(
        text.contains("TXT: v=spf1 include:_spf.example.com ~all, a, \"b\" c\n"),
        "{text}"
    );
}

#[tokio::test]
async fn dnssec_true_false_and_unknown_from_the_chosen_resolver() {
    for (fixed, want) in [(Some(true), "true"), (Some(false), "false"), (None, "null")] {
        let sec = Arc::new(FakeSec(fixed, Mutex::new(Vec::new())));
        let (st, _) = with(FakeDns::default());
        let st = State {
            dnssec: sec.clone(),
            ..st
        };
        let (status, _, body) = get(st, "/api/dns/example.com?resolver=quad9", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json(&body)["dnssec"].to_string(), want);
        assert_eq!(*sec.1.lock().unwrap(), vec![Resolver::Quad9]);
    }
}
