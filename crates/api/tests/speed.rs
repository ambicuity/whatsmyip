// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/speed/down` and `POST /api/speed/up`: exact sizes, caps and the per-IP budget.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::speed::{SPEED_BUDGET, SPEED_MAX_REQUEST, SpeedBudget};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{PEER, json, send_raw};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

async fn down(
    state: api::State,
    query: &str,
    peer: &str,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let req = Request::get(format!("/api/speed/down{query}"))
        .body(Body::empty())
        .unwrap();
    send_raw(state, req, peer).await
}

async fn up(state: api::State, body: Vec<u8>, peer: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::post("/api/speed/up")
        .body(Body::from(body))
        .unwrap();
    let (status, _, bytes) = send_raw(state, req, peer).await;
    (status, bytes)
}

fn small_budget(bytes: u64) -> api::State {
    api::State {
        speed: Arc::new(SpeedBudget::new(bytes, Duration::from_secs(60))),
        ..common::state()
    }
}

#[test]
fn caps_match_product_decision() {
    assert_eq!(SPEED_MAX_REQUEST, 25_000_000);
    assert_eq!(SPEED_BUDGET, 200_000_000);
}

#[tokio::test]
async fn down_returns_exact_bytes_uncached() {
    let (status, headers, body) = down(common::state(), "?bytes=100000", PEER).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.len(), 100_000);
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(headers["content-type"], "application/octet-stream");
    assert_eq!(headers["timing-allow-origin"], "*");
    assert!(headers.get("content-encoding").is_none());
}

#[tokio::test]
async fn down_zero_bytes_is_a_ping() {
    let (status, _, body) = down(common::state(), "?bytes=0", PEER).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 0));
}

#[tokio::test]
async fn down_rejects_bad_bytes() {
    for q in ["", "?bytes=", "?bytes=-1", "?bytes=abc", "?bytes=1.5"] {
        let (status, _, _) = down(common::state(), q, PEER).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{q}");
    }
}

#[tokio::test]
async fn down_caps_request_size() {
    let (status, _, _) = down(common::state(), "?bytes=25000001", PEER).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, body) = down(common::state(), "?bytes=25000000", PEER).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 25_000_000));
}

#[tokio::test]
async fn download_block_is_not_compressible() {
    let (_, _, body) = down(common::state(), "?bytes=65536", PEER).await;
    let distinct: HashSet<u8> = body.iter().copied().collect();
    assert_eq!(distinct.len(), 256);
    let blocks: HashSet<&[u8]> = body.chunks(1024).collect();
    assert_eq!(blocks.len(), 64, "no 1 KiB block repeats");
}

#[tokio::test]
async fn up_counts_and_discards() {
    let (status, body) = up(common::state(), vec![7u8; 300_000], PEER).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json(std::str::from_utf8(&body).unwrap())["received"],
        300_000
    );
}

#[tokio::test]
async fn up_lets_the_page_read_its_timing() {
    let req = Request::post("/api/speed/up")
        .body(Body::from(vec![7u8; 1000]))
        .unwrap();
    let (status, headers, _) = send_raw(common::state(), req, PEER).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["timing-allow-origin"], "*");
    assert_eq!(headers["cache-control"], "no-store");
}

#[tokio::test]
async fn up_rejects_oversized_body() {
    let (status, _) = up(
        common::state(),
        vec![0u8; SPEED_MAX_REQUEST as usize + 1],
        PEER,
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn budget_blocks_once_spent_per_ip() {
    let state = small_budget(1_000_000);
    let (s1, _, _) = down(state.clone(), "?bytes=600000", PEER).await;
    let (s2, _, _) = down(state.clone(), "?bytes=300000", PEER).await;
    let (s3, headers, _) = down(state.clone(), "?bytes=300000", PEER).await;
    assert_eq!(
        (s1, s2, s3),
        (
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::TOO_MANY_REQUESTS
        )
    );
    assert!(headers.get("retry-after").is_some());
    let (s4, _) = up(state, vec![1u8; 300_000], PEER).await;
    assert_eq!(
        s4,
        StatusCode::TOO_MANY_REQUESTS,
        "uploads share the budget"
    );
}

#[tokio::test]
async fn budget_is_per_ip() {
    let state = small_budget(1_000_000);
    let (a, _, _) = down(state.clone(), "?bytes=1000000", PEER).await;
    let (b, _, _) = down(state.clone(), "?bytes=1000000", "198.51.100.8:40000").await;
    assert_eq!((a, b), (StatusCode::OK, StatusCode::OK));
}

#[tokio::test]
async fn tiny_requests_still_cost_a_minimum() {
    // 64 KiB minimum charge: a 1 MB budget allows 15 pings, not unlimited.
    let state = small_budget(1_000_000);
    let mut last = StatusCode::OK;
    for _ in 0..20 {
        last = down(state.clone(), "?bytes=0", PEER).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn speed_routes_skip_the_request_counter() {
    let state = common::state();
    for _ in 0..70 {
        let (status, _, _) = down(state.clone(), "?bytes=0", PEER).await;
        assert_eq!(status, StatusCode::OK);
    }
}

#[tokio::test]
async fn a_full_server_window_answers_busy_for_everyone() {
    let st = api::State {
        speed: Arc::new(
            SpeedBudget::new(SPEED_BUDGET, Duration::from_secs(60)).with_server_limit(1_000_000),
        ),
        ..common::state()
    };
    let (status, _, _) = down(st.clone(), "?bytes=1000000", "81.2.69.142:1").await;
    assert_eq!(status, StatusCode::OK);
    let (status, headers, body) = down(st, "?bytes=1000000", "81.2.69.143:1").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let v = json(&String::from_utf8(body).unwrap());
    assert_eq!(v["error"]["code"], "busy");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("speed tests"),
        "{v}"
    );
    assert_eq!(headers["retry-after"], "60");
}
