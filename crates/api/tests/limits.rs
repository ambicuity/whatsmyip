// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Trusted client-IP rules and the 60-per-minute rate limit.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{get, json, send};

const SECRET: &str = "test-secret-0123456789";

fn secret_state() -> State {
    State {
        origin_secret: Some(SECRET.into()),
        ..State::for_tests()
    }
}

async fn remaining(st: &State, headers: &[(&str, &str)]) -> String {
    let (_, h, _) = get(st.clone(), "/api/nope", headers).await;
    h["x-ratelimit-remaining"].to_str().unwrap().to_string()
}

async fn remaining_from(st: &State, peer: &str) -> String {
    let req = Request::get("/api/nope").body(Body::empty()).unwrap();
    let (_, h, _) = send(st.clone(), req, peer).await;
    h["x-ratelimit-remaining"].to_str().unwrap().to_string()
}

#[tokio::test]
async fn secret_header_selects_x_client_ip() {
    let st = secret_state();
    let a = [("X-Origin-Secret", SECRET), ("X-Client-IP", "81.2.69.142")];
    let b = [("X-Origin-Secret", SECRET), ("X-Client-IP", "81.2.69.143")];
    assert_eq!(remaining(&st, &a).await, "59");
    assert_eq!(
        remaining(&st, &b).await,
        "59",
        "a different client has its own bucket"
    );
    assert_eq!(remaining(&st, &a).await, "58");
}

#[tokio::test]
async fn wrong_or_missing_secret_ignores_x_client_ip() {
    let st = secret_state();
    assert_eq!(
        remaining(&st, &[("X-Client-IP", "81.2.69.142")]).await,
        "59"
    );
    assert_eq!(
        remaining(&st, &[("X-Client-IP", "81.2.69.200")]).await,
        "58"
    );
    let wrong = [("X-Origin-Secret", "nope"), ("X-Client-IP", "81.2.69.201")];
    assert_eq!(remaining(&st, &wrong).await, "57", "same peer, same bucket");
    let no_secret = State::for_tests();
    let forged = [("X-Origin-Secret", ""), ("X-Client-IP", "81.2.69.142")];
    assert_eq!(remaining(&no_secret, &forged).await, "59");
    assert_eq!(
        remaining(&no_secret, &[("X-Client-IP", "1.2.3.4")]).await,
        "58"
    );
}

#[tokio::test]
async fn forwarded_for_last_value_used() {
    // The last value is the one the nearest proxy (Caddy) appended; earlier ones are the
    // client's own claim.
    let st = State::for_tests();
    let h = [("X-Forwarded-For", "10.0.0.1, 81.2.69.142")];
    assert_eq!(remaining(&st, &h).await, "59");
    assert_eq!(
        remaining(&st, &[("X-Forwarded-For", "81.2.69.142")]).await,
        "58"
    );
    assert_eq!(
        remaining(&st, &[]).await,
        "59",
        "the peer is another client"
    );
}

#[tokio::test]
async fn peer_address_is_the_fallback() {
    let st = State::for_tests();
    assert_eq!(remaining_from(&st, "203.0.113.5:1000").await, "59");
    assert_eq!(remaining_from(&st, "203.0.113.5:2000").await, "58");
    assert_eq!(remaining_from(&st, "203.0.113.6:1000").await, "59");
}

#[tokio::test]
async fn sixty_first_request_is_429_with_retry_after_and_error_code() {
    let st = State::for_tests();
    for _ in 0..60 {
        let (status, _, _) = get(st.clone(), "/api/nope", &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    let (status, h, body) = get(st.clone(), "/api/nope", &[]).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(json(&body)["error"]["code"], "rate_limited");
    let retry: u64 = h["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=60).contains(&retry));
    assert_eq!(h["x-ratelimit-remaining"], "0");
    assert_eq!(h["x-ratelimit-limit"], "60");
}

#[tokio::test]
async fn ipv6_neighbours_in_one_64_share_a_bucket() {
    let st = State::for_tests();
    assert_eq!(remaining_from(&st, "[2001:4860:1:2::1]:1").await, "59");
    assert_eq!(remaining_from(&st, "[2001:4860:1:2::ffff]:1").await, "58");
    assert_eq!(remaining_from(&st, "[2001:4860:1:3::1]:1").await, "59");
}

#[tokio::test]
async fn health_is_not_counted() {
    let st = State::for_tests();
    for _ in 0..70 {
        let (status, h, _) = get(st.clone(), "/api/health", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(h.get("x-ratelimit-remaining").is_none());
    }
    assert_eq!(remaining(&st, &[]).await, "59");
}

async fn remaining_via(st: &State, peer: &str, forwarded: &str) -> String {
    let req = Request::get("/api/nope")
        .header("X-Forwarded-For", forwarded)
        .body(Body::empty())
        .unwrap();
    let (_, h, _) = send(st.clone(), req, peer).await;
    h["x-ratelimit-remaining"].to_str().unwrap().to_string()
}

#[tokio::test]
async fn forwarded_for_from_a_public_peer_is_ignored() {
    let st = State::for_tests();
    // A caller reaching the API directly cannot pick a fresh address per request.
    assert_eq!(remaining_via(&st, "81.2.69.142:1", "1.1.1.1").await, "59");
    assert_eq!(remaining_via(&st, "81.2.69.142:2", "8.8.8.8").await, "58");
    // Through the proxy (Docker's private gateway) the header still names the visitor.
    assert_eq!(
        remaining_via(&st, "172.17.0.1:3", "81.2.69.142").await,
        "57"
    );
}
