// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Phase 3d pages: Connectivity, WebRTC Leak Test and Speed Test.
//! State is set directly or measured against stubs; no request leaves the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::connectivity::{CONNECTIVITY, ConnState, ConnectivityPage, active_beacons};
use web::pages::security::{INVISIBILITY, SecurityPage};
use web::probe::stun::{self, Gathered};
use web::probe::timing::Timing;
use web::visitor::{Load, ResultsCtx, VisitorCtx, provide_results};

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

fn window() -> JsValue {
    web_sys::window().unwrap().into()
}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn replace(name: &str, js: &str) -> JsValue {
    let orig = js_sys::Reflect::get(&window(), &name.into()).unwrap();
    let make = js_sys::Function::new_with_args("orig", &format!("return ({js});"));
    let new = make.call1(&JsValue::NULL, &orig).unwrap();
    js_sys::Reflect::set(&window(), &name.into(), &new).unwrap();
    orig
}

fn restore(name: &str, orig: JsValue) {
    js_sys::Reflect::set(&window(), &name.into(), &orig).unwrap();
}

fn london_visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo {
            asn_number: Some(64512),
            org: Some("Example Net".into()),
            city: Some("London".into()),
            country: Some("United Kingdom".into()),
            lat: Some(51.5),
            lng: Some(-0.12),
            ..IpInfo::new("81.2.69.142".into())
        })),
        latency_ms: RwSignal::new(None),
    }
}

/// Mounts `page` with a visitor and results; returns host, handle and the results.
fn mount_with(
    page: impl FnOnce() -> AnyView + 'static,
) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px;position:relative")
        .unwrap();
    doc().body().unwrap().append_child(&el).unwrap();
    let out = std::rc::Rc::new(std::cell::Cell::new(None));
    let sink = out.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(london_visitor());
        sink.set(Some(provide_results()));
        page()
    });
    (el, handle, out.get().unwrap())
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

const DESIGN_SAMPLES: [&str; 10] = [
    "203.0.113.142",
    "2606:4700:4700::1111",
    "Cloudflare Anycast",
    "Advertised",
    "99.9%",
    "/64",
    "4.1ms",
    "San Francisco",
    "Peering",
    "AS13335",
];

fn assert_no_samples(t: &str) {
    for s in DESIGN_SAMPLES {
        assert!(!t.contains(s), "design sample {s:?} shown: {t}");
    }
}

// ---- Connectivity ----

fn measured_state() -> ConnState {
    let s = ConnState::new();
    s.rtts.set(vec![Some(12.0), Some(14.0)]);
    s.timing.set(Timing {
        handshake_ms: Some(8.0),
        dns_ms: None,
        protocol: Some("h2".into()),
    });
    s.stun.set(Some(Gathered {
        supported: true,
        candidates: vec!["candidate:1 1 udp 1 81.2.69.142 5000 typ srflx".into()],
        stun_rtt_ms: Some(20.0),
    }));
    s
}

fn connectivity(state: Option<ConnState>) -> impl FnOnce() -> AnyView {
    move || match state {
        Some(s) => view! { <ConnectivityPage tool=CONNECTIVITY.to_string() state=s /> }.into_any(),
        None => view! { <ConnectivityPage tool=CONNECTIVITY.to_string() /> }.into_any(),
    }
}

#[wasm_bindgen_test]
async fn connectivity_shows_measured_values_no_samples() {
    let (el, handle, _) = mount_with(connectivity(Some(measured_state())));
    tick(30).await;
    let t = text(&el);
    for want in [
        "IP INFOS & CONNECTIVITY",
        "IP: IPv4 ONLY",
        "81.2.69.142",
        "ISP: Example Net (AS64512) · Latency: 13ms",
        "AS64512 · Example Net",
        "BGP Status: not available",
        "Geo: London, United Kingdom (51.5000° N, 0.1200° W)",
        "CONNECTED · 100%",
        "Handshake: 8.0ms",
        "Protocol: HTTP/2",
        "UDP (STUN): Active",
        "QUIC Transport: Not used",
        "Ping Jitter (HTTP): 2.0ms",
        "Request Loss: 0.0%",
        "Ping beacon: Active (13ms)",
        "DNS Resolution: not available",
        "Reachability: 2/2 endpoints",
        "CLI QUICK ACCESS",
    ] {
        assert!(t.contains(want), "{want:?} in {t}");
    }
    let port = web_sys::window().unwrap().location().port().unwrap();
    assert!(t.contains(&format!("Port {port}: Open")), "{t}");
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn connectivity_ipv6_not_detected_when_absent() {
    let (el, handle, _) = mount_with(connectivity(Some(measured_state())));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("not detected"), "{t}");
    assert!(
        t.contains("Subnet: not available · DNS: not available"),
        "{t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn connectivity_before_measuring_says_so() {
    let (el, handle, _) = mount_with(connectivity(Some(ConnState::new())));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("IP: CHECKING…"), "{t}");
    assert!(t.contains("CHECKING…"));
    assert!(t.contains("UDP (STUN): Checking…"), "{t}");
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn connectivity_writes_results() {
    let (el, handle, results) = mount_with(connectivity(Some(measured_state())));
    tick(30).await;
    let r = results.connectivity.get_untracked().expect("written");
    assert_eq!(r.v4.as_deref(), Some("81.2.69.142"));
    assert_eq!(r.udp, Some(true));
    assert_eq!(r.reachable, (2, 2));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn connectivity_beacon_stops_on_unmount() {
    stun::set_servers_for_tests(Some(vec![]));
    let before = active_beacons();
    let (el, handle, _) = mount_with(connectivity(None));
    tick(50).await;
    assert_eq!(active_beacons(), before + 1);
    drop(handle);
    tick(2700).await;
    assert_eq!(active_beacons(), before);
    stun::set_servers_for_tests(None);
    el.remove();
}

#[wasm_bindgen_test]
async fn stun_runs_only_when_connectivity_opens() {
    stun::set_servers_for_tests(Some(vec![]));
    js_sys::Reflect::set(&window(), &"__made".into(), &0.into()).unwrap();
    let orig = replace(
        "RTCPeerConnection",
        "class extends orig { constructor(c) { super(c); window.__made += 1; } }",
    );
    let made = || {
        js_sys::Reflect::get(&window(), &"__made".into())
            .unwrap()
            .as_f64()
    };
    let (el, handle, _) =
        mount_with(|| view! { <SecurityPage tool=INVISIBILITY.to_string() /> }.into_any());
    tick(100).await;
    assert_eq!(made(), Some(0.0), "another tool sends nothing to STUN");
    drop(handle);
    el.remove();
    let (el, handle, _) = mount_with(connectivity(None));
    tick(100).await;
    assert_eq!(made(), Some(1.0));
    drop(handle);
    el.remove();
    restore("RTCPeerConnection", orig);
    stun::set_servers_for_tests(None);
}
