// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/ping/{host}?count=N`: the target's own row of a trace, the count range, target
//! checks (including names that resolve to private addresses), and the shared trace limits.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::mtr::{Failure, TraceError, Tracer};
use axum::http::StatusCode;
use common::{get, json};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// Hop 0 is a router; hop 1 is 1.1.1.1, answering 2 probes (4.1 and 4.3 ms).
const RAW: &str = "h 0 192.0.2.1\np 0 1200 0\nh 1 1.1.1.1\np 1 4100 0\np 1 4300 1\n";

#[derive(Default)]
struct FakeTracer {
    calls: Mutex<Vec<(IpAddr, u16)>>,
    hold: Option<Arc<Notify>>,
    fail: bool,
    stall: bool,
    /// Output to return instead of [`RAW`].
    raw: Option<&'static str>,
}

impl Tracer for FakeTracer {
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>> {
        Box::pin(async move {
            self.calls.lock().unwrap().push((ip, cycles));
            if let Some(n) = &self.hold {
                n.notified().await;
            }
            if self.stall {
                std::future::pending::<()>().await;
            }
            if self.fail {
                return Err(TraceError::Failed(Failure::exit(Some(1), "fake failure")));
            }
            Ok(self.raw.unwrap_or(RAW).to_string())
        })
    }
}

#[derive(Default)]
struct FakeDns(HashMap<&'static str, Vec<&'static str>>);

impl DnsLookup for FakeDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            assert_eq!(rt, RecordType::A);
            match self.0.get(name) {
                Some(v) if v.is_empty() => Err(DnsError::NoRecords),
                Some(v) => Ok(v.iter().map(|s| s.to_string()).collect()),
                None => Err(DnsError::NxDomain),
            }
        })
    }
}

fn names() -> FakeDns {
    FakeDns(HashMap::from([
        ("example.com", vec!["93.184.216.34"]),
        ("private.example", vec!["10.0.0.5"]),
        ("loopback.example", vec!["127.0.0.1"]),
        ("mixed.example", vec!["93.184.216.34", "192.168.1.1"]),
        ("v6only.example", vec![]),
    ]))
}

fn with(tracer: Arc<FakeTracer>) -> api::State {
    api::State {
        tracer,
        dns: Arc::new(names()),
        ..common::state()
    }
}

fn calls(t: &FakeTracer) -> Vec<(IpAddr, u16)> {
    t.calls.lock().unwrap().clone()
}

#[tokio::test]
async fn default_count_is_five_and_the_target_row_gives_the_stats() {
    let t = Arc::new(FakeTracer::default());
    let (status, _, body) = get(with(t.clone()), "/api/ping/1.1.1.1", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(calls(&t), [("1.1.1.1".parse().unwrap(), 5)]);
    let v = json(&body);
    assert_eq!(v["target"], "1.1.1.1");
    assert_eq!(v["ip"], "1.1.1.1");
    assert_eq!((v["sent"].as_u64(), v["recv"].as_u64()), (Some(5), Some(2)));
    assert_eq!(v["loss_pct"], 60.0);
    assert_eq!(v["best_ms"], 4.1);
    assert_eq!(v["avg_ms"], 4.2);
    assert_eq!(v["worst_ms"], 4.3);
    assert_eq!(v["stdev_ms"], 0.1);
    assert_eq!(v["reached"], true);
}

#[tokio::test]
async fn count_range_is_four_to_twenty() {
    for bad in ["3", "21", "0", "abc", "-1", "", "4.5"] {
        let t = Arc::new(FakeTracer::default());
        let uri = format!("/api/ping/1.1.1.1?count={bad}");
        let (status, _, body) = get(with(t.clone()), &uri, &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert!(
            body.contains("count must be a whole number from 4 to 20"),
            "{body}"
        );
        assert!(calls(&t).is_empty(), "{bad} reached the tracer");
    }
    for good in [4, 20] {
        let t = Arc::new(FakeTracer::default());
        let uri = format!("/api/ping/1.1.1.1?count={good}");
        let (status, _, body) = get(with(t.clone()), &uri, &[]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(calls(&t)[0].1, good);
    }
}

#[tokio::test]
async fn a_target_that_never_answers_has_null_timings() {
    let t = Arc::new(FakeTracer::default());
    let (status, _, body) = get(with(t.clone()), "/api/ping/Example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(calls(&t)[0].0, "93.184.216.34".parse::<IpAddr>().unwrap());
    let v = json(&body);
    assert_eq!(v["target"], "example.com");
    assert_eq!(v["ip"], "93.184.216.34");
    assert_eq!(v["reached"], false);
    assert_eq!(v["loss_pct"], 100.0);
    assert_eq!((v["sent"].as_u64(), v["recv"].as_u64()), (Some(5), Some(0)));
    for k in ["best_ms", "avg_ms", "worst_ms", "stdev_ms"] {
        assert!(v[k].is_null(), "{k}: {v}");
    }
}

#[tokio::test]
async fn name_resolving_to_private_address_is_refused() {
    for name in ["private.example", "loopback.example", "mixed.example"] {
        let t = Arc::new(FakeTracer::default());
        let (status, _, body) = get(with(t.clone()), &format!("/api/ping/{name}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {body}");
        assert!(body.contains("refused"), "{name}: {body}");
        assert!(calls(&t).is_empty(), "{name} reached the tracer");
    }
}

#[tokio::test]
async fn option_like_private_and_v6_targets_never_reach_the_tracer() {
    let long = "a".repeat(300);
    let targets = [
        "localhost",
        "127.0.0.1",
        "10.0.0.1",
        "169.254.169.254",
        "[::1]",
        "2606:4700::1111",
        "v6only.example",
        "nowhere.example",
        long.as_str(),
        "a;rm%20-rf%20%2F",
        "--help",
        "-c",
        "%20",
    ];
    for target in targets {
        let t = Arc::new(FakeTracer::default());
        let (status, _, body) = get(with(t.clone()), &format!("/api/ping/{target}"), &[]).await;
        assert!(status.is_client_error(), "{target}: {status} {body}");
        assert!(calls(&t).is_empty(), "{target} reached the tracer");
    }
}

#[tokio::test]
async fn second_ping_from_one_visitor_waits_for_the_first() {
    let gate = Arc::new(Notify::new());
    let t = Arc::new(FakeTracer {
        hold: Some(gate.clone()),
        ..FakeTracer::default()
    });
    let st = with(t.clone());
    let me = [("x-forwarded-for", "203.0.113.20")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/ping/1.1.1.1", &me).await })
    };
    for _ in 0..400 {
        if !calls(&t).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        calls(&t).len(),
        1,
        "the first ping never reached the tracer"
    );
    for path in ["/api/ping/1.1.1.1", "/api/mtr/1.1.1.1"] {
        let (status, _, body) = get(st.clone(), path, &me).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}: {body}");
        assert!(body.contains("already running"), "{body}");
    }
    assert_eq!(calls(&t).len(), 1);
    gate.notify_waiters();
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
}

#[tokio::test]
async fn slot_is_released_after_failure() {
    let t = Arc::new(FakeTracer {
        fail: true,
        ..FakeTracer::default()
    });
    let st = with(t.clone());
    for _ in 0..3 {
        let (status, _, body) = get(st.clone(), "/api/ping/1.1.1.1", &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    }
    assert_eq!(calls(&t).len(), 3, "every call got a slot");
}

#[tokio::test]
async fn a_ping_that_runs_too_long_times_out() {
    let t = Arc::new(FakeTracer {
        stall: true,
        ..FakeTracer::default()
    });
    let st = api::State {
        mtr_timeout: Duration::from_millis(200),
        ..with(t.clone())
    };
    let (status, _, body) = get(st.clone(), "/api/ping/1.1.1.1", &[]).await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{body}");
    assert!(body.contains("longer than"), "{body}");
    let (status, _, _) = get(st, "/api/ping/1.1.1.1", &[]).await;
    assert_eq!(
        status,
        StatusCode::GATEWAY_TIMEOUT,
        "slot and claim came back"
    );
}

#[tokio::test]
async fn sent_received_and_loss_always_agree() {
    // mtr's own sent count (x lines) for the target: 4 probes, 4 replies, though 5 were asked.
    let raw =
        "h 0 1.1.1.1\nx 0 0\np 0 4100 0\nx 0 1\np 0 4200 1\nx 0 2\np 0 4300 2\nx 0 3\np 0 4000 3\n";
    let t = Arc::new(FakeTracer {
        raw: Some(raw),
        ..FakeTracer::default()
    });
    let (status, _, body) = get(with(t), "/api/ping/1.1.1.1", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    let (sent, recv) = (v["sent"].as_u64().unwrap(), v["recv"].as_u64().unwrap());
    assert_eq!((sent, recv), (4, 4), "{body}");
    let loss = v["loss_pct"].as_f64().unwrap();
    assert!(
        (loss - 100.0 * (sent - recv) as f64 / sent as f64).abs() < 1e-9,
        "{body}"
    );
}
