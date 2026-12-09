// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Phase 4a page: MTR Test and Rule / Routing Test. The API and
//! WebRTC are stubbed; no request leaves the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::mtr::{MTR, MtrPage, ROUTING};
use web::theme::{Theme, ThemeCtx};
use web::visitor::{Load, VisitorCtx, provide_results};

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

fn calls() -> Vec<String> {
    js_sys::Array::from(&js_sys::Reflect::get(&window(), &"__calls".into()).unwrap())
        .iter()
        .filter_map(|c| c.as_string())
        .collect()
}

fn reset_calls() {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
}

fn visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo {
            lat: Some(51.5),
            lng: Some(-0.12),
            ..IpInfo::new("81.2.69.142".into())
        })),
        latency_ms: RwSignal::new(None),
    }
}

fn mount(tool: &'static str) -> (web_sys::HtmlElement, impl Drop) {
    mount_with(tool, None)
}

/// `mount` with Settings › MTR packets set to `packets`.
fn mount_with(
    tool: &'static str,
    packets: Option<&'static str>,
) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px;position:relative")
        .unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(visitor());
        provide_results();
        if let Some(p) = packets {
            provide_context(ThemeCtx {
                settings: RwSignal::new(shared::settings::Settings {
                    packets: p.into(),
                    ..Default::default()
                }),
                effective: Memo::new(|_| Theme::Dark),
            });
        }
        view! { <MtrPage tool=tool.to_string() /> }
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn click(el: &web_sys::HtmlElement, sel: &str) {
    let b: web_sys::HtmlElement = el.query_selector(sel).unwrap().unwrap().unchecked_into();
    b.click();
}

fn disabled(el: &web_sys::HtmlElement, sel: &str) -> bool {
    el.query_selector(sel)
        .unwrap()
        .unwrap()
        .has_attribute("disabled")
}

/// A three-hop report over two documentation ASNs, as `/api/mtr` sends it.
const REPORT: &str = r#"{"target":"riteshrana.engineer","ip":"198.51.100.20","packets":10,
"hops":3,"loss_pct":0.0,"avg_ms":12.5,"reached":true,"route":[
{"n":1,"ip":"192.0.2.1","host":null,"asn":null,"org":null,"loss_pct":0.0,"sent":10,"recv":10,
 "best_ms":0.4,"avg_ms":0.5,"worst_ms":0.9,"stdev_ms":0.1,"city":null,"country_code":null,"lat":null,"lng":null},
{"n":2,"ip":"198.51.100.9","host":"core1.example.net","asn":"AS64500","org":"Example Transit",
 "loss_pct":10.0,"sent":10,"recv":9,"best_ms":5.0,"avg_ms":6.26,"worst_ms":9.0,"stdev_ms":1.2,
 "city":"Amsterdam","country_code":"NL","lat":52.37,"lng":4.9},
{"n":3,"ip":"198.51.100.20","host":"riteshrana.engineer","asn":"AS64501","org":"Example Edge",
 "loss_pct":0.0,"sent":10,"recv":10,"best_ms":11.0,"avg_ms":12.5,"worst_ms":15.0,"stdev_ms":1.0,
 "city":"Frankfurt","country_code":"DE","lat":50.1,"lng":8.68}]}"#;

/// Logs every URL in `window.__calls`; `/api/mtr` answers `body` with `status` after `ms`.
fn api(body: &str, status: u16, ms: u32) -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (r) => new Promise(ok => setTimeout(() => ok(r), {ms}));
            if (url.includes('/api/mtr/')) return later(new Response({body:?}, {{ status: {status} }}));
            return later(new Response('{{}}', {{ status: 404 }}));
        }}"#
    )
}

const MTR_SAMPLES: [&str; 9] = [
    "203.0.113.142",
    "SFO Edge",
    "4.2ms",
    "local-gw.home",
    "edge-router.isp",
    "Comcast",
    "100 Packets",
    "RULE_ID",
    "LocalPref",
];

async fn run_to_end(el: &web_sys::HtmlElement) {
    click(el, ".mt-run");
    for _ in 0..40 {
        if text(el).contains("Completed") || text(el).contains("Two traces") {
            break;
        }
        tick(50).await;
    }
    tick(30).await;
}

#[wasm_bindgen_test]
async fn mtr_idle_sends_nothing() {
    reset_calls();
    let fetch = replace("fetch", &api(REPORT, 200, 5));
    let rtc = replace("RTCPeerConnection", "undefined");
    for tool in [MTR, ROUTING] {
        let (el, handle) = mount(tool);
        tick(150).await;
        let t = text(&el);
        assert!(t.contains("MTR TEST & RULE ROUTING INSPECTOR"), "{t}");
        assert!(t.contains("Not run") && t.contains("10 Packets"), "{t}");
        assert!(t.contains("Run New Test"), "{t}");
        drop(handle);
        el.remove();
    }
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    assert!(
        calls().iter().all(|c| !c.contains("/api/mtr")),
        "{:?}",
        calls()
    );
}

#[wasm_bindgen_test]
async fn mtr_run_fills_table_overlay_and_status() {
    reset_calls();
    let fetch = replace("fetch", &api(REPORT, 200, 20));
    let (el, handle) = mount(MTR);
    tick(30).await;
    run_to_end(&el).await;
    restore("fetch", fetch);
    let t = text(&el);
    assert!(
        calls()
            .iter()
            .any(|c| c.ends_with("/api/mtr/riteshrana.engineer?packets=10")),
        "{:?}",
        calls()
    );
    assert!(t.contains("Completed (No Packet Loss)"), "{t}");
    assert!(t.contains("Hop 1-3 Route"), "{t}");
    assert!(t.contains("AS64500 → AS64501 → Target"), "{t}");
    assert!(t.contains("Avg Latency: 12.5 ms"), "{t}");
    assert!(t.contains("198.51.100.20"), "{t}");
    assert!(
        t.contains("core1.example.net") && t.contains("Amsterdam"),
        "{t}"
    );
    assert!(t.contains("10.0%") && t.contains("6.3ms"), "{t}");
    assert!(t.contains("REACHED") && t.contains("Private"), "{t}");
    assert_eq!(el.query_selector_all(".mt-row").unwrap().length(), 3);
    assert!(
        t.contains("curl whatsmyip.riteshrana.engineer/api/mtr/riteshrana.engineer"),
        "{t}"
    );
    for s in MTR_SAMPLES {
        assert!(!t.contains(s), "design sample {s} shown: {t}");
    }
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn mtr_run_twice_sends_one_request() {
    reset_calls();
    let fetch = replace("fetch", &api(REPORT, 200, 300));
    let (el, handle) = mount(MTR);
    tick(30).await;
    click(&el, ".mt-run");
    tick(20).await;
    assert!(text(&el).contains("Tracing…"), "{}", text(&el));
    click(&el, ".mt-run");
    tick(500).await;
    restore("fetch", fetch);
    let n = calls().iter().filter(|c| c.contains("/api/mtr/")).count();
    assert_eq!(n, 1, "{:?}", calls());
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn mtr_busy_shows_message() {
    let busy = r#"{"error":{"code":"busy","message":"Two traces are already running. Try again in 15 seconds."}}"#;
    let fetch = replace("fetch", &api(busy, 503, 5));
    let (el, handle) = mount(MTR);
    tick(30).await;
    run_to_end(&el).await;
    tick(100).await;
    restore("fetch", fetch);
    let t = text(&el);
    assert!(t.contains("Two traces are already running"), "{t}");
    assert!(t.contains("Run New Test"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn mtr_csv_disabled_until_report() {
    let fetch = replace("fetch", &api(REPORT, 200, 5));
    let (el, handle) = mount(MTR);
    tick(30).await;
    assert!(disabled(&el, ".mt-csv"));
    run_to_end(&el).await;
    restore("fetch", fetch);
    assert!(!disabled(&el, ".mt-csv"));
    drop(handle);
    el.remove();
}

// ---- Rule / Routing ----

/// `/api/ip` answers `ip`, `/cdn-cgi/trace` names AMS; everything else is 404.
fn paths_api(ip: &str) -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            if (url.includes('/cdn-cgi/trace')) return Promise.resolve(new Response('fl=1\ncolo=AMS\n'));
            if (url.includes('/api/ip')) return Promise.resolve(new Response('{{"ip":"{ip}"}}'));
            return Promise.resolve(new Response('{{}}', {{ status: 404 }}));
        }}"#
    )
}

/// A peer that counts constructions and reports one server-reflexive address.
fn stun_peer(ip: &str) -> String {
    format!(
        r#"class {{
    constructor() {{ window.__peers = (window.__peers || 0) + 1; }}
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

async fn wait_for(el: &web_sys::HtmlElement, needle: &str) {
    for _ in 0..60 {
        if text(el).contains(needle) {
            return;
        }
        tick(50).await;
    }
}

#[wasm_bindgen_test]
async fn routing_opens_and_matches() {
    let fetch = replace("fetch", &paths_api("81.2.69.142"));
    let rtc = replace("RTCPeerConnection", &stun_peer("81.2.69.142"));
    let (el, handle) = mount(ROUTING);
    wait_for(&el, "EVALUATION: PASS").await;
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    let t = text(&el);
    assert!(t.contains("EVALUATION: PASS (MATCHED)"), "{t}");
    assert!(t.contains("ALL PATHS SAME EXIT"), "{t}");
    assert!(t.contains("AMS") && t.contains("81.2.69.142"), "{t}");
    assert!(
        t.contains("Exit via Cloudflare") && t.contains("Exit via STUN (UDP)"),
        "{t}"
    );
    assert!(t.contains("HTTPS") && t.contains("MTR Path"), "{t}");
    for s in [
        "RULE_ID",
        "LocalPref",
        "MSS 1460",
        "SFO",
        "BGP Anycast",
        "Direct WAN",
        "BGP Best Path",
    ] {
        assert!(!t.contains(s), "design sample {s} shown: {t}");
    }
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn routing_split_names_the_path() {
    let fetch = replace("fetch", &paths_api("81.2.69.142"));
    let rtc = replace("RTCPeerConnection", &stun_peer("81.2.69.160"));
    let (el, handle) = mount(ROUTING);
    wait_for(&el, "SPLIT ROUTE").await;
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    let t = text(&el);
    assert!(t.contains("EVALUATION: SPLIT ROUTE"), "{t}");
    assert!(t.contains("SPLIT: STUN DIFFERS"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn mtr_tool_sends_nothing_to_stun() {
    reset_calls();
    js_sys::Reflect::set(&window(), &"__peers".into(), &0.into()).unwrap();
    let fetch = replace("fetch", &paths_api("81.2.69.142"));
    let rtc = replace("RTCPeerConnection", &stun_peer("81.2.69.142"));
    let (el, handle) = mount(MTR);
    tick(400).await;
    let t = text(&el);
    restore("RTCPeerConnection", rtc);
    restore("fetch", fetch);
    let peers = js_sys::Reflect::get(&window(), &"__peers".into()).unwrap();
    assert_eq!(peers.as_f64(), Some(0.0), "no STUN on the MTR tool");
    assert!(calls().is_empty(), "{:?}", calls());
    assert!(t.contains("NOT RUN"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
fn routing_docs_describe_what_is_measured() {
    let doc = web::content::tools::find(ROUTING).expect("routing doc");
    let all = format!("{} {:?} {:?}", doc.summary, doc.how, doc.fields);
    for claim in [
        "rule_id",
        "SLA",
        "routing rules",
        "hot-potato",
        "policy rule",
    ] {
        assert!(!all.contains(claim), "claims {claim}: {all}");
    }
    assert!(all.contains("STUN") && all.contains("Cloudflare"), "{all}");
    // Every documented field is a key /api/mtr really returns (report or hop).
    let sample = shared::api::MtrReport {
        route: vec![shared::api::MtrHop::default()],
        ..Default::default()
    };
    let json = serde_json::to_value(&sample).unwrap();
    let keys: Vec<String> = [&json, &json["route"][0]]
        .iter()
        .flat_map(|v| v.as_object().unwrap().keys().cloned())
        .collect();
    for d in [doc, web::content::tools::find(MTR).unwrap()] {
        for f in d.fields {
            assert!(
                keys.iter().any(|k| k == f.0),
                "{} documents {}, which /api/mtr does not return",
                d.name,
                f.0
            );
        }
    }
    let mtr = web::content::tools::find(MTR).expect("mtr doc");
    assert!(
        mtr.fields.iter().any(|f| f.0 == "route"),
        "{:?}",
        mtr.fields
    );
}

#[wasm_bindgen_test]
async fn leaving_mid_trace_cancels_the_request() {
    // A trace that never answers; it notes when the page cancels it.
    let fetch = replace(
        "fetch",
        r#"(input) => new Promise((_, reject) => {
            window.__mtrAborted = false;
            input.signal.addEventListener('abort', () => {
                window.__mtrAborted = true;
                reject(new DOMException('aborted', 'AbortError'));
            });
        })"#,
    );
    let (el, handle) = mount(MTR);
    tick(30).await;
    click(&el, ".mt-run");
    tick(50).await;
    drop(handle);
    tick(50).await;
    restore("fetch", fetch);
    let aborted = js_sys::Reflect::get(&window(), &"__mtrAborted".into()).unwrap();
    assert_eq!(
        aborted.as_bool(),
        Some(true),
        "trace request still open after leaving"
    );
    el.remove();
}

#[wasm_bindgen_test]
fn api_reference_states_the_real_packet_range() {
    let mtr = web::content::api_ref::ENDPOINTS
        .iter()
        .find(|e| e.path == "/api/mtr/{host}")
        .expect("mtr endpoint");
    assert_eq!(mtr.params[0].2, "10 – 50, default 10");
}

fn set_target(el: &web_sys::HtmlElement, value: &str) {
    let input: web_sys::HtmlInputElement = el
        .query_selector(".mt-target")
        .unwrap()
        .unwrap()
        .unchecked_into();
    input.set_value(value);
    input
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

fn rows(el: &web_sys::HtmlElement) -> u32 {
    el.query_selector_all(".mt-row").unwrap().length()
}

/// First `/api/mtr` call answers REPORT after 100 ms; later calls answer `then` after `ms`.
fn api_then(then: &str, status: u16, ms: u32) -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const n = window.__calls.filter(c => c.includes('/api/mtr/')).length;
            const later = (r, t) => new Promise(ok => setTimeout(() => ok(r), t));
            if (n === 1) return later(new Response({REPORT:?}), 100);
            return later(new Response({then:?}, {{ status: {status} }}), {ms});
        }}"#
    )
}

#[wasm_bindgen_test]
async fn mtr_sends_the_packet_count_chosen_in_settings() {
    reset_calls();
    let fetch = replace("fetch", &api(REPORT, 200, 5));
    let (el, handle) = mount_with(MTR, Some("50"));
    tick(30).await;
    assert!(text(&el).contains("50 Packets"), "{}", text(&el));
    run_to_end(&el).await;
    restore("fetch", fetch);
    let call = calls()
        .into_iter()
        .find(|c| c.contains("/api/mtr/"))
        .unwrap_or_default();
    assert!(call.ends_with("?packets=50"), "{call}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn mtr_sends_ten_packets_without_settings() {
    reset_calls();
    let fetch = replace("fetch", &api(REPORT, 200, 5));
    let (el, handle) = mount(MTR);
    tick(30).await;
    run_to_end(&el).await;
    restore("fetch", fetch);
    let call = calls()
        .into_iter()
        .find(|c| c.contains("/api/mtr/"))
        .unwrap_or_default();
    assert!(call.ends_with("?packets=10"), "{call}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn quick_rerun_counts_seconds_once() {
    reset_calls();
    let fetch = replace("fetch", &api_then(REPORT, 200, 5000));
    let (el, handle) = mount(MTR);
    tick(30).await;
    click(&el, ".mt-run");
    tick(250).await;
    assert!(text(&el).contains("Completed"), "{}", text(&el));
    click(&el, ".mt-run");
    tick(1200).await;
    let t = text(&el);
    restore("fetch", fetch);
    assert!(t.contains("Running… 1s"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn new_target_hides_the_old_route() {
    reset_calls();
    let busy = r#"{"error":{"code":"busy","message":"Two traces are already running. Try again in 15 seconds."}}"#;
    let fetch = replace("fetch", &api_then(busy, 503, 200));
    let (el, handle) = mount(MTR);
    tick(30).await;
    click(&el, ".mt-run");
    tick(250).await;
    assert!(rows(&el) > 0);
    set_target(&el, "example.org");
    click(&el, ".mt-run");
    tick(50).await;
    assert_eq!(rows(&el), 0, "old route shown while tracing a new target");
    tick(300).await;
    let t = text(&el);
    restore("fetch", fetch);
    assert!(t.contains("Two traces"), "{t}");
    assert_eq!(
        rows(&el),
        0,
        "old target's route shown after the new one failed"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn failed_rerun_of_same_target_keeps_its_route() {
    reset_calls();
    let busy = r#"{"error":{"code":"busy","message":"Two traces are already running. Try again in 15 seconds."}}"#;
    let fetch = replace("fetch", &api_then(busy, 503, 200));
    let (el, handle) = mount(MTR);
    tick(30).await;
    click(&el, ".mt-run");
    tick(250).await;
    let before = rows(&el);
    click(&el, ".mt-run");
    tick(400).await;
    let t = text(&el);
    restore("fetch", fetch);
    assert!(t.contains("Two traces"), "{t}");
    assert_eq!(
        rows(&el),
        before,
        "same target keeps its last route beside the error"
    );
    drop(handle);
    el.remove();
}
