// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/blocklist/{ip}` against fake DNSBL answers (no network in tests).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver};
use axum::http::StatusCode;
use common::{get, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

/// Spamhaus refuses us (127.255.255.254 on its test entry), SpamCop has the visitor clean,
/// Barracuda lists them, every other list does not answer.
#[derive(Default)]
struct FakeLists {
    seen: Mutex<Vec<String>>,
    hold: Option<Arc<Notify>>,
}

impl DnsLookup for FakeLists {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            assert_eq!(rt, RecordType::A);
            self.seen.lock().unwrap().push(name.to_string());
            if let Some(h) = &self.hold {
                h.notified().await;
            }
            let test = name.starts_with("2.0.0.127.");
            let zone = name.splitn(5, '.').nth(4).unwrap_or_default();
            match (zone, test) {
                ("zen.spamhaus.org", _) => Ok(vec!["127.255.255.254".into()]),
                ("bl.spamcop.net", true) => Ok(vec!["127.0.0.2".into()]),
                ("bl.spamcop.net", false) => Err(DnsError::NxDomain),
                ("b.barracudacentral.org", _) => Ok(vec!["127.0.0.2".into()]),
                _ => Err(DnsError::Upstream),
            }
        })
    }
}

fn with(lists: Arc<FakeLists>) -> State {
    State {
        dnsbl: lists,
        ..common::state()
    }
}

#[tokio::test]
async fn blocklist_counts_only_lists_that_answered() {
    let lists = Arc::new(FakeLists::default());
    let (status, _, body) = get(with(lists.clone()), "/api/blocklist/1.2.3.4", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["ip"], "1.2.3.4");
    assert_eq!(v["lists"].as_array().unwrap().len(), 22);
    assert_eq!(v["lists"][0]["name"], "Spamhaus ZEN");
    assert_eq!(
        v["lists"][0]["state"], "no_answer",
        "refusal code is not clean"
    );
    assert_eq!(v["lists"][1]["state"], "clean");
    assert_eq!(v["lists"][2]["state"], "listed");
    assert_eq!(v["listed"], 1);
    assert_eq!(v["answered"], 2);
    let seen = lists.seen.lock().unwrap();
    assert!(seen.contains(&"4.3.2.1.bl.spamcop.net".to_string()));
    assert!(seen.contains(&"2.0.0.127.bl.spamcop.net".to_string()));
    assert!(
        seen.iter()
            .all(|n| n.starts_with("4.3.2.1.") || n.starts_with("2.0.0.127."))
    );
}

#[tokio::test]
async fn blocklist_refuses_private_or_bad_targets() {
    for bad in [
        "10.0.0.1",
        "127.0.0.1",
        "::1",
        "example.com",
        "1.2.3",
        "fe80::1",
        &"1".repeat(300),
    ] {
        let lists = Arc::new(FakeLists::default());
        let (status, _, body) =
            get(with(lists.clone()), &format!("/api/blocklist/{bad}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert!(lists.seen.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn blocklist_v6_asks_only_v6_lists() {
    let lists = Arc::new(FakeLists::default());
    let (status, _, body) = get(with(lists.clone()), "/api/blocklist/2606:4700::1111", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    let names: Vec<_> = v["lists"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["zone"].clone())
        .collect();
    assert_eq!(names, ["zen.spamhaus.org"]);
    assert!(
        lists
            .seen
            .lock()
            .unwrap()
            .iter()
            .all(|n| n.ends_with(".zen.spamhaus.org"))
    );
}

#[tokio::test]
async fn blocklist_one_in_flight_per_visitor() {
    let gate = Arc::new(Notify::new());
    let lists = Arc::new(FakeLists {
        hold: Some(gate.clone()),
        ..FakeLists::default()
    });
    let st = with(lists.clone());
    let me = [("x-forwarded-for", "198.51.100.11")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/blocklist/1.2.3.4", &me).await })
    };
    while lists.seen.lock().unwrap().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st.clone(), "/api/blocklist/1.2.3.4", &me).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    while !first.is_finished() {
        gate.notify_waiters();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(first.await.unwrap().0, StatusCode::OK);
}

#[tokio::test]
async fn slow_list_reads_no_answer_not_a_timeout() {
    let gate = Arc::new(Notify::new());
    let lists = Arc::new(FakeLists {
        hold: Some(gate),
        ..FakeLists::default()
    });
    let st = State {
        dnsbl_query_timeout: Duration::from_millis(50),
        ..with(lists)
    };
    let (status, _, body) = get(st, "/api/blocklist/1.2.3.4", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["answered"], 0);
    assert!(
        v["lists"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["state"] == "no_answer")
    );
}

#[tokio::test]
async fn blocklist_busy_when_every_check_slot_is_taken() {
    let lists = Arc::new(FakeLists::default());
    let st = State {
        probe_slots: Arc::new(tokio::sync::Semaphore::new(0)),
        ..with(lists.clone())
    };
    let (status, headers, body) = get(st, "/api/blocklist/1.2.3.4", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(json(&body)["error"]["code"], "busy");
    assert_eq!(headers.get("retry-after").unwrap(), "15");
    assert!(lists.seen.lock().unwrap().is_empty());
}
