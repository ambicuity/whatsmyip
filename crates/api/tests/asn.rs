// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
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

/// RIPEstat as the API sees it: AS1221 announces 1,900 IPv4 and 30 IPv6 prefixes.
struct FakeRipe;

impl api::ripe::Announced for FakeRipe {
    fn fetch<'a>(&'a self, asn: u32) -> api::dns::BoxFut<'a, Option<api::ripe::Counts>> {
        Box::pin(async move { (asn == 1221).then_some((1900, 30)) })
    }
}

#[tokio::test]
async fn announced_prefixes_come_from_ripestat() {
    let st = api::State {
        ripe: std::sync::Arc::new(api::ripe::Ripe::new(std::sync::Arc::new(FakeRipe))),
        ..state()
    };
    let (status, _, body) = get(st, "/api/asn/AS1221", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(
        (v["announced_v4"].as_u64(), v["announced_v6"].as_u64()),
        (Some(1900), Some(30))
    );
    assert!(
        v["prefixes_v4"].as_u64().unwrap() > 0,
        "GeoLite2 blocks are still there"
    );
}

#[tokio::test]
async fn without_ripestat_the_counts_are_null_not_zero() {
    let (status, _, body) = get(state(), "/api/asn/AS1221", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert!(
        v["announced_v4"].is_null() && v["announced_v6"].is_null(),
        "{body}"
    );
}
