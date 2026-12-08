// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3: API client, live pages and canvas components.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen_test::*;
use web::net::{self, NetError};
use web::visitor::{self, Load};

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

async fn tick(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

fn setup() -> Owner {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let owner = Owner::new();
    owner.set();
    owner
}

#[wasm_bindgen_test]
fn timezone_label_formats_offset_and_abbrev() {
    let label = visitor::timezone_label("America/Los_Angeles").unwrap();
    assert!(label.starts_with("UTC-") && label.contains('('), "{label}");
    let utc = visitor::timezone_label("Etc/UTC").unwrap();
    assert!(utc.starts_with("UTC+0"), "{utc}");
}

#[wasm_bindgen_test]
fn timezone_label_none_for_bad_zone() {
    assert_eq!(visitor::timezone_label("Not/AZone"), None);
    assert_eq!(visitor::timezone_label(""), None);
}

#[wasm_bindgen_test]
async fn visitor_load_fails_cleanly_without_api() {
    let _owner = setup();
    let ctx = visitor::provide_visitor();
    assert!(matches!(ctx.info.get_untracked(), Load::Loading));
    for _ in 0..50 {
        if !matches!(ctx.info.get_untracked(), Load::Loading) {
            break;
        }
        tick(20).await;
    }
    assert!(
        matches!(ctx.info.get_untracked(), Load::Failed(_)),
        "{:?}",
        ctx.info.get_untracked()
    );
    let results = visitor::provide_results();
    assert!(results.speed.get_untracked().is_none() && results.leak.get_untracked().is_none());
}
