// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Phase 3b utility tools (IP Calculator, Bulk, Whois, ASN, MAC).

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::components::charts::{Spark, SparkVariant};
use web::components::search::PendingInput;
use web::net::{self, NetError};
use web::pages::values::pending_for;

wasm_bindgen_test_configure!(run_in_browser);

async fn tick(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn host(style: &str) -> web_sys::HtmlElement {
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", style).unwrap();
    doc().body().unwrap().append_child(&el).unwrap();
    el
}

#[wasm_bindgen_test]
async fn post_json_reports_http_error() {
    let got = net::post_json::<serde_json::Value>("/no-such-api/bulk", "1.1.1.1").await;
    assert!(
        matches!(got, Err(NetError::Http { status, .. }) if status >= 400),
        "{got:?}"
    );
}

/// Sum of alpha over the canvas once it has drawn a frame.
async fn ink(samples: Vec<f64>) -> u64 {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:200px;height:46px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        view! { <Spark variant=SparkVariant::Mini samples=samples /> }
    });
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    for _ in 0..20 {
        if canvas.width() >= 200 {
            break;
        }
        tick(50).await;
    }
    tick(50).await;
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    let data = ctx.get_image_data(0.0, 0.0, w, h).unwrap().data();
    drop(handle);
    el.remove();
    data.iter().skip(3).step_by(4).map(|a| u64::from(*a)).sum()
}

#[wasm_bindgen_test]
async fn spark_mini_draws_samples() {
    assert!(
        ink(vec![0.2, 0.9, 0.4]).await > 0,
        "line drawn through samples"
    );
    assert_eq!(ink(Vec::new()).await, 0, "nothing to draw without samples");
}

#[wasm_bindgen_test]
fn pending_input_is_consumed_once() {
    let owner = Owner::new();
    owner.set();
    provide_context(PendingInput(RwSignal::new(Some((
        "MAC Lookup".to_string(),
        "02:00:00:00:00:01".to_string(),
    )))));
    assert_eq!(pending_for("Whois Search"), None, "other tools leave it");
    assert_eq!(
        pending_for("MAC Lookup").as_deref(),
        Some("02:00:00:00:00:01")
    );
    assert_eq!(pending_for("MAC Lookup"), None, "taken once");
}
