// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS leak test: `POST /api/leak`, `GET /api/leak/{token}` and the port 53 listener on
//! loopback (no network beyond 127.0.0.1).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::leak::LeakZone;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{PEER, get, json, send};
use hickory_resolver::proto::op::{Message, MessageType, OpCode, Query, ResponseCode};
use hickory_resolver::proto::rr::{Name, RecordType};
use hickory_resolver::proto::serialize::binary::BinDecodable;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const ZONE: &str = "leak.example.net";
const PEER_IP: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 7));

fn with_zone() -> (State, Arc<LeakZone>) {
    let zone = Arc::new(LeakZone::new(ZONE, "ns.example.net").unwrap());
    let st = State {
        leak: Some(zone.clone()),
        ..common::state()
    };
    (st, zone)
}

async fn start(st: State) -> (StatusCode, serde_json::Value) {
    let req = Request::post("/api/leak").body(Body::empty()).unwrap();
    let (status, _, body) = send(st, req, PEER).await;
    (status, serde_json::from_str(&body).unwrap_or_default())
}

#[tokio::test]
async fn start_issues_token_and_names_on_the_zone() {
    let (st, _) = with_zone();
    let (status, v) = start(st).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let token = v["token"].as_str().unwrap();
    assert!(shared::leak::parse_token(token).is_some());
    assert_eq!(v["zone"], ZONE);
    let names = v["names"].as_array().unwrap();
    assert_eq!(names.len(), shared::leak::LOOKUPS);
    assert_eq!(names[0], format!("0-{token}.{ZONE}"));
}

#[tokio::test]
async fn report_classifies_resolvers_against_the_caller() {
    let (st, zone) = with_zone();
    let (_, v) = start(st.clone()).await;
    let token = v["token"].as_str().unwrap().to_string();
    let now = Instant::now();
    for ip in ["1.128.0.1", "1.128.0.1", "12.81.92.1", "192.0.2.1"] {
        assert!(
            zone.store
                .record(&token, ip.parse::<IpAddr>().unwrap(), now)
        );
    }
    let me = [("x-forwarded-for", "1.128.0.5")];
    let (status, _, body) = get(st, &format!("/api/leak/{token}"), &me).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let r = json(&body);
    assert_eq!(r["queries"], 4);
    assert_eq!(r["resolvers"][0]["ip"], "1.128.0.1");
    assert_eq!(r["resolvers"][0]["kind"], "same_network");
    assert_eq!(r["resolvers"][0]["asn"], "AS1221");
    assert_eq!(r["resolvers"][0]["queries"], 2);
    assert_eq!(r["resolvers"][1]["kind"], "other");
    assert_eq!(r["resolvers"][2]["kind"], "unknown");
    assert_eq!(r["leaks"], 1);
    assert_eq!(r["score"], 50);
    assert!(
        !body.contains("1.128.0.5"),
        "the caller's address is not echoed"
    );
}

#[tokio::test]
async fn unconfigured_server_says_not_available() {
    let (status, v) = start(common::state()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{v}");
    let (status, _, _) = get(common::state(), "/api/leak/0123456789abcdef", &[]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn bad_or_unknown_tokens() {
    let (st, _) = with_zone();
    for bad in ["xyz", "0123456789abcdeg", &"a".repeat(300)] {
        let (status, _, _) = get(st.clone(), &format!("/api/leak/{bad}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (status, _, body) = get(st, "/api/leak/0123456789abcdef", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn no_lookups_yet_reads_unknown_score() {
    let (st, _) = with_zone();
    let (_, v) = start(st.clone()).await;
    let token = v["token"].as_str().unwrap();
    let (status, _, body) = get(st, &format!("/api/leak/{token}"), &[]).await;
    assert_eq!(status, StatusCode::OK);
    let r = json(&body);
    assert_eq!(r["queries"], 0);
    assert!(r["leaks"].is_null() && r["score"].is_null(), "{r}");
}

fn query(name: &str) -> Vec<u8> {
    let mut m = Message::new(99, MessageType::Query, OpCode::Query);
    m.add_query(Query::query(Name::from_ascii(name).unwrap(), RecordType::A));
    m.to_vec().unwrap()
}

#[tokio::test]
async fn listener_answers_udp_and_tcp_and_records() {
    let zone = Arc::new(LeakZone::new(ZONE, "ns.example.net").unwrap());
    let token = zone.store.register(PEER_IP, Instant::now()).unwrap();
    let udp = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (u, t) = (udp.local_addr().unwrap(), tcp.local_addr().unwrap());
    tokio::spawn(api::leak::listener::serve(udp, tcp, zone.clone()));

    let client = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client
        .send_to(&query(&format!("0-{token}.{ZONE}.")), u)
        .await
        .unwrap();
    let mut buf = [0u8; 1500];
    let n = tokio::time::timeout(Duration::from_secs(2), client.recv(&mut buf))
        .await
        .unwrap()
        .unwrap();
    let m = Message::from_bytes(&buf[..n]).unwrap();
    assert_eq!(m.metadata.response_code, ResponseCode::NXDomain);

    let mut s = tokio::net::TcpStream::connect(t).await.unwrap();
    let q = query("example.com.");
    s.write_all(&u16::try_from(q.len()).unwrap().to_be_bytes())
        .await
        .unwrap();
    s.write_all(&q).await.unwrap();
    let len = s.read_u16().await.unwrap();
    let mut body = vec![0u8; usize::from(len)];
    s.read_exact(&mut body).await.unwrap();
    let m = Message::from_bytes(&body).unwrap();
    assert_eq!(m.metadata.response_code, ResponseCode::Refused);

    let (queries, resolvers) = zone.store.read(&token, Instant::now()).unwrap();
    assert_eq!(queries, 1);
    assert_eq!(resolvers[0].0, "127.0.0.1".parse::<IpAddr>().unwrap());
}

#[tokio::test]
async fn an_unidentified_resolver_keeps_the_summary_unknown() {
    // Same network plus one resolver with no ASN: that one may be the leak.
    let (st, zone) = with_zone();
    let (_, v) = start(st.clone()).await;
    let token = v["token"].as_str().unwrap().to_string();
    for ip in ["1.128.0.1", "192.0.2.1"] {
        assert!(
            zone.store
                .record(&token, ip.parse::<IpAddr>().unwrap(), Instant::now())
        );
    }
    let me = [("x-forwarded-for", "1.128.0.5")];
    let (_, _, body) = get(st, &format!("/api/leak/{token}"), &me).await;
    let r = json(&body);
    assert_eq!(r["resolvers"][1]["kind"], "unknown");
    assert!(r["leaks"].is_null() && r["score"].is_null(), "{r}");
}

#[tokio::test]
async fn one_client_holds_at_most_four_live_runs() {
    let (st, _) = with_zone();
    for _ in 0..api::leak::MAX_RUNS_PER_CLIENT {
        assert_eq!(start(st.clone()).await.0, StatusCode::OK);
    }
    let req = Request::post("/api/leak").body(Body::empty()).unwrap();
    let (status, headers, body) = send(st, req, PEER).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], "rate_limited");
    // Nothing is running: the visitor has to wait, not "wait for it to finish".
    let message = v["error"]["message"].as_str().unwrap();
    assert!(!message.contains("already running"), "{message}");
    assert!(message.contains("Try again in"), "{message}");
    let retry: u64 = headers["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=api::leak::TTL.as_secs()).contains(&retry), "{retry}");
}
