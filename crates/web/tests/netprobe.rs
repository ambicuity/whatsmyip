// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3d probes: round trips, STUN gathering and the speed runner.
//! The network is a stubbed `window.fetch` and a wrapped `RTCPeerConnection`, so nothing
//! leaves the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;
use web::probe::speed::{self, Limits, Phase};
use web::probe::{routing, rtt, stun, timing};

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

/// Replaces `window[name]` with the value `js` evaluates to (it may read `orig`); returns
/// the original for `restore`.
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

fn global(name: &str) -> JsValue {
    js_sys::Reflect::get(&window(), &name.into()).unwrap()
}

/// A fake speed API: downloads answer `bytes` zero bytes after 15 ms, uploads echo the
/// length, health answers `{}`. Every URL is logged in `window.__calls`, and the bytes
/// asked for in `window.__asked`.
const FAKE_API: &str = r#"(input, init) => {
    const url = typeof input === 'string' ? input : input.url;
    window.__calls = (window.__calls || []).concat([url]);
    const later = (r) => new Promise(ok => setTimeout(() => ok(r), 15));
    if (url.includes('/api/speed/down')) {
        const n = Number(new URL(url, location.href).searchParams.get('bytes'));
        window.__asked = (window.__asked || 0) + n;
        return later(new Response(new Uint8Array(n)));
    }
    if (url.includes('/api/speed/up')) {
        const n = init && init.body ? init.body.byteLength : 0;
        window.__asked = (window.__asked || 0) + n;
        return later(new Response(JSON.stringify({ received: n })));
    }
    return later(new Response('{}'));
}"#;

fn reset_log() {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
    js_sys::Reflect::set(&window(), &"__asked".into(), &0.into()).unwrap();
}

fn small_limits() -> Limits {
    Limits {
        direction_ms: 400.0,
        max_request: 400_000,
        budget: 4_000_000,
        start_chunk: 100_000,
        streams: 2,
        idle_pings: 3,
        loaded_ping_ms: 100,
    }
}

// ---- round trips and page timing ----

#[wasm_bindgen_test]
async fn ping_series_counts_answers_and_failures() {
    let orig = replace(
        "fetch",
        r#"(input) => String(input).includes('fail') ? Promise.reject(new TypeError('x'))
            : new Promise(ok => setTimeout(() => ok(new Response('{}')), 10))"#,
    );
    let ok = rtt::series("/api/health", 3, 0).await;
    let bad = rtt::series("/fail", 2, 0).await;
    restore("fetch", orig);
    assert_eq!(ok.len(), 3);
    assert!(ok.iter().all(|r| r.is_some_and(|ms| ms >= 5.0)), "{ok:?}");
    assert_eq!(bad, vec![None, None]);
}

#[wasm_bindgen_test]
fn protocol_skips_entries_that_hide_it() {
    let orig = replace(
        "performance",
        r#"({ getEntriesByType: () => [
            { name: 'https://h/api/speed/down?bytes=1', nextHopProtocol: 'h2' },
            { name: 'https://h/api/speed/up', nextHopProtocol: '' },
        ] })"#,
    );
    let got = timing::protocol_of("/api/speed/");
    restore("performance", orig);
    assert_eq!(got.as_deref(), Some("h2"));
}

#[wasm_bindgen_test]
fn page_load_timing_never_panics() {
    let t = timing::page_load();
    for v in [t.handshake_ms, t.dns_ms].into_iter().flatten() {
        assert!(v.is_finite() && v > 0.0);
    }
}

// ---- STUN ----

/// Wraps RTCPeerConnection so the test can count `close()` calls and see the config.
const COUNT_CLOSE: &str = r#"class extends orig {
    constructor(cfg) { super(cfg); window.__iceServers = JSON.stringify(cfg.iceServers); }
    close() { window.__closed = (window.__closed || 0) + 1; super.close(); }
}"#;

/// A peer whose offer takes 300 ms to make, and whose STUN answer comes 20 ms after
/// `setLocalDescription`.
const SLOW_OFFER: &str = r#"class {
    createDataChannel() {}
    createOffer() { return new Promise(ok => setTimeout(() => ok({ type: 'offer', sdp: '' }), 300)); }
    setLocalDescription() {
        setTimeout(() => {
            this.onicecandidate && this.onicecandidate({ candidate: {
                candidate: 'candidate:1 1 udp 1 203.0.113.9 5000 typ srflx raddr 0.0.0.0 rport 0' } });
            this.onicecandidate && this.onicecandidate({ candidate: null });
        }, 20);
        return Promise.resolve();
    }
    close() {}
}"#;

#[wasm_bindgen_test]
async fn stun_rtt_counts_from_set_local_description() {
    let orig = replace("RTCPeerConnection", SLOW_OFFER);
    let alive = Arc::new(AtomicBool::new(true));
    let got = stun::gather(3000.0, &alive).await;
    restore("RTCPeerConnection", orig);
    let rtt = got.stun_rtt_ms.expect("srflx seen");
    assert!(rtt < 200.0, "offer time must not count as STUN time: {rtt}");
}

#[wasm_bindgen_test]
async fn stun_without_servers_returns_host_candidates_and_closes() {
    js_sys::Reflect::set(&window(), &"__closed".into(), &0.into()).unwrap();
    let orig = replace("RTCPeerConnection", COUNT_CLOSE);
    stun::set_servers_for_tests(Some(vec![]));
    let alive = Arc::new(AtomicBool::new(true));
    let got = stun::gather(3000.0, &alive).await;
    stun::set_servers_for_tests(None);
    restore("RTCPeerConnection", orig);
    assert!(got.supported);
    assert_eq!(global("__iceServers").as_string().as_deref(), Some("[]"));
    assert!(
        got.candidates.iter().all(|c| c.contains("typ host")),
        "{:?}",
        got.candidates
    );
    assert_eq!(got.stun_rtt_ms, None, "no STUN server, no STUN timing");
    assert_eq!(global("__closed").as_f64(), Some(1.0));
}

#[wasm_bindgen_test]
async fn stun_uses_only_cloudflare_by_default() {
    assert_eq!(
        stun::servers(),
        vec!["stun:stun.cloudflare.com:3478".to_string()]
    );
}

#[wasm_bindgen_test]
async fn stun_missing_rtcpeerconnection_is_unsupported() {
    let orig = replace("RTCPeerConnection", "undefined");
    let alive = Arc::new(AtomicBool::new(true));
    let got = stun::gather(1000.0, &alive).await;
    restore("RTCPeerConnection", orig);
    assert!(!got.supported);
    assert!(got.candidates.is_empty());
}

#[wasm_bindgen_test]
async fn stun_stops_and_closes_when_page_goes() {
    js_sys::Reflect::set(&window(), &"__closed".into(), &0.into()).unwrap();
    // A connection whose gathering never finishes.
    let orig = replace(
        "RTCPeerConnection",
        r#"class extends orig {
            constructor(cfg) { super(cfg); }
            get onicecandidate() { return null; }
            set onicecandidate(f) {}
            close() { window.__closed = (window.__closed || 0) + 1; super.close(); }
        }"#,
    );
    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();
    wasm_bindgen_futures::spawn_local(async move {
        tick(150).await;
        flag.store(false, Ordering::Relaxed);
    });
    let start = js_sys::Date::now();
    let got = stun::gather(10_000.0, &alive).await;
    let took = js_sys::Date::now() - start;
    restore("RTCPeerConnection", orig);
    assert!(took < 2000.0, "stopped early, took {took} ms");
    assert!(got.candidates.is_empty());
    assert_eq!(global("__closed").as_f64(), Some(1.0));
}

// ---- speed ----

#[wasm_bindgen_test]
async fn speed_runs_both_directions_against_stub() {
    reset_log();
    let orig = replace("fetch", FAKE_API);
    speed::set_limits_for_tests(Some(small_limits()));
    let alive = Arc::new(AtomicBool::new(true));
    let phases = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = phases.clone();
    let run = speed::run("", &alive, move |p| seen.borrow_mut().push(p.phase)).await;
    speed::set_limits_for_tests(None);
    restore("fetch", orig);
    assert_eq!(run.error, None);
    assert!(run.down_mbps.is_some_and(|m| m > 0.0), "{run:?}");
    assert!(run.up_mbps.is_some_and(|m| m > 0.0), "{run:?}");
    assert_eq!(run.idle.loss_pct, Some(0.0));
    assert!(run.idle.median.is_some());
    assert!(!run.down_samples.is_empty() && !run.up_samples.is_empty());
    let p = phases.borrow();
    for want in [Phase::Ping, Phase::Download, Phase::Upload] {
        assert!(p.contains(&want), "{p:?}");
    }
    let calls: Vec<String> = js_sys::Array::from(&global("__calls"))
        .iter()
        .map(|c| c.as_string().unwrap())
        .collect();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("/api/speed/down?bytes="))
    );
    assert!(calls.iter().any(|c| c == "/api/speed/up"));
    assert!(
        calls.iter().all(|c| c.starts_with("/api/")),
        "same origin: {calls:?}"
    );
}

#[wasm_bindgen_test]
async fn speed_never_asks_past_the_budget() {
    reset_log();
    let orig = replace("fetch", FAKE_API);
    let limits = Limits {
        budget: 700_000,
        direction_ms: 2000.0,
        ..small_limits()
    };
    speed::set_limits_for_tests(Some(limits));
    let alive = Arc::new(AtomicBool::new(true));
    let run = speed::run("", &alive, |_| {}).await;
    speed::set_limits_for_tests(None);
    restore("fetch", orig);
    let asked = global("__asked").as_f64().unwrap();
    assert!(asked <= 700_000.0, "asked for {asked}");
    assert_eq!(run.bytes as f64, asked);
}

#[wasm_bindgen_test]
async fn speed_429_ends_the_test_with_the_api_message() {
    reset_log();
    let orig = replace(
        "fetch",
        r#"(input) => String(input).includes('/api/speed/')
            ? Promise.resolve(new Response(JSON.stringify({error:{code:'rate_limited',
                message:'Too many requests. Try again in 30 seconds.'}}), {status: 429}))
            : Promise.resolve(new Response('{}'))"#,
    );
    speed::set_limits_for_tests(Some(small_limits()));
    let alive = Arc::new(AtomicBool::new(true));
    let run = speed::run("", &alive, |_| {}).await;
    speed::set_limits_for_tests(None);
    restore("fetch", orig);
    assert_eq!(
        run.error.as_deref(),
        Some("Too many requests. Try again in 30 seconds.")
    );
    assert_eq!((run.down_mbps, run.up_mbps), (None, None));
}

#[wasm_bindgen_test]
async fn speed_stops_when_page_goes() {
    reset_log();
    let orig = replace("fetch", FAKE_API);
    // A budget the download cannot spend in time, so only the stop can end it.
    speed::set_limits_for_tests(Some(Limits {
        direction_ms: 5000.0,
        budget: 1_000_000_000_000,
        ..small_limits()
    }));
    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();
    wasm_bindgen_futures::spawn_local(async move {
        tick(300).await;
        flag.store(false, Ordering::Relaxed);
    });
    let start = js_sys::Date::now();
    let run = speed::run("", &alive, |_| {}).await;
    let took = js_sys::Date::now() - start;
    speed::set_limits_for_tests(None);
    restore("fetch", orig);
    assert!(took < 1500.0, "took {took} ms");
    assert_eq!(run.up_mbps, None, "upload never started");
}

#[wasm_bindgen_test]
fn production_limits_match_the_server() {
    let l = Limits::default();
    assert_eq!((l.max_request, l.budget), (25_000_000, 200_000_000));
    assert_eq!(l.direction_ms, 8000.0);
}

/// A 1.6 Mbps link shared by four streams: each request takes as long as its share allows.
const SLOW_LINK: &str = r#"(input, init) => {
    const url = typeof input === 'string' ? input : input.url;
    const perStreamBps = 1.6e6 / 4;
    const after = (bytes, r) => new Promise((ok, no) => {
        const t = setTimeout(() => ok(r), bytes * 8 / perStreamBps * 1000);
        init && init.signal && init.signal.addEventListener('abort', () => { clearTimeout(t); no(new DOMException('aborted', 'AbortError')); });
    });
    if (url.includes('/api/speed/down')) {
        const n = Number(new URL(url, location.href).searchParams.get('bytes'));
        return after(n, new Response(new Uint8Array(n)));
    }
    if (url.includes('/api/speed/up')) {
        const n = init.body.byteLength;
        return after(n, new Response(JSON.stringify({ received: n })));
    }
    return new Promise(ok => setTimeout(() => ok(new Response('{}')), 15));
}"#;

#[wasm_bindgen_test]
async fn slow_link_still_gets_a_result() {
    let orig = replace("fetch", SLOW_LINK);
    // Production chunking and streams; a shorter box and fewer pings keep the test quick.
    speed::set_limits_for_tests(Some(Limits {
        direction_ms: 4000.0,
        idle_pings: 2,
        ..Limits::default()
    }));
    let alive = Arc::new(AtomicBool::new(true));
    let run = speed::run("", &alive, |_| {}).await;
    speed::set_limits_for_tests(None);
    restore("fetch", orig);
    assert!(run.down_mbps.is_some_and(|m| m > 0.5 && m < 3.0), "{run:?}");
    assert!(run.up_mbps.is_some_and(|m| m > 0.5 && m < 3.0), "{run:?}");
}

// ---- Rule / Routing ----

/// A peer that reports one server-reflexive address right after `setLocalDescription`.
fn one_srflx(ip: &str) -> String {
    format!(
        r#"class {{
    createDataChannel() {{}}
    createOffer() {{ return Promise.resolve({{ type: 'offer', sdp: '' }}); }}
    setLocalDescription() {{
        setTimeout(() => {{
            this.onicecandidate && this.onicecandidate({{ candidate: {{
                candidate: 'candidate:1 1 udp 1 {ip} 5000 typ srflx raddr 0.0.0.0 rport 0' }} }});
            this.onicecandidate && this.onicecandidate({{ candidate: null }});
        }}, 10);
        return Promise.resolve();
    }}
    close() {{}}
}}"#
    )
}

#[wasm_bindgen_test]
async fn routing_check_collects_three_paths() {
    let fetch = replace(
        "fetch",
        r#"(input) => {
            const url = typeof input === 'string' ? input : input.url;
            if (url.includes('/cdn-cgi/trace')) return Promise.resolve(new Response('fl=1\ncolo=AMS\n'));
            if (url.includes('/api/ip')) return Promise.resolve(new Response('{"ip":"198.51.100.7"}'));
            return Promise.resolve(new Response('', { status: 404 }));
        }"#,
    );
    let rtc = replace("RTCPeerConnection", &one_srflx("198.51.100.7"));
    let alive = AtomicBool::new(true);
    let got = routing::check(&alive).await;
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    assert_eq!(got.check.via_cf, Some("198.51.100.7".parse().unwrap()));
    assert_eq!(
        got.check.stun,
        vec!["198.51.100.7".parse::<std::net::IpAddr>().unwrap()]
    );
    assert_eq!(
        shared::routing::evaluate(&got.check),
        shared::routing::Verdict::Matched
    );
    assert_eq!(got.colo.as_deref(), Some("AMS"));
}

#[wasm_bindgen_test]
async fn routing_check_without_trace_or_stun() {
    let fetch = replace(
        "fetch",
        r#"(input) => (typeof input === 'string' ? input : input.url).includes('/api/ip')
            ? Promise.resolve(new Response('{"ip":"198.51.100.7"}'))
            : Promise.resolve(new Response('not here', { status: 404 }))"#,
    );
    let rtc = replace("RTCPeerConnection", "undefined");
    let alive = AtomicBool::new(true);
    let got = routing::check(&alive).await;
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    assert_eq!(got.colo, None);
    assert!(got.check.stun.is_empty());
    assert_eq!(
        got.check.direct_v4, None,
        "the test page is not on the production host, so there is no IPv4 host"
    );
    assert_eq!(
        shared::routing::evaluate(&got.check),
        shared::routing::Verdict::Unverified
    );
}
