// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/asn/{asn}`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use axum::http::StatusCode;
use common::{get, json, state};

#[tokio::test]
async fn asn_profile_shape() {
    let (status, _, body) = get(state(), "/api/asn/AS1221", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["asn"], "AS1221");
    assert_eq!(v["name"], "Telstra Pty Ltd");
    assert!(v["prefixes_v4"].as_u64().unwrap() > 0);
    assert!(v["prefixes_v6"].is_u64());
}

#[tokio::test]
async fn bare_number_and_lower_case_accepted() {
    for path in ["/api/asn/1221", "/api/asn/as1221"] {
        let (status, _, body) = get(state(), path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(json(&body)["asn"], "AS1221");
    }
}

#[tokio::test]
async fn unknown_asn_is_404_not_found() {
    let (status, _, body) = get(state(), "/api/asn/AS4000000", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json(&body)["error"]["code"], "not_found");
    assert!(
        json(&body)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("AS4000000")
    );
}

#[tokio::test]
async fn reserved_or_bad_asn_is_400() {
    for asn in ["AS64512", "AS0", "ASX"] {
        let (status, _, body) = get(state(), &format!("/api/asn/{asn}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{asn}");
        assert_eq!(json(&body)["error"]["code"], "invalid_input");
    }
}

#[tokio::test]
async fn asn_counts_ipv4_addresses() {
    let (_, _, body) = get(state(), "/api/asn/AS1221", &[]).await;
    let v = json(&body);
    let total = v["ipv4_addresses"].as_u64().unwrap();
    assert!(total >= v["prefixes_v4"].as_u64().unwrap(), "{total}");
}
