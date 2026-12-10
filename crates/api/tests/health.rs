// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Health, unknown paths and CORS.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use axum::http::StatusCode;
use common::{get, json, state};

#[tokio::test]
async fn health_reports_ok_and_version() {
    let (status, _, body) = get(state(), "/api/health", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["status"], "ok");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert!(v["uptime_s"].is_u64());
    assert_eq!(
        v["geoip"]["city"].as_str().map(str::len),
        Some(10),
        "build date"
    );
    assert_eq!(
        v["geoip"]["asn"].as_str().map(str::len),
        Some(10),
        "build date"
    );
}

#[tokio::test]
async fn unknown_path_is_uniform_not_found() {
    let (status, _, body) = get(state(), "/api/nope", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let v = json(&body);
    assert_eq!(v["error"]["code"], "not_found");
    assert!(
        v["error"]["message"]
            .as_str()
            .is_some_and(|m| !m.is_empty())
    );
}

#[tokio::test]
async fn every_response_allows_any_origin() {
    for path in ["/api/health", "/api/nope"] {
        let (_, headers, _) = get(state(), path, &[("Origin", "https://example.org")]).await;
        assert_eq!(headers["access-control-allow-origin"], "*", "{path}");
    }
}

#[tokio::test]
async fn errors_follow_the_negotiated_format() {
    let (status, headers, body) = get(state(), "/api/nope", &[("User-Agent", "curl/8.7.1")]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        headers["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/plain")
    );
    assert_eq!(body, "error: not_found: No such endpoint\n");
    let (_, _, body) = get(state(), "/api/nope?format=yaml", &[]).await;
    assert_eq!(
        body,
        "error:\n  code: \"not_found\"\n  message: \"No such endpoint\"\n"
    );
}

#[tokio::test]
async fn every_response_forbids_content_sniffing() {
    for path in ["/api/health", "/api/nope", "/api/ip?format=text"] {
        let (_, headers, _) = get(state(), path, &[]).await;
        assert_eq!(headers["x-content-type-options"], "nosniff", "{path}");
    }
}
