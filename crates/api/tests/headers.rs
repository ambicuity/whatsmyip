// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/headers`: echo of the request headers, minus secrets and forwarding headers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use axum::http::StatusCode;
use common::{get, json};

fn names(v: &serde_json::Value) -> Vec<String> {
    v["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p[0].as_str().unwrap().to_string())
        .collect()
}

fn value_of(v: &serde_json::Value, name: &str) -> Option<String> {
    v["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p[0] == name)
        .map(|p| p[1].as_str().unwrap().to_string())
}

#[tokio::test]
async fn headers_echo_in_order() {
    let (status, _, body) = get(
        common::state(),
        "/api/headers",
        &[("user-agent", "TestAgent/1.0"), ("accept", "text/html")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(value_of(&v, "user-agent").as_deref(), Some("TestAgent/1.0"));
    assert_eq!(value_of(&v, "accept").as_deref(), Some("text/html"));
    let n = names(&v);
    let ua = n.iter().position(|x| x == "user-agent").unwrap();
    let acc = n.iter().position(|x| x == "accept").unwrap();
    assert!(ua < acc, "order kept: {n:?}");
}

#[tokio::test]
async fn headers_hide_secrets_and_forwarding() {
    let hidden = [
        ("Cookie", "a=b"),
        ("Authorization", "Bearer x"),
        ("Proxy-Authorization", "Basic y"),
        ("X-Origin-Secret", "s3cret"),
        ("X-Forwarded-For", "203.0.113.9"),
        ("X-Forwarded-Proto", "https"),
        ("X-Real-IP", "203.0.113.9"),
        ("X-Client-IP", "203.0.113.9"),
        ("Forwarded", "for=203.0.113.9"),
        ("CF-Connecting-IP", "203.0.113.9"),
        ("True-Client-IP", "203.0.113.9"),
    ];
    let mut all = hidden.to_vec();
    all.push(("Accept-Language", "en-GB"));
    let (_, _, body) = get(common::state(), "/api/headers", &all).await;
    let v = json(&body);
    let n = names(&v);
    for (h, _) in hidden {
        assert!(!n.contains(&h.to_ascii_lowercase()), "{h} leaked: {n:?}");
    }
    assert!(!body.contains("s3cret") && !body.contains("203.0.113.9"));
    assert_eq!(value_of(&v, "accept-language").as_deref(), Some("en-GB"));
}

#[tokio::test]
async fn headers_cap_count_and_length() {
    let long = "v".repeat(2048);
    let owned: Vec<(String, String)> = (0..100)
        .map(|i| (format!("x-test-{i}"), long.clone()))
        .collect();
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let (_, _, body) = get(common::state(), "/api/headers", &refs).await;
    let v = json(&body);
    let list = v["headers"].as_array().unwrap();
    assert_eq!(list.len(), 64);
    assert!(
        list.iter()
            .all(|p| p[1].as_str().unwrap().chars().count() <= 512)
    );
}
