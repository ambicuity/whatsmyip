// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/mtr/{host}`: target checks, the packet range, the 60 s limit and the cap of two.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use api::mtr::{Failure, MtrCommand, TraceError, Tracer};
use axum::http::StatusCode;
use common::{get, json};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

const RAW: &str = "h 0 192.0.2.1\np 0 1200 0\nh 1 1.1.1.1\np 1 4100 0\np 1 4300 1\n";

#[derive(Default)]
struct FakeTracer {
    calls: Mutex<Vec<(IpAddr, u16)>>,
    hold: Option<Arc<Notify>>,
    fail: bool,
}

impl Tracer for FakeTracer {
    fn trace<'a>(&'a self, ip: IpAddr, cycles: u16) -> BoxFut<'a, Result<String, TraceError>> {
        Box::pin(async move {
            self.calls.lock().unwrap().push((ip, cycles));
            if let Some(n) = &self.hold {
                n.notified().await;
            }
            if self.fail {
                return Err(TraceError::Failed(Failure::exit(Some(1), "fake failure")));
            }
            Ok(RAW.to_string())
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

fn with(tracer: Arc<FakeTracer>, dns: FakeDns) -> api::State {
    api::State {
        tracer,
        dns: Arc::new(dns),
        ..common::state()
    }
}

fn names() -> FakeDns {
    FakeDns(HashMap::from([
        ("example.com", vec!["93.184.216.34"]),
        ("sneaky.example", vec!["93.184.216.34", "10.0.0.5"]),
        ("v6only.example", vec![]),
    ]))
}

#[tokio::test]
async fn traces_resolved_ip_with_default_ten() {
    let t = Arc::new(FakeTracer::default());
    let (status, _, body) = get(with(t.clone(), names()), "/api/mtr/1.1.1.1", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(*t.calls.lock().unwrap(), [("1.1.1.1".parse().unwrap(), 10)]);
    let v = json(&body);
    assert_eq!(v["hops"], 2);
    assert_eq!(v["packets"], 10);
    assert_eq!(v["reached"], true);
    assert_eq!(v["avg_ms"], 4.2);
    assert_eq!(v["loss_pct"], 80.0, "2 of 10 probes answered at the target");
    assert_eq!(v["route"][0]["sent"], 10);
    assert_eq!(v["route"][0]["loss_pct"], 90.0);
    assert_eq!(v["route"][1]["ip"], "1.1.1.1");
}

#[tokio::test]
async fn packets_range_enforced() {
    for bad in ["9", "51", "101", "abc", "-1", ""] {
        let t = Arc::new(FakeTracer::default());
        let uri = format!("/api/mtr/1.1.1.1?packets={bad}");
        let (status, _, body) = get(with(t.clone(), names()), &uri, &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert!(t.calls.lock().unwrap().is_empty());
    }
    let t = Arc::new(FakeTracer::default());
    let (status, _, _) = get(with(t.clone(), names()), "/api/mtr/1.1.1.1?packets=50", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(t.calls.lock().unwrap()[0].1, 50);
}

#[tokio::test]
async fn name_is_resolved_and_ip_traced() {
    let t = Arc::new(FakeTracer::default());
    let (status, _, body) = get(with(t.clone(), names()), "/api/mtr/Example.com", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        t.calls.lock().unwrap()[0].0,
        "93.184.216.34".parse::<IpAddr>().unwrap()
    );
    let v = json(&body);
    assert_eq!(v["target"], "example.com");
    assert_eq!(v["ip"], "93.184.216.34");
    assert_eq!(v["reached"], false);
}

#[tokio::test]
async fn refuses_non_public_and_option_like_targets() {
    let long = "a".repeat(300);
    let targets = [
        "localhost",
        "127.0.0.1",
        "10.0.0.1",
        "[::1]",
        "::1",
        "169.254.169.254",
        "sneaky.example",
        long.as_str(),
        "a;rm%20-rf%20%2F",
        "--help",
        "-n",
        "%20",
    ];
    for target in targets {
        let t = Arc::new(FakeTracer::default());
        let (status, _, body) =
            get(with(t.clone(), names()), &format!("/api/mtr/{target}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{target}: {body}");
        assert!(t.calls.lock().unwrap().is_empty(), "{target} reached mtr");
    }
    // An empty target is not a route at all.
    let t = Arc::new(FakeTracer::default());
    let (status, _, _) = get(with(t.clone(), names()), "/api/mtr/", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(t.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn ipv6_only_name_is_refused_with_message() {
    let t = Arc::new(FakeTracer::default());
    let (status, _, body) = get(with(t.clone(), names()), "/api/mtr/v6only.example", &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body.contains("IPv6-only targets are not supported yet"),
        "{body}"
    );
    let (status, _, body) = get(with(t.clone(), names()), "/api/mtr/2606:4700::1111", &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("IPv6"), "{body}");
    assert!(t.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn third_concurrent_trace_is_busy() {
    let gate = Arc::new(Notify::new());
    let t = Arc::new(FakeTracer {
        hold: Some(gate.clone()),
        ..FakeTracer::default()
    });
    let st = with(t.clone(), names());
    let held: Vec<_> = ["203.0.113.1", "203.0.113.2"]
        .into_iter()
        .map(|ip| {
            let st = st.clone();
            tokio::spawn(
                async move { get(st, "/api/mtr/1.1.1.1", &[("x-forwarded-for", ip)]).await },
            )
        })
        .collect();
    while t.calls.lock().unwrap().len() < 2 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, headers, body) = get(
        st.clone(),
        "/api/mtr/1.1.1.1",
        &[("x-forwarded-for", "203.0.113.3")],
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(headers["retry-after"], "15");
    assert_eq!(json(&body)["error"]["code"], "busy");
    gate.notify_waiters();
    for h in held {
        assert_eq!(h.await.unwrap().0, StatusCode::OK);
    }
}

#[tokio::test]
async fn slot_is_released_after_failure() {
    let t = Arc::new(FakeTracer {
        fail: true,
        ..FakeTracer::default()
    });
    let st = with(t.clone(), names());
    for _ in 0..3 {
        let (status, _, _) = get(st.clone(), "/api/mtr/1.1.1.1", &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    }
    assert_eq!(t.calls.lock().unwrap().len(), 3, "every call got a slot");
}

#[tokio::test]
async fn hung_trace_is_killed_at_timeout() {
    let st = api::State {
        tracer: Arc::new(MtrCommand::new("tests/data/slow-mtr.sh")),
        mtr_timeout: Duration::from_millis(300),
        ..common::state()
    };
    let start = Instant::now();
    let (status, _, body) = get(st, "/api/mtr/1.1.1.1", &[]).await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{body}");
    assert!(body.contains("longer than"), "{body}");
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn mtr_command_parses_fake_binary() {
    let out = MtrCommand::new("tests/data/fake-mtr.sh")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await
        .unwrap();
    assert!(
        out.starts_with("args --raw --report-cycles 10 --interval 1 --max-ttl 30 1.1.1.1\n"),
        "{out}"
    );
    assert!(out.contains("h 1 1.1.1.1"));
    let missing = MtrCommand::new("tests/data/no-such-mtr")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await;
    assert_eq!(missing, Err(TraceError::Unavailable));
}

#[tokio::test]
async fn mtr_command_reports_why_it_failed() {
    let got = MtrCommand::new("tests/data/denied-mtr.sh")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await;
    let Err(TraceError::Failed(why)) = got else {
        panic!("expected Failed, got {got:?}");
    };
    assert_eq!(
        why.log_line(),
        "mtr: exit status 1: no permission to open raw sockets"
    );
}

#[tokio::test]
async fn the_log_line_never_carries_text_from_the_target() {
    // The script writes its arguments (the target) and a hostile name to stderr, exits 2.
    let target = "81.2.69.142";
    let got = MtrCommand::new("tests/data/echo-mtr.sh")
        .trace(target.parse().unwrap(), 10)
        .await;
    let Err(TraceError::Failed(why)) = got else {
        panic!("expected Failed, got {got:?}");
    };
    let line = why.log_line();
    assert_eq!(line, "mtr: exit status 2: mtr reported an error");
    for leaked in [target, "evil.example", "81.2.69"] {
        assert!(!line.contains(leaked), "{leaked} in {line}");
    }
}

#[tokio::test]
async fn timed_out_child_is_killed_and_slots_return() {
    let pid_file = std::path::Path::new("/tmp/whatsmyip-pid-mtr.pid");
    let _ = std::fs::remove_file(pid_file);
    let st = api::State {
        tracer: Arc::new(MtrCommand::new("tests/data/pid-mtr.sh")),
        mtr_timeout: Duration::from_millis(400),
        ..common::state()
    };
    // More timed-out traces than slots: a leaked slot would turn the last into 503 busy.
    for _ in 0..3 {
        let (status, _, body) = get(st.clone(), "/api/mtr/1.1.1.1", &[]).await;
        assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{body}");
    }
    let pid = std::fs::read_to_string(pid_file).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let alive = std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .status()
        .unwrap()
        .success();
    assert!(!alive, "mtr child {pid} still running after the timeout");
}

#[tokio::test]
async fn one_trace_at_a_time_per_visitor() {
    let gate = Arc::new(Notify::new());
    let t = Arc::new(FakeTracer {
        hold: Some(gate.clone()),
        ..FakeTracer::default()
    });
    let st = with(t.clone(), names());
    let me = [("x-forwarded-for", "2001:db8:5:6::1")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/mtr/1.1.1.1", &me).await })
    };
    while t.calls.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Same /64, other address: the same visitor.
    let again = [("x-forwarded-for", "2001:db8:5:6::99")];
    let (status, headers, body) = get(st.clone(), "/api/mtr/1.1.1.1", &again).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(json(&body)["error"]["code"], "rate_limited");
    assert!(body.contains("already running"), "{body}");
    assert_eq!(headers["retry-after"], "15");
    assert_eq!(t.calls.lock().unwrap().len(), 1);
    gate.notify_waiters();
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
    let done = Arc::new(FakeTracer::default());
    let st = api::State { tracer: done, ..st };
    let (status, _, body) = get(st, "/api/mtr/1.1.1.1", &me).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "slot for this visitor came back: {body}"
    );
}

#[tokio::test]
async fn non_utf8_output_still_parses() {
    let out = MtrCommand::new("tests/data/latin1-mtr.sh")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await
        .unwrap();
    assert!(out.contains("h 0 192.0.2.1"), "{out}");
    assert!(out.contains("r\u{FFFD}uter.example"), "{out}");
}

#[tokio::test]
async fn endless_output_stops_at_the_limit() {
    let start = Instant::now();
    let got = MtrCommand::new("tests/data/flood-mtr.sh")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await;
    let Err(TraceError::Failed(why)) = got else {
        panic!("expected Failed, got {:?}", got.map(|o| o.len()));
    };
    assert_eq!(why.log_line(), "mtr: output passed 1 MiB");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn mtr_child_gets_path_and_nothing_else_from_the_api() {
    let out = MtrCommand::new("tests/data/env-mtr.sh")
        .trace("1.1.1.1".parse().unwrap(), 10)
        .await
        .unwrap();
    assert!(out.lines().any(|l| l.starts_with("PATH=")), "{out}");
    assert!(!out.lines().any(|l| l.starts_with("HOME=")), "{out}");
}
