// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3: API client, live pages and canvas components.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use wasm_bindgen_test::*;
use web::net::{self, NetError};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn net_error_texts() {
    assert_eq!(
        NetError::Offline.user_text(),
        "Can't reach the server. Check your connection."
    );
    let limited = NetError::Http {
        status: 429,
        message: "Too many requests. Retry in 20 s.".into(),
    };
    assert_eq!(limited.user_text(), "Too many requests. Retry in 20 s.");
    let bare = NetError::Http {
        status: 502,
        message: String::new(),
    };
    assert_eq!(bare.user_text(), "The server answered with status 502.");
    assert_eq!(
        NetError::Decode.user_text(),
        "The server sent an unexpected answer."
    );
}

#[wasm_bindgen_test]
async fn get_json_reports_http_status_without_an_api() {
    // The test runner's server has no API, so this is a real 404 from a real fetch.
    let got = net::get_json::<serde_json::Value>("/api/does-not-exist").await;
    assert!(
        matches!(got, Err(NetError::Http { status: 404, .. })),
        "{got:?}"
    );
}

#[wasm_bindgen_test]
async fn timed_get_measures_a_real_request() {
    let ms = net::timed_get("/").await;
    assert!(matches!(ms, Ok(t) if t >= 0.0), "{ms:?}");
}
