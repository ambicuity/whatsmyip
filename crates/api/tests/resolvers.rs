// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/resolvers/{domain}` against a fake probe (no network in tests).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::resolvers::{Outcome, Proto, ResolverProbe, Sample, Target};
use axum::http::StatusCode;
use common::{get, json};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

#[derive(Default)]
struct FakeProbe {
    targets: Mutex<Vec<(String, Target)>>,
    hold: Option<Arc<Notify>>,
    slow: bool,
    /// Never answers for this host (a filtered port or a dead resolver).
    hang: Option<&'static str>,
}

impl ResolverProbe for FakeProbe {
    fn samples<'a>(
        &'a self,
        t: Target,
        name: &'a str,
        n: usize,
        _: Instant,
    ) -> BoxFut<'a, Vec<Sample>> {
        Box::pin(async move {
            self.targets.lock().unwrap().push((name.to_string(), t));
            if self.hang == Some(t.host) {
                std::future::pending::<()>().await;
            }
            if let Some(h) = &self.hold {
                h.notified().await;
            }
            if self.slow {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            if t.host == "dns.quad9.net" {
                return vec![(Outcome::Failed, None); n];
            }
            let ms = if t.proto == Proto::Dot { 20.0 } else { 10.0 };
            vec![(Outcome::Answers(vec!["93.184.215.14".into()]), Some(ms)); n]
        })
    }

    fn validates<'a>(&'a self, t: Target) -> BoxFut<'a, Option<bool>> {
        Box::pin(async move { Some(t.host != "doh.opendns.com") })
    }
}

/// Resolves the DoH host names of NextDNS and OpenDNS.
struct HostDns;

impl DnsLookup for HostDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        _: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            match name {
                "dns.nextdns.io" => Ok(vec!["45.90.28.1".into()]),
                "doh.opendns.com" => Ok(vec!["146.112.41.2".into()]),
                _ => Err(DnsError::NoRecords),
            }
        })
    }
}

fn with(probe: Arc<FakeProbe>) -> State {
    State {
        probe,
        dns: Arc::new(HostDns),
        ..common::state()
    }
}

#[tokio::test]
async fn resolvers_rows_in_design_order_with_measured_samples() {
    let probe = Arc::new(FakeProbe::default());
    let (status, _, body) = get(with(probe.clone()), "/api/resolvers/Example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    let names: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].clone())
        .collect();
    assert_eq!(
        names,
        ["Cloudflare", "Google", "Quad9", "NextDNS", "OpenDNS"]
    );
    let cf = &v[0];
    assert_eq!(cf["ip"], "1.1.1.1");
    assert_eq!(cf["protocols"], serde_json::json!(["DoH", "DoT"]));
    assert_eq!(cf["samples_ms"].as_array().unwrap().len(), 10);
    assert_eq!(cf["ms"], 15.0, "median of five 10s and five 20s");
    assert_eq!(cf["answered"], true);
    assert_eq!(cf["validates"], true);
    assert_eq!(cf["answers"][0], "93.184.215.14");
    let q9 = &v[2];
    assert_eq!(q9["answered"], false);
    assert!(q9["ms"].is_null());
    assert!(
        q9["samples_ms"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.is_null())
    );
    assert!(
        v[3]["ip"].is_null(),
        "NextDNS has no single address to show"
    );
    assert_eq!(v[3]["protocols"], serde_json::json!(["DoH"]));
    assert_eq!(v[4]["protocols"], serde_json::json!(["UDP", "DoH"]));
    assert_eq!(v[4]["validates"], false);
    let targets = probe.targets.lock().unwrap();
    assert!(targets.iter().all(|(n, _)| n == "example.com"));
    let next = targets
        .iter()
        .find(|(_, t)| t.host == "dns.nextdns.io")
        .unwrap();
    assert_eq!(next.1.ip, "45.90.28.1".parse::<IpAddr>().unwrap());
    let udp = targets.iter().find(|(_, t)| t.proto == Proto::Udp).unwrap();
    assert_eq!(udp.1.ip, "208.67.222.222".parse::<IpAddr>().unwrap());
}

#[tokio::test]
async fn unresolvable_doh_host_reads_failed_not_invented() {
    let probe = Arc::new(FakeProbe::default());
    let st = State {
        probe: probe.clone(),
        ..common::state()
    };
    let (_, _, body) = get(st, "/api/resolvers/example.com", &[]).await;
    let v = json(&body);
    assert_eq!(v[3]["answered"], false, "NextDNS host did not resolve");
    assert!(
        v[3]["samples_ms"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.is_null())
    );
    assert!(
        probe
            .targets
            .lock()
            .unwrap()
            .iter()
            .all(|(_, t)| t.host != "dns.nextdns.io")
    );
}

#[tokio::test]
async fn resolvers_refuses_bad_domain() {
    for bad in ["localhost", "a..b", "--help", "127.0.0.1"] {
        let probe = Arc::new(FakeProbe::default());
        let (status, _, body) =
            get(with(probe.clone()), &format!("/api/resolvers/{bad}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert!(probe.targets.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn resolvers_one_in_flight_per_visitor() {
    let gate = Arc::new(Notify::new());
    let probe = Arc::new(FakeProbe {
        hold: Some(gate.clone()),
        ..FakeProbe::default()
    });
    let st = with(probe.clone());
    let me = [("x-forwarded-for", "198.51.100.7")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/resolvers/example.com", &me).await })
    };
    while probe.targets.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st.clone(), "/api/resolvers/example.com", &me).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(json(&body)["error"]["code"], "rate_limited");
    gate.notify_waiters();
    loop {
        gate.notify_waiters();
        if first.is_finished() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
}

#[tokio::test]
async fn slow_resolvers_read_failed_instead_of_losing_the_table() {
    let probe = Arc::new(FakeProbe {
        slow: true,
        ..FakeProbe::default()
    });
    let st = State {
        probe_timeout: Duration::from_millis(300),
        ..with(probe)
    };
    let (status, _, body) = get(st, "/api/resolvers/example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for row in json(&body).as_array().unwrap() {
        assert_eq!(row["answered"], false, "{row}");
        assert!(row["ms"].is_null());
        assert!(row["validates"].is_null() || row["validates"].is_boolean());
        let samples = row["samples_ms"].as_array().unwrap();
        assert_eq!(samples.len(), 10);
        assert!(samples.iter().all(serde_json::Value::is_null), "{row}");
    }
}

#[tokio::test]
async fn one_hung_resolver_keeps_the_other_rows() {
    let probe = Arc::new(FakeProbe {
        hang: Some("dns.google"),
        ..FakeProbe::default()
    });
    let st = State {
        probe_timeout: Duration::from_millis(400),
        ..with(probe)
    };
    let (status, _, body) = get(st, "/api/resolvers/example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = json(&body);
    let google = &rows[1];
    assert_eq!(google["name"], "Google");
    assert_eq!(google["answered"], false);
    assert!(google["ms"].is_null());
    assert_eq!(rows[0]["answered"], true, "Cloudflare kept: {rows}");
    assert_eq!(rows[0]["ms"], 15.0);
}

#[tokio::test]
async fn resolvers_refuses_overlong_domain() {
    let probe = Arc::new(FakeProbe::default());
    let long = format!("{}.com", "a".repeat(300));
    let (status, _, _) = get(with(probe.clone()), &format!("/api/resolvers/{long}"), &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(probe.targets.lock().unwrap().is_empty());
}

#[tokio::test]
async fn resolvers_busy_when_every_check_slot_is_taken() {
    let probe = Arc::new(FakeProbe::default());
    let st = State {
        probe_slots: Arc::new(tokio::sync::Semaphore::new(0)),
        ..with(probe.clone())
    };
    let (status, headers, body) = get(st, "/api/resolvers/example.com", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(json(&body)["error"]["code"], "busy");
    assert_eq!(headers.get("retry-after").unwrap(), "15");
    assert!(probe.targets.lock().unwrap().is_empty());
}
