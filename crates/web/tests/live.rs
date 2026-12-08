// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3: API client, live pages and canvas components.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::components::charts::{ArcViz, FlatMap, Spark, SparkVariant};
use web::components::globe::{Globe, GlobeVariant};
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

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// A host element of the given CSS size, attached to the body.
fn host(style: &str) -> web_sys::HtmlElement {
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", style).unwrap();
    doc().body().unwrap().append_child(&el).unwrap();
    el
}

fn globe_view(variant: GlobeVariant) -> impl IntoView {
    view! {
        <Globe
            variant=variant
            rotate=true
            satellite=false
            ping=true
            arcs=true
            origin=Some((51.5, -0.12))
            targets=vec![(40.71, -74.0)]
        />
    }
}

#[wasm_bindgen_test]
async fn globe_mounts_canvas_with_label() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:400px;height:300px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), || globe_view(GlobeVariant::Hero));
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert_eq!(canvas.get_attribute("role").as_deref(), Some("img"));
    assert_eq!(canvas.get_attribute("aria-label").as_deref(), Some("Globe"));
    first_frame(&canvas, 400).await;
    assert!(
        canvas.width() >= 400,
        "canvas sized from its box: {}",
        canvas.width()
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn globe_survives_zero_size_and_unmount() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:0;height:0");
    let handle = leptos::mount::mount_to(el.clone(), || globe_view(GlobeVariant::Panel));
    tick(80).await;
    drop(handle);
    tick(80).await;
    assert!(el.query_selector("canvas").unwrap().is_none());
    el.remove();
}

/// Waits for the first animation frame to size `canvas`; a busy test browser can be
/// late, so this polls for up to ~1 s.
async fn first_frame(canvas: &web_sys::HtmlCanvasElement, width: u32) {
    for _ in 0..20 {
        if canvas.width() >= width {
            return;
        }
        tick(50).await;
    }
}

async fn mounted_canvas(view: impl FnOnce() -> AnyView + 'static) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:320px;height:120px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), view);
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    first_frame(&canvas, 320).await;
    assert!(
        canvas.width() >= 320,
        "drawn at its box size: {}",
        canvas.width()
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn spark_empty_draws_without_series() {
    mounted_canvas(|| {
        view! { <Spark variant=SparkVariant::Line samples={Vec::<f64>::new()} /> }.into_any()
    })
    .await;
    mounted_canvas(|| {
        view! { <Spark variant=SparkVariant::Area samples={vec![0.1, 0.5, 0.3]} /> }.into_any()
    })
    .await;
}

#[wasm_bindgen_test]
async fn flatmap_and_arcviz_mount() {
    mounted_canvas(|| view! { <FlatMap route={Vec::<(f64, f64)>::new()} /> }.into_any()).await;
    mounted_canvas(|| view! { <FlatMap route={vec![(51.5, -0.1), (40.7, -74.0)]} /> }.into_any())
        .await;
    mounted_canvas(|| {
        view! { <ArcViz edges={Vec::<(String, f64)>::new()} origin_label="LON" /> }.into_any()
    })
    .await;
    mounted_canvas(|| {
        view! { <ArcViz edges={vec![("FRA".to_string(), 21.0)]} origin_label="LON" /> }.into_any()
    })
    .await;
}
