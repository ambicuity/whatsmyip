// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/censorship/{domain}` with fake resolvers and a fake HTTPS reach (no network).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::reach::Reach;
use api::resolvers::{Outcome, ResolverProbe, Sample, Target};
use axum::http::StatusCode;
use common::{get, json};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// Every DoH resolver answers `answer`; records who was asked.
struct FakeProbe {
    answer: &'static str,
    asked: Mutex<Vec<Target>>,
    hold: Option<Arc<Notify>>,
}

impl FakeProbe {
    fn new(answer: &'static str) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
            hold: None,
        })
    }
}

impl ResolverProbe for FakeProbe {
    fn samples<'a>(&'a self, t: Target, _: &'a str, n: usize) -> BoxFut<'a, Vec<Sample>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(t);
            if let Some(h) = &self.hold {
                h.notified().await;
            }
            vec![(Outcome::Answers(vec![self.answer.into()]), Some(12.0)); n]
        })
    }

    fn validates<'a>(&'a self, _: Target) -> BoxFut<'a, Option<bool>> {
        Box::pin(async { None })
    }
}

/// Plain DNS: the DoH host names, and `udp` for anything else.
struct FakeDns {
    udp: Result<Vec<String>, DnsError>,
}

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
                _ => self.udp.clone(),
            }
        })
    }
}

#[derive(Default)]
struct FakeReach(Mutex<Vec<(String, IpAddr)>>);

impl Reach for FakeReach {
    fn https<'a>(&'a self, domain: &'a str, ip: IpAddr) -> BoxFut<'a, shared::api::Reach> {
        Box::pin(async move {
            self.0.lock().unwrap().push((domain.to_string(), ip));
            shared::api::Reach {
                ok: true,
                status: Some(200),
                detail: "HTTP 200".into(),
                ms: Some(30.0),
            }
        })
    }
}

fn with(probe: Arc<FakeProbe>, udp: Result<Vec<String>, DnsError>) -> (State, Arc<FakeReach>) {
    let reach = Arc::new(FakeReach::default());
    let st = State {
        probe,
        dns: Arc::new(FakeDns { udp }),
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
