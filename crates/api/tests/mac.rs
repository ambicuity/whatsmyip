// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/mac/{mac}` over a sample of the IEEE registry.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::oui::OuiTable;
use axum::http::StatusCode;
use common::{get, json};
use std::sync::Arc;

fn st() -> State {
    State {
        oui: Arc::new(OuiTable::load("tests/data/oui-sample.csv".as_ref()).unwrap()),
        ..common::state()
    }
}

#[tokio::test]
async fn mac_shape() {
    let (status, _, body) = get(st(), "/api/mac/00:1a:2b:3c:4d:5e", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["mac"], "00:1A:2B:3C:4D:5E");
    assert_eq!(v["prefix"], "00:1A:2B");
    assert_eq!(v["vendor"], "Ayecom Technology Co., Ltd.");
}

#[tokio::test]
async fn all_mac_spellings_agree() {
    for m in [
        "00-00-0C-12-34-56",
        "0000.0c12.3456",
        "00000C123456",
        "00:00:0C",
    ] {
        let (status, _, body) = get(st(), &format!("/api/mac/{m}"), &[]).await;
        assert_eq!(status, StatusCode::OK, "{m}");
        assert_eq!(json(&body)["vendor"], "Cisco Systems, Inc", "{m}");
    }
}

#[tokio::test]
async fn quoted_org_names_parse() {
    let (_, _, body) = get(st(), "/api/mac/38:8A:21:00:00:01", &[]).await;
    assert_eq!(json(&body)["vendor"], "UAB \"Teltonika Telematics\"");
}

#[tokio::test]
async fn unknown_prefix_404() {
    let (status, _, body) = get(st(), "/api/mac/00:00:01:00:00:01", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json(&body)["error"]["code"], "not_found");
}

#[tokio::test]
async fn randomised_mac_404_explains() {
    let (status, _, body) = get(st(), "/api/mac/DA:A1:19:00:00:01", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        json(&body)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Locally administered")
    );
}

#[tokio::test]
async fn bad_mac_is_400() {
    let (status, _, body) = get(st(), "/api/mac/not-a-mac", &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json(&body)["error"]["code"], "invalid_input");
}

#[test]
fn missing_file_is_an_error_and_empty_knows_nothing() {
    assert!(OuiTable::load("tests/data/nope.csv".as_ref()).is_err());
    assert!(OuiTable::empty().vendor([0, 0, 0x0c, 0, 0, 0]).is_none());
    assert_eq!(
        OuiTable::load("tests/data/oui-sample.csv".as_ref())
            .unwrap()
            .len(),
        6
    );
}

#[tokio::test]
async fn mac_includes_vendor_address() {
    let (_, _, body) = get(st(), "/api/mac/00:00:0c:12:34:56", &[]).await;
    assert_eq!(
        json(&body)["address"],
        "170 WEST TASMAN DRIVE SAN JOSE CA US 95134-1706"
    );
}
