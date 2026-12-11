// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/censorship/{domain}` with fake resolvers and a fake HTTPS reach (no network).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::reach::Reach;
use api::resolvers::{Outcome, Proto, ResolverProbe, Sample, Target};
use axum::http::StatusCode;
use common::{get, json};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;

/// As a `FakeProbe` answer: every DoH resolver says the name does not exist.
const NX: &str = "NXDOMAIN";

/// Every DoH resolver answers `answer`, plain UDP answers `udp`; records who was asked.
struct FakeProbe {
    answer: &'static str,
    udp: Mutex<Option<Sample>>,
    asked: Mutex<Vec<Target>>,
    hold: Option<Arc<Notify>>,
}

impl FakeProbe {
    fn new(answer: &'static str) -> Arc<Self> {
        Arc::new(Self {
            answer,
            udp: Mutex::new(None),
            asked: Mutex::new(Vec::new()),
            hold: None,
        })
    }
}

impl ResolverProbe for FakeProbe {
    fn samples<'a>(
        &'a self,
        t: Target,
        _: &'a str,
        n: usize,
        _: Instant,
    ) -> BoxFut<'a, Vec<Sample>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(t);
            if let Some(h) = &self.hold {
                h.notified().await;
            }
            if t.proto == Proto::Udp {
                let udp = self.udp.lock().unwrap().clone();
                return vec![udp.unwrap_or((Outcome::Failed, None)); n];
            }
            if self.answer == NX {
                return vec![(Outcome::NxDomain, Some(12.0)); n];
            }
            vec![(Outcome::Answers(vec![self.answer.into()]), Some(12.0)); n]
        })
    }

    fn validates<'a>(&'a self, _: Target) -> BoxFut<'a, Option<bool>> {
        Box::pin(async { None })
    }
}

/// Plain DNS through the server's shared (cached) resolver: only the DoH host names.
/// Anything else fails, so a vantage must not come from here.
struct FakeDns;

impl DnsLookup for FakeDns {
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
                _ => Err(DnsError::Upstream),
            }
        })
    }
}

#[derive(Default)]
struct FakeReach(Mutex<Vec<(String, IpAddr)>>, bool);

impl Reach for FakeReach {
    fn https<'a>(&'a self, domain: &'a str, ip: IpAddr) -> BoxFut<'a, shared::api::Reach> {
        Box::pin(async move {
            self.0.lock().unwrap().push((domain.to_string(), ip));
            if self.1 {
                std::future::pending::<()>().await;
            }
            shared::api::Reach {
                ok: true,
                status: Some(200),
                detail: "HTTP 200".into(),
                ms: Some(30.0),
            }
        })
    }
}

/// What Cloudflare over plain UDP answers, as the probe reports it.
fn udp_sample(udp: Result<Vec<String>, DnsError>) -> Sample {
    match udp {
        Ok(a) => (Outcome::Answers(a), Some(12.0)),
        Err(DnsError::NoRecords) => (Outcome::Answers(Vec::new()), Some(12.0)),
        Err(DnsError::NxDomain) => (Outcome::NxDomain, Some(12.0)),
        Err(DnsError::Upstream) => (Outcome::Failed, None),
    }
}

fn with(probe: Arc<FakeProbe>, udp: Result<Vec<String>, DnsError>) -> (State, Arc<FakeReach>) {
    *probe.udp.lock().unwrap() = Some(udp_sample(udp));
    let reach = Arc::new(FakeReach::default());
    let st = State {
        probe,
        dns: Arc::new(FakeDns),
        reach: reach.clone(),
        ..common::state()
    };
    (st, reach)
}

#[tokio::test]
async fn censorship_lists_server_vantages_with_asn() {
    let (st, reach) = with(FakeProbe::new("1.128.0.1"), Ok(vec!["1.128.0.1".into()]));
    let (status, _, body) = get(st, "/api/censorship/Example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["domain"], "example.com");
    let names: Vec<_> = v["server"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].clone())
        .collect();
    assert_eq!(
        names,
        [
            "Cloudflare DoH",
            "Google DoH",
            "Quad9 DoH",
            "NextDNS DoH",
            "OpenDNS DoH",
            "Cloudflare UDP"
        ]
    );
    for s in v["server"].as_array().unwrap() {
        assert_eq!(s["place"], "server");
        assert_eq!(s["outcome"], "answers");
        assert_eq!(s["answers"][0], "1.128.0.1");
        assert_eq!(s["asns"], serde_json::json!(["AS1221"]));
        assert!(s["ms"].is_number());
    }
    assert_eq!(v["reach"]["ok"], true);
    assert_eq!(v["reach"]["status"], 200);
    let calls = reach.0.lock().unwrap();
    assert_eq!(
        *calls,
        vec![("example.com".to_string(), "1.128.0.1".parse().unwrap())]
    );
}

#[tokio::test]
async fn censorship_private_answer_not_contacted() {
    let (st, reach) = with(FakeProbe::new("10.10.34.35"), Ok(vec!["127.0.0.1".into()]));
    let (status, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["reach"]["ok"], false);
    assert_eq!(v["reach"]["detail"], "no public address to connect to");
    assert!(v["reach"]["status"].is_null());
    assert_eq!(v["server"][0]["asns"], serde_json::json!([]));
    assert!(
        reach.0.lock().unwrap().is_empty(),
        "never connects to a private address"
    );
}

#[tokio::test]
async fn censorship_nxdomain_everywhere_says_the_name_does_not_exist() {
    let (st, reach) = with(FakeProbe::new(NX), Err(DnsError::NxDomain));
    let (_, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    let v = json(&body);
    assert_eq!(v["reach"]["ok"], false);
    assert_eq!(v["reach"]["detail"], "the name does not exist (NXDOMAIN)");
    assert!(reach.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn censorship_nxdomain_and_failure_are_reported_not_hidden() {
    let (st, _) = with(FakeProbe::new("1.128.0.1"), Err(DnsError::NxDomain));
    let (_, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    let v = json(&body);
    assert_eq!(v["server"][5]["outcome"], "nxdomain");
    let (st, _) = with(FakeProbe::new("1.128.0.1"), Err(DnsError::Upstream));
    let (_, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    let v = json(&body);
    assert_eq!(v["server"][5]["outcome"], "failed");
    assert!(v["server"][5]["ms"].is_null());
}

#[tokio::test]
async fn censorship_refuses_bad_domain() {
    for bad in ["localhost", "--help", "10.0.0.1", "a..b"] {
        let probe = FakeProbe::new("1.128.0.1");
        let (st, reach) = with(probe.clone(), Ok(vec![]));
        let (status, _, _) = get(st, &format!("/api/censorship/{bad}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        assert!(probe.asked.lock().unwrap().is_empty());
        assert!(reach.0.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn censorship_one_in_flight_per_visitor() {
    let gate = Arc::new(Notify::new());
    let probe = Arc::new(FakeProbe {
        answer: "1.128.0.1",
        udp: Mutex::new(None),
        asked: Mutex::new(Vec::new()),
        hold: Some(gate.clone()),
    });
    let (st, _) = with(probe.clone(), Ok(vec!["1.128.0.1".into()]));
    let me = [("x-forwarded-for", "198.51.100.9")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/censorship/example.com", &me).await })
    };
    while probe.asked.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st.clone(), "/api/censorship/example.com", &me).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    while !first.is_finished() {
        gate.notify_waiters();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
}

#[tokio::test]
async fn censorship_udp_leg_is_an_uncached_query_to_cloudflare() {
    let probe = FakeProbe::new("1.128.0.1");
    let (st, _) = with(probe.clone(), Ok(vec!["1.128.0.1".into()]));
    let (_, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    let v = json(&body);
    assert_eq!(v["server"][5]["name"], "Cloudflare UDP");
    assert_eq!(v["server"][5]["outcome"], "answers", "{v}");
    let asked = probe.asked.lock().unwrap();
    let udp: Vec<_> = asked.iter().filter(|t| t.proto == Proto::Udp).collect();
    assert_eq!(udp.len(), 1);
    assert_eq!(udp[0].ip, "1.1.1.1".parse::<IpAddr>().unwrap());
}

#[tokio::test]
async fn censorship_mixed_answers_reach_only_the_public_address() {
    let (st, reach) = with(
        FakeProbe::new("10.0.0.6"),
        Ok(vec!["10.0.0.5".into(), "1.128.0.1".into()]),
    );
    let (status, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        *reach.0.lock().unwrap(),
        vec![("example.com".to_string(), "1.128.0.1".parse().unwrap())]
    );
}

#[tokio::test]
async fn censorship_refuses_overlong_domain() {
    let probe = FakeProbe::new("1.128.0.1");
    let (st, reach) = with(probe.clone(), Ok(vec![]));
    let long = format!("{}.com", "a".repeat(300));
    let (status, _, _) = get(st, &format!("/api/censorship/{long}"), &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(probe.asked.lock().unwrap().is_empty());
    assert!(reach.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn censorship_slow_site_keeps_the_vantages() {
    let probe = FakeProbe::new("1.128.0.1");
    let (st, _) = with(probe, Ok(vec!["1.128.0.1".into()]));
    let st = State {
        reach: Arc::new(FakeReach(Mutex::new(Vec::new()), true)),
        probe_timeout: Duration::from_millis(400),
        ..st
    };
    let (status, _, body) = get(st, "/api/censorship/example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["server"].as_array().unwrap().len(), 6);
    assert_eq!(v["reach"]["ok"], false);
    assert_eq!(v["reach"]["detail"], "timed out");
}

#[tokio::test]
async fn censorship_busy_when_every_check_slot_is_taken() {
    let probe = FakeProbe::new("1.128.0.1");
    let (st, reach) = with(probe.clone(), Ok(vec!["1.128.0.1".into()]));
    let st = State {
        probe_slots: Arc::new(tokio::sync::Semaphore::new(0)),
        ..st
    };
    let (status, headers, body) = get(st, "/api/censorship/example.com", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(json(&body)["error"]["code"], "busy");
    assert_eq!(headers.get("retry-after").unwrap(), "15");
    assert!(probe.asked.lock().unwrap().is_empty());
    assert!(reach.0.lock().unwrap().is_empty());
}
