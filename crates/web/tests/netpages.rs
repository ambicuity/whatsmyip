// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-11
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
use web::pages::leak::{DNS_LEAK, LeakPage, LeakState, WEBRTC};
use web::pages::security::{INVISIBILITY, SecurityPage};
use web::pages::speed::{LATENCY, SPEED, SpeedPage};
use web::probe::speed::{self as speed_probe, Limits};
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
    // Beacons from earlier tests end within one gap; wait them out.
    for _ in 0..30 {
        if active_beacons() == 0 {
            break;
        }
        tick(100).await;
    }
    let before = active_beacons();
    assert_eq!(before, 0);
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

// ---- WebRTC Leak Test ----

const MDNS_LINE: &str = "candidate:1 1 udp 2122260223 2f1e3c4d-1a2b-4c3d.local 50000 typ host";
const LAN_LINE: &str = "candidate:3 1 tcp 1518280447 192.168.1.20 9 typ host tcptype active";

fn srflx(ip: &str) -> String {
    format!("candidate:2 1 udp 1677729535 {ip} 53412 typ srflx raddr 0.0.0.0 rport 0")
}

fn leak_state(lines: Vec<String>, supported: bool) -> LeakState {
    let s = LeakState::new();
    s.gathered.set(Some(Gathered {
        supported,
        candidates: lines,
        stun_rtt_ms: Some(23.6),
    }));
    s
}

fn leak_page(tool: &'static str, state: Option<LeakState>) -> impl FnOnce() -> AnyView {
    move || match state {
        Some(s) => view! { <LeakPage tool=tool.to_string() state=s /> }.into_any(),
        None => view! { <LeakPage tool=tool.to_string() /> }.into_any(),
    }
}

const LEAK_SAMPLES: [&str; 8] = [
    "192.168.1.45",
    "162.158.12.98",
    "fe80::4a2:b1ff:fe03:4512",
    "172.68.22.14",
    "0/100",
    "Cloudflare WARP Active",
    "0 Exposed Resolvers",
    "DNS Query RTT: 7ms",
];

#[wasm_bindgen_test]
async fn webrtc_rows_from_gathered_candidates() {
    let lines = vec![
        MDNS_LINE.to_string(),
        LAN_LINE.to_string(),
        srflx("81.2.69.142"),
    ];
    let (el, handle, results) = mount_with(leak_page(WEBRTC, Some(leak_state(lines, true))));
    tick(30).await;
    let t = text(&el);
    for want in [
        "WEBRTC & DNS LEAK TEST",
        "YOUR PUBLIC IDENTIFIER",
        "EXPOSED · LOCAL IP VISIBLE",
        "Local IP Exposed",
        "(1 local address visible)",
        "host / udp",
        "Hidden (mDNS)",
        "host / tcp",
        "TCP",
        "192.168.1.20",
        "Local Private LAN",
        "EXPOSED(Local IP)",
        "srflx / stun",
        "53412",
        "Public IP (Matches HTTP)",
        "(Matched)",
        "STUN RTT: 24ms",
        "DNS Query RTT: not available",
        "Re-run test",
    ] {
        assert!(t.contains(want), "{want:?} in {t}");
    }
    for s in LEAK_SAMPLES {
        assert!(!t.contains(s), "design sample {s:?}: {t}");
    }
    // A real LAN address in a host candidate is not "secure" or "no leak".
    for not in ["SECURE · 0 LEAKS", "No Leak Detected", "(Private IP)"] {
        assert!(!t.contains(not), "{not:?} in {t}");
    }
    let leak = results.leak.get_untracked().expect("written");
    assert_eq!(leak.webrtc_leak, Some(false));
    assert_eq!(leak.local_ip.as_deref(), Some("192.168.1.20"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn webrtc_secure_when_local_address_hidden_by_mdns() {
    let lines = vec![MDNS_LINE.to_string(), srflx("81.2.69.142")];
    let (el, handle, results) = mount_with(leak_page(WEBRTC, Some(leak_state(lines, true))));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("SECURE · 0 LEAKS DETECTED"), "{t}");
    assert!(
        t.contains("No Leak Detected") && t.contains("(Safe)"),
        "{t}"
    );
    assert!(!t.contains("EXPOSED"), "{t}");
    let leak = results.leak.get_untracked().expect("written");
    assert_eq!((leak.webrtc_leak, leak.local_ip), (Some(false), None));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn webrtc_leak_badge_when_public_differs() {
    let (el, handle, results) = mount_with(leak_page(
        WEBRTC,
        Some(leak_state(vec![srflx("81.2.69.200")], true)),
    ));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("LEAKING · 1 LEAK DETECTED"), "{t}");
    assert!(
        t.contains("Leak Detected") && t.contains("Public IP (Differs from HTTP)"),
        "{t}"
    );
    assert!(el.query_selector(".lk-pill.leak").unwrap().is_some());
    assert_eq!(
        results.leak.get_untracked().unwrap().webrtc_leak,
        Some(true)
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn webrtc_unsupported_reads_na() {
    let (el, handle, _) = mount_with(leak_page(WEBRTC, Some(leak_state(vec![], false))));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("Not Supported"), "{t}");
    assert!(t.contains("No candidates gathered"), "{t}");
    assert!(
        !t.contains("0 LEAKS DETECTED"),
        "no verdict without WebRTC: {t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn webrtc_scanning_while_running() {
    let s = LeakState::new();
    s.running.set(true);
    let (el, handle, _) = mount_with(leak_page(WEBRTC, Some(s)));
    tick(30).await;
    let t = text(&el);
    assert!(
        t.contains("SCANNING CANDIDATES…") && t.contains("Testing…"),
        "{t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_leak_card_highlighted_for_its_tool_without_design_samples() {
    let (el, handle, _) = mount_with(leak_page(DNS_LEAK, Some(leak_state(vec![], true))));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("DNS RESOLVER LIST & LEAK SCORE"), "{t}");
    for s in [
        "172.68.22.14",
        "DoH / TLS",
        "(0 Exposed Resolvers)",
        "0/100 (Safe)",
    ] {
        assert!(!t.contains(s), "design sample {s:?}: {t}");
    }
    for s in LEAK_SAMPLES {
        assert!(!t.contains(s), "design sample {s:?}: {t}");
    }
    assert!(
        el.query_selector("[data-part=dns].active")
            .unwrap()
            .is_some()
    );
    assert!(
        el.query_selector("[data-part=webrtc].active")
            .unwrap()
            .is_none()
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn webrtc_closes_on_unmount() {
    js_sys::Reflect::set(&window(), &"__closed".into(), &0.into()).unwrap();
    let orig = replace(
        "RTCPeerConnection",
        r#"class extends orig {
            set onicecandidate(f) {}
            get onicecandidate() { return null; }
            close() { window.__closed += 1; super.close(); }
        }"#,
    );
    let (el, handle, _) = mount_with(leak_page(WEBRTC, None));
    tick(100).await;
    drop(handle);
    tick(300).await;
    let closed = js_sys::Reflect::get(&window(), &"__closed".into())
        .unwrap()
        .as_f64();
    restore("RTCPeerConnection", orig);
    assert_eq!(closed, Some(1.0));
    el.remove();
}

// ---- Speed Test ----

/// Fake speed API (see netprobe.rs); every URL is logged in `window.__calls`.
const FAKE_API: &str = r#"(input, init) => {
    const url = typeof input === 'string' ? input : input.url;
    window.__calls = (window.__calls || []).concat([url]);
    const later = (r) => new Promise(ok => setTimeout(() => ok(r), 15));
    if (url.includes('/api/speed/down')) {
        const n = Number(new URL(url, location.href).searchParams.get('bytes'));
        return later(new Response(new Uint8Array(n)));
    }
    if (url.includes('/api/speed/up')) {
        return later(new Response(JSON.stringify({ received: init.body.byteLength })));
    }
    return later(new Response('{}'));
}"#;

fn calls() -> Vec<String> {
    js_sys::Array::from(&js_sys::Reflect::get(&window(), &"__calls".into()).unwrap())
        .iter()
        .filter_map(|c| c.as_string())
        .collect()
}

fn reset_calls() {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
}

fn quick_limits(direction_ms: f64) -> Limits {
    Limits {
        direction_ms,
        max_request: 400_000,
        budget: 1_000_000_000_000,
        start_chunk: 100_000,
        streams: 2,
        idle_pings: 3,
        loaded_ping_ms: 100,
    }
}

fn speed_page(tool: &'static str) -> impl FnOnce() -> AnyView {
    move || view! { <SpeedPage tool=tool.to_string() /> }.into_any()
}

fn click(el: &web_sys::HtmlElement, sel: &str) {
    let b: web_sys::HtmlElement = el.query_selector(sel).unwrap().unwrap().unchecked_into();
    b.click();
}

const SPEED_SAMPLES: [&str; 6] = [
    "942.6",
    "481.2",
    "SFO-Edge-01",
    "New York",
    "112 ms",
    "HTTP/3 / WS",
];

#[wasm_bindgen_test]
async fn speed_idle_shows_not_run_and_sends_nothing() {
    reset_calls();
    let orig = replace("fetch", FAKE_API);
    let (el, handle, _) = mount_with(speed_page(SPEED));
    tick(200).await;
    let t = text(&el);
    restore("fetch", orig);
    assert!(t.contains("SPEED TEST & GLOBAL LATENCY"), "{t}");
    assert!(t.contains("Not run yet") && t.contains("RUN TEST"), "{t}");
    assert!(
        calls().iter().all(|c| !c.contains("/api/speed/")),
        "{:?}",
        calls()
    );
    for s in SPEED_SAMPLES {
        assert!(!t.contains(s), "design sample {s:?}: {t}");
    }
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn speed_run_fills_page_and_results() {
    reset_calls();
    let orig = replace("fetch", FAKE_API);
    speed_probe::set_limits_for_tests(Some(quick_limits(300.0)));
    let (el, handle, results) = mount_with(speed_page(SPEED));
    tick(30).await;
    click(&el, ".sp-run");
    tick(50).await;
    assert!(text(&el).contains("TESTING…"), "{}", text(&el));
    for _ in 0..40 {
        if results.speed.get_untracked().is_some() {
            break;
        }
        tick(100).await;
    }
    tick(50).await;
    speed_probe::set_limits_for_tests(None);
    restore("fetch", orig);
    let r = results.speed.get_untracked().expect("written");
    assert!(r.down_mbps > 0.0 && r.up_mbps > 0.0);
    assert!(!r.samples.is_empty() && r.samples.iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(r.bufferbloat.is_some() && r.jitter_ms.is_some());
    let t = text(&el);
    assert!(t.contains("RETEST NOW") && t.contains(" Mbps"), "{t}");
    assert!(t.contains("Bufferbloat: Grade "), "{t}");
    let speed = el
        .query_selector("[data-part=speed]")
        .unwrap()
        .and_then(|p| p.text_content())
        .unwrap_or_default();
    assert!(!speed.contains("Not run yet"), "{speed}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn speed_429_shows_message() {
    let orig = replace(
        "fetch",
        r#"(input) => String(input).includes('/api/speed/')
            ? Promise.resolve(new Response(JSON.stringify({error:{code:'rate_limited',
                message:'Too many requests. Try again in 30 seconds.'}}), {status: 429}))
            : Promise.resolve(new Response('{}'))"#,
    );
    speed_probe::set_limits_for_tests(Some(quick_limits(300.0)));
    let (el, handle, results) = mount_with(speed_page(SPEED));
    tick(30).await;
    click(&el, ".sp-run");
    for _ in 0..30 {
        if text(&el).contains("Too many requests") {
            break;
        }
        tick(100).await;
    }
    speed_probe::set_limits_for_tests(None);
    restore("fetch", orig);
    let t = text(&el);
    assert!(
        t.contains("Too many requests. Try again in 30 seconds."),
        "{t}"
    );
    assert!(results.speed.get_untracked().is_none());
    drop(handle);
    el.remove();
}

fn run_disabled(el: &web_sys::HtmlElement) -> bool {
    el.query_selector(".sp-run")
        .ok()
        .flatten()
        .is_some_and(|b| b.has_attribute("disabled"))
}

#[wasm_bindgen_test]
async fn speed_429_keeps_last_result_and_waits_before_retest() {
    let orig = replace("fetch", FAKE_API);
    speed_probe::set_limits_for_tests(Some(quick_limits(300.0)));
    let (el, handle, results) = mount_with(speed_page(SPEED));
    tick(30).await;
    click(&el, ".sp-run");
    for _ in 0..40 {
        if results.speed.get_untracked().is_some() {
            break;
        }
        tick(100).await;
    }
    tick(50).await;
    let first = results.speed.get_untracked().expect("first run written");
    restore("fetch", orig);
    let orig = replace(
        "fetch",
        r#"(input) => String(input).includes('/api/speed/')
            ? Promise.resolve(new Response(JSON.stringify({error:{code:'rate_limited',
                message:'Too many requests. Try again in 1 seconds.'}}),
                {status: 429, headers: {'Retry-After': '1'}}))
            : Promise.resolve(new Response('{}'))"#,
    );
    click(&el, ".sp-run");
    for _ in 0..30 {
        if text(&el).contains("Too many requests") {
            break;
        }
        tick(50).await;
    }
    let t = text(&el);
    assert!(t.contains("Too many requests"), "{t}");
    assert!(t.contains(" Mbps"), "the last result stays on screen: {t}");
    assert_eq!(results.speed.get_untracked(), Some(first));
    assert!(run_disabled(&el), "no retest while the server says wait");
    tick(1300).await;
    assert!(!run_disabled(&el), "retest comes back after Retry-After");
    speed_probe::set_limits_for_tests(None);
    restore("fetch", orig);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn speed_stops_on_unmount() {
    reset_calls();
    let orig = replace("fetch", FAKE_API);
    speed_probe::set_limits_for_tests(Some(quick_limits(5000.0)));
    let (el, handle, _) = mount_with(speed_page(SPEED));
    tick(30).await;
    click(&el, ".sp-run");
    tick(300).await;
    drop(handle);
    el.remove();
    tick(400).await;
    let settled = calls().len();
    tick(600).await;
    speed_probe::set_limits_for_tests(None);
    restore("fetch", orig);
    assert_eq!(calls().len(), settled, "no requests after the page went");
    assert!(
        calls().iter().all(|c| !c.contains("/api/speed/up")),
        "upload never started"
    );
}

#[wasm_bindgen_test]
async fn latency_matrix_highlighted_for_its_tool() {
    // Opening the tool runs it: every region fails here, so nothing leaves the test.
    let orig = replace(
        "fetch",
        r#"function() { return Promise.reject(new TypeError("Failed to fetch")); }"#,
    );
    let (el, handle, _) = mount_with(speed_page(LATENCY));
    tick(30).await;
    let t = text(&el);
    assert!(
        t.contains("GLOBAL LATENCY MATRIX (AWS REGIONS, FROM YOUR BROWSER)"),
        "{t}"
    );
    assert!(!t.contains("CF ANYCAST"), "{t}");
    assert!(
        el.query_selector("[data-part=latency].active")
            .unwrap()
            .is_some()
    );
    assert!(
        el.query_selector("[data-part=speed].active")
            .unwrap()
            .is_none()
    );
    restore("fetch", orig);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn home_speed_updates_after_run() {
    reset_calls();
    let orig = replace("fetch", FAKE_API);
    speed_probe::set_limits_for_tests(Some(quick_limits(300.0)));
    let (el, handle, results) = mount_with(|| {
        web::router::provide_router();
        web::theme::provide_theme();
        provide_context(web::components::search::PendingInput(RwSignal::new(None)));
        view! { <SpeedPage tool=SPEED.to_string() /> <web::pages::home::Home /> }.into_any()
    });
    tick(30).await;
    let home = || {
        text(
            &el.query_selector(".home-speed")
                .unwrap()
                .unwrap()
                .unchecked_into(),
        )
    };
    assert!(home().contains("Down: not available"), "{}", home());
    click(&el, ".sp-run");
    for _ in 0..40 {
        if results.speed.get_untracked().is_some() {
            break;
        }
        tick(100).await;
    }
    tick(50).await;
    speed_probe::set_limits_for_tests(None);
    restore("fetch", orig);
    assert!(
        !home().contains("not available") && home().contains("Mbps"),
        "{}",
        home()
    );
    drop(handle);
    el.remove();
}

// ---- Final review fixes ----

#[wasm_bindgen_test]
async fn dns_leak_tool_sends_nothing_to_stun_until_asked() {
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
    let (el, handle, results) = mount_with(leak_page(DNS_LEAK, None));
    tick(150).await;
    assert_eq!(made(), Some(0.0), "DNS Leak Test alone gathers nothing");
    let t = text(&el);
    assert!(t.contains("Not run yet"), "{t}");
    assert!(!t.contains("SCANNING"), "{t}");
    assert!(results.leak.get_untracked().is_none());
    click(&el, ".lk-rerun");
    tick(150).await;
    assert_eq!(made(), Some(1.0), "the visitor's own click runs it");
    drop(handle);
    el.remove();
    restore("RTCPeerConnection", orig);
    stun::set_servers_for_tests(None);
}

#[wasm_bindgen_test]
async fn unchecked_public_candidate_is_not_called_secure() {
    // The visitor is IPv4 only over HTTP; an IPv6 srflx address cannot be compared.
    let (el, handle, results) = mount_with(leak_page(
        WEBRTC,
        Some(leak_state(vec![srflx("2a00:1450:4009:81a::200e")], true)),
    ));
    tick(30).await;
    let t = text(&el);
    assert!(!t.contains("SECURE · 0 LEAKS"), "{t}");
    assert!(t.contains("UNVERIFIED"), "{t}");
    assert!(
        results.leak.get_untracked().is_none(),
        "nothing claimed to Home or the report"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn connectivity_beacons_do_not_rewrite_results_each_time() {
    let state = measured_state();
    let (el, handle, results) = mount_with(connectivity(Some(state)));
    tick(30).await;
    let writes = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = writes.clone();
    Effect::new(move |_| {
        results.connectivity.track();
        count.set(count.get() + 1);
    });
    tick(10).await;
    let first = writes.get();
    for ms in [14.0, 15.0, 12.0, 18.0, 13.0, 16.0] {
        state.rtts.update(|r| r.push(Some(ms)));
        tick(5).await;
    }
    tick(30).await;
    assert_eq!(
        writes.get(),
        first,
        "six beacons within seconds: no new writes"
    );
    assert!(results.connectivity.get_untracked().is_some());
    drop(handle);
    el.remove();
}
