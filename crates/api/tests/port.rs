// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/port?ports=`: the visitor's own address only, with a fake connector that records
//! every address it is asked to reach (no network).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::dns::BoxFut;
use api::portcheck::{Connector, PortOutcome};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{get, json, send};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// A public visitor, as the proxy in front of the API reports it.
const ME: &str = "81.2.69.142";

#[derive(Default)]
struct FakeConnector {
    calls: Mutex<Vec<(SocketAddr, Duration)>>,
    hold: Option<Arc<Notify>>,
    /// Every port waits the whole `wait`, then reads filtered.
    slow: bool,
}

impl Connector for FakeConnector {
    fn connect<'a>(&'a self, addr: SocketAddr, wait: Duration) -> BoxFut<'a, PortOutcome> {
        Box::pin(async move {
            self.calls.lock().unwrap().push((addr, wait));
            if let Some(h) = &self.hold {
                h.notified().await;
            }
            if self.slow {
                tokio::time::sleep(wait).await;
                return PortOutcome::Filtered;
            }
            match addr.port() {
                80 => PortOutcome::Open,
                22 => PortOutcome::Closed,
                _ => PortOutcome::Filtered,
            }
        })
    }
}

fn with(c: Arc<FakeConnector>) -> api::State {
    api::State {
        ports: c,
        ..common::state()
    }
}

fn calls(c: &FakeConnector) -> Vec<(SocketAddr, Duration)> {
    c.calls.lock().unwrap().clone()
}

fn from_me() -> [(&'static str, &'static str); 1] {
    [("x-forwarded-for", ME)]
}

#[tokio::test]
async fn each_port_gets_a_state_in_request_order() {
    let c = Arc::new(FakeConnector::default());
    let (status, _, body) = get(with(c.clone()), "/api/port?ports=443,22,80", &from_me()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["ip"], ME);
    let got: Vec<(u64, &str, Option<&str>)> = v["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["port"].as_u64().unwrap(),
                p["state"].as_str().unwrap(),
                p["service"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (443, "filtered", Some("HTTPS")),
            (22, "closed", Some("SSH")),
            (80, "open", Some("HTTP")),
        ]
    );
    assert!(calls(&c).iter().all(|(_, w)| *w == Duration::from_secs(2)));
}

#[tokio::test]
async fn a_port_without_a_known_service_has_null_service() {
    let c = Arc::new(FakeConnector::default());
    let (status, _, body) = get(with(c), "/api/port?ports=12345", &from_me()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["ports"][0]["port"], 12345, "{body}");
    assert!(v["ports"][0]["service"].is_null(), "{body}");
}

#[tokio::test]
async fn bad_port_lists_are_refused_without_connecting() {
    for q in [
        "",
        "?ports=",
        "?ports=0",
        "?ports=abc",
        "?ports=65536",
        "?ports=1,2,3,4,5,6,7,8,9,10,11",
        "?port=80",
    ] {
        let c = Arc::new(FakeConnector::default());
        let (status, _, body) = get(with(c.clone()), &format!("/api/port{q}"), &from_me()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{q}: {body}");
        assert!(calls(&c).is_empty(), "{q} connected");
    }
}

#[tokio::test]
async fn non_public_or_ipv6_visitor_is_refused_without_connecting() {
    // No forwarded address: the visitor is the documentation-range test peer.
    let cases: [(&str, &[(&str, &str)]); 5] = [
        ("198.51.100.7:40000", &[]),
        ("127.0.0.1:40000", &[]),
        ("172.18.0.2:40000", &[("x-forwarded-for", "10.0.0.5")]),
        (
            "172.18.0.2:40000",
            &[("x-forwarded-for", "2606:4700::1111")],
        ),
        ("[2a00:1450::1]:40000", &[]),
    ];
    for (peer, headers) in cases {
        let c = Arc::new(FakeConnector::default());
        let mut req = Request::get("/api/port?ports=80");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let (status, _, body) = send(with(c.clone()), req.body(Body::empty()).unwrap(), peer).await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "{peer} {headers:?}: {body}"
        );
        assert!(
            body.contains("Port Check needs a public IPv4 address"),
            "{body}"
        );
        assert!(calls(&c).is_empty(), "{peer} {headers:?} connected");
    }
}

#[tokio::test]
async fn only_the_visitors_own_address_is_ever_connected() {
    let c = Arc::new(FakeConnector::default());
    let uri = "/api/port?ports=80,443&target=1.1.1.1&ip=8.8.8.8&host=example.com&addr=9.9.9.9";
    let headers = [
        ("x-forwarded-for", ME),
        ("x-client-ip", "8.8.4.4"),
        ("x-real-ip", "1.0.0.1"),
        ("host", "evil.example"),
    ];
    let (status, _, body) = get(with(c.clone()), uri, &headers).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // A public peer reached the API directly: its forwarded header is its own claim.
    let mut req = Request::get("/api/port?ports=22&target=1.1.1.1");
    req = req.header("x-forwarded-for", "8.8.8.8");
    let (status, _, body) = send(
        with(c.clone()),
        req.body(Body::empty()).unwrap(),
        "81.2.69.142:5000",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let seen = calls(&c);
    assert_eq!(seen.len(), 3);
    assert!(
        seen.iter().all(|(a, _)| a.ip().to_string() == ME),
        "{seen:?}"
    );
    for unused in ["1.1.1.1", "8.8.8.8", "8.8.4.4", "1.0.0.1", "9.9.9.9"] {
        assert!(!body.contains(unused), "{unused} in {body}");
    }
}

#[tokio::test]
async fn second_run_from_one_visitor_waits_for_the_first() {
    let gate = Arc::new(Notify::new());
    let c = Arc::new(FakeConnector {
        hold: Some(gate.clone()),
        ..FakeConnector::default()
    });
    let st = with(c.clone());
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/port?ports=80", &from_me()).await })
    };
    for _ in 0..400 {
        if !calls(&c).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st.clone(), "/api/port?ports=443", &from_me()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body.contains("already running"), "{body}");
    assert_eq!(calls(&c).len(), 1);
    gate.notify_waiters();
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
    let fresh = api::State {
        ports: Arc::new(FakeConnector::default()),
        ..st
    };
    let (status, _, _) = get(fresh, "/api/port?ports=443", &from_me()).await;
    assert_eq!(status, StatusCode::OK, "the claim came back");
}

#[tokio::test]
async fn all_ports_are_checked_in_parallel() {
    let c = Arc::new(FakeConnector {
        slow: true,
        ..FakeConnector::default()
    });
    let start = Instant::now();
    let uri = "/api/port?ports=1,2,3,4,5,6,7,8,9,10";
    let (status, _, body) = get(with(c.clone()), uri, &from_me()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(calls(&c).len(), 10);
    let v = json(&body);
    assert!(
        v["ports"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["state"] == "filtered")
    );
}

#[tokio::test]
async fn the_standard_rate_limit_applies() {
    let c = Arc::new(FakeConnector::default());
    let st = api::State {
        limiter: Arc::new(api::rate_limit::Limiter::new(2, Duration::from_secs(60))),
        ..with(c.clone())
    };
    for _ in 0..2 {
        let (status, _, _) = get(st.clone(), "/api/port?ports=80", &from_me()).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _, _) = get(st, "/api/port?ports=80", &from_me()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(calls(&c).len(), 2);
}
