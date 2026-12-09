// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3c: probes, Browser Information, Ad & Tracker Blocking, Security.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::privacy::Reading;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::probe::{fingerprint, gpu, navigator, timing};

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
fn canvas_probe_reads_stable_in_headless_chrome() {
    let (reading, label) = fingerprint::canvas();
    assert_eq!((reading, label), (Reading::Exposed, "Stable"));
}

#[wasm_bindgen_test]
async fn audio_probe_returns_a_reading() {
    let (reading, label) = fingerprint::audio().await;
    assert!(
        matches!(reading, Reading::Exposed | Reading::Unmeasured),
        "{reading:?}"
    );
    assert!(!label.is_empty());
}

#[wasm_bindgen_test]
fn navigator_facts_have_ua_and_languages() {
    let nav = navigator::read();
    let ua = web_sys::window().unwrap().navigator().user_agent().unwrap();
    assert_eq!(nav.ua, ua);
    assert!(!nav.languages.is_empty());
    assert!(nav.storage);
    assert!(!nav.https, "test server is plain http");
    let g = navigator::geometry();
    assert!(g.vw > 0 && g.sw > 0 && g.dpr > 0.0);
}

#[wasm_bindgen_test]
fn webgl_and_protocol_never_panic() {
    if let Some(gl) = gpu::webgl() {
        assert!(gl.max_texture > 0);
        assert!(gl.version.starts_with("WebGL"));
    }
    if let Some(p) = timing::next_hop() {
        assert!(!p.is_empty());
    }
}

#[wasm_bindgen_test]
async fn fps_stops_after_unmount() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("");
    let fps = RwSignal::new(None::<u32>);
    let handle = leptos::mount::mount_to(el.clone(), move || {
        let f = gpu::use_fps();
        Effect::new(move |_| fps.try_set(f.get()));
    });
    assert_eq!(gpu::active_fps_loops(), 1);
    tick(1200).await;
    assert!(fps.get_untracked().is_some_and(|n| n > 0));
    drop(handle);
    tick(100).await;
    assert_eq!(gpu::active_fps_loops(), 0);
    el.remove();
}

// ---- Service Status & Browser Information ----

use shared::api::{HeaderEcho, IpInfo};
use web::pages::browser::{
    BROWSER, BrowserPage, HeadersCard, HeadersState, Health, HealthBuilds, ServiceCard,
    ServiceState, TlsCard, active_polls,
};
use web::pages::research::Query;
use web::visitor::{Load, VisitorCtx, provide_results};

/// Design sample values that must never be shown as ours.
const SAMPLES: [&str; 10] = [
    "203.0.113.142",
    "99.998%",
    "18.4 MB",
    "SFO-Edge",
    "TLS_AES_256_GCM_SHA384",
    "t13d1516h2",
    "771,4865",
    "14,820",
    "<0.12ms",
    "2606:4700:4700::1111",
];

fn london_visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo::new("81.2.69.142".into()))),
        latency_ms: RwSignal::new(None),
    }
}

fn mount_with(page: impl FnOnce() -> AnyView + 'static) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(london_visitor());
        provide_results();
        page()
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn assert_no_samples(t: &str) {
    for s in SAMPLES {
        assert!(!t.contains(s), "design sample {s} shown");
    }
}

#[wasm_bindgen_test]
async fn browser_page_shows_real_ua_and_no_samples() {
    let (el, handle) = mount_with(|| view! { <BrowserPage tool=BROWSER.to_string() /> }.into_any());
    tick(50).await;
    let t = text(&el);
    let ua = web_sys::window().unwrap().navigator().user_agent().unwrap();
    assert!(t.contains(&ua), "UA shown");
    assert!(t.contains("81.2.69.142"));
    assert!(t.contains("SERVICE STATUS & BROWSER INFORMATION"));
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn service_card_unreachable_shows_retry() {
    let state = ServiceState::new();
    state.health.set(Query::Failed {
        status: Some(502),
        message: "Bad gateway".into(),
    });
    let (el, handle) =
        mount_with(move || view! { <ServiceCard state=state active=false /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("UNREACHABLE"), "{t}");
    assert!(el.query_selector("button.br-retry").unwrap().is_some());
    assert!(!t.contains("OPERATIONAL"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn service_card_operational_with_measured_latency() {
    let state = ServiceState::new();
    state.health.set(Query::Done(Health {
        geoip: HealthBuilds {
            city: Some("2026-12-01".into()),
        },
    }));
    state.samples.set(vec![4.0, 4.4]);
    let (el, handle) =
        mount_with(move || view! { <ServiceCard state=state active=true /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("OPERATIONAL") && t.contains("4.2ms"), "{t}");
    assert!(t.contains("Synced (Updated 2026-12-01)"));
    assert!(
        t.contains("not available"),
        "throughput and memory have no source yet"
    );
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn headers_card_lists_echo() {
    let state = HeadersState::new();
    state.query.set(Query::Done(HeaderEcho {
        headers: vec![
            ("user-agent".into(), "TestAgent/1.0".into()),
            ("accept-language".into(), "en-GB".into()),
        ],
    }));
    let (el, handle) = mount_with(move || view! { <HeadersCard state=state /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("User-Agent: TestAgent/1.0"), "{t}");
    assert!(t.contains("Accept-Language: en-GB"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn tls_fields_not_available() {
    let (el, handle) =
        mount_with(|| view! { <TlsCard next_hop=Some("h2".to_string()) /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert_eq!(t.matches("not available").count(), 3, "{t}");
    assert!(!t.contains("Verified"));
    assert!(t.contains("HTTP/2") && t.contains("h2"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn health_polling_stops_on_unmount() {
    let before = active_polls();
    let (el, handle) = mount_with(|| view! { <BrowserPage tool=BROWSER.to_string() /> }.into_any());
    tick(20).await;
    assert_eq!(active_polls(), before + 1);
    drop(handle);
    tick(20).await;
    assert_eq!(active_polls(), before);
    el.remove();
}
