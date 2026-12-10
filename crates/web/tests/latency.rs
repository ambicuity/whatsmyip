// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Global Latency Test: `fetch` is stubbed per AWS region (fast,
//! slow, failing, or failing once) and the matrix, the results and the run button are read.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::speed::{LATENCY, SPEED, SpeedPage};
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

fn region_calls() -> usize {
    calls()
        .iter()
        .filter(|c| c.contains("amazonaws.com"))
        .count()
}

/// Frankfurt always fails; N. California fails its 2nd timed request; Tokyo answers in
/// `slow` ms; the rest at once.
fn stub_fetch(slow: u32) -> JsValue {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
    js_sys::Reflect::set(&window(), &"__sfo".into(), &0.into()).unwrap();
    replace(
        "fetch",
        &format!(
            r#"function(input) {{
                const url = typeof input === "string" ? input : input.url;
                window.__calls.push(url);
                if (!url.includes("amazonaws.com")) return orig.apply(window, arguments);
                if (url.includes("eu-central-1")) return Promise.reject(new TypeError("Failed to fetch"));
                if (url.includes("us-west-1") && ++window.__sfo === 3) return Promise.reject(new TypeError("Failed to fetch"));
                const wait = url.includes("ap-northeast-1") ? {slow} : 1;
                return new Promise(ok => setTimeout(() => ok(new Response("")), wait));
            }}"#
        ),
    )
}

fn visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo::new("203.0.113.9".into()))),
        latency_ms: RwSignal::new(None),
    }
}

fn mount(tool: &'static str) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px").unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    let out = std::rc::Rc::new(std::cell::Cell::new(None));
    let sink = out.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(visitor());
        sink.set(Some(provide_results()));
        view! { <SpeedPage tool=tool.to_string() /> }
    });
    (el, handle, out.get().unwrap())
}

fn card(el: &web_sys::HtmlElement) -> String {
    el.query_selector("[data-part=latency]")
        .unwrap()
        .map(|p| p.text_content().unwrap_or_default())
        .unwrap_or_default()
}

fn tile(el: &web_sys::HtmlElement, code: &str) -> String {
    let tiles = el
        .query_selector_all("[data-part=latency] .sp-edge")
        .unwrap();
    (0..tiles.length())
        .filter_map(|i| tiles.item(i)?.text_content())
        .find(|t| t.starts_with(code))
        .unwrap_or_default()
}

async fn settle(results: ResultsCtx) {
    for _ in 0..100 {
        if results.latency.with_untracked(Option::is_some) {
            tick(30).await;
            return;
        }
        tick(30).await;
    }
}

#[wasm_bindgen_test]
async fn opening_the_tool_measures_every_region() {
    let orig = stub_fetch(70);
    let (el, _h, results) = mount(LATENCY);
    settle(results).await;
    let all = card(&el);
    assert!(
        all.contains("GLOBAL LATENCY MATRIX (AWS REGIONS, FROM YOUR BROWSER)"),
        "{all}"
    );
    let iad = tile(&el, "IAD");
    assert!(
        iad.contains("Excellent") && iad.contains("N. Virginia"),
        "{iad}"
    );
    assert!(iad.contains("Jitter:") && iad.contains("Loss: 0%"), "{iad}");
    let nrt = tile(&el, "NRT");
    assert!(nrt.contains("Good") && nrt.contains("Tokyo"), "{nrt}");
    let sfo = tile(&el, "SFO");
    assert!(
        sfo.contains("Loss: 33%"),
        "one of three timed requests failed: {sfo}"
    );
    let fra = tile(&el, "FRA");
    assert!(
        fra.contains("not available") && fra.contains("Frankfurt"),
        "{fra}"
    );
    assert!(!fra.contains("Excellent"), "{fra}");
    // 1 warm-up + 3 timed per region.
    assert_eq!(region_calls(), 20);
    let edges = results.latency.get_untracked().unwrap();
    let codes: Vec<&str> = edges.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(
        codes,
        ["IAD", "SFO", "LHR", "NRT"],
        "a failed region has no result"
    );
    let nrt = edges.iter().find(|e| e.code == "NRT").unwrap();
    assert!(nrt.ms >= 50.0, "{nrt:?}");
    assert_eq!(nrt.city.as_deref(), Some("Tokyo"));
    assert_eq!(edges[1].loss_pct.map(f64::round), Some(33.0));
    restore("fetch", orig);
}

#[wasm_bindgen_test]
async fn speed_test_alone_never_contacts_the_regions() {
    let orig = stub_fetch(1);
    let (el, _h, results) = mount(SPEED);
    tick(400).await;
    assert_eq!(region_calls(), 0);
    assert!(results.latency.get_untracked().is_none());
    let tiles = card(&el);
    assert!(
        tiles.contains("IAD") && tiles.contains("Not run yet"),
        "{tiles}"
    );
    restore("fetch", orig);
}

#[wasm_bindgen_test]
async fn the_run_button_measures_again_on_the_latency_tool() {
    let orig = stub_fetch(1);
    let (el, _h, results) = mount(LATENCY);
    settle(results).await;
    assert_eq!(region_calls(), 20);
    let button: web_sys::HtmlElement = el
        .query_selector(".sp-run")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert!(button.text_content().unwrap().contains("RETEST NOW"));
    results.latency.set(None);
    button.click();
    settle(results).await;
    assert_eq!(region_calls(), 40);
    assert!(
        !calls().iter().any(|c| c.contains("/api/speed")),
        "the speed test did not run"
    );
    restore("fetch", orig);
}

#[wasm_bindgen_test]
async fn leaving_mid_run_stops_the_requests() {
    let orig = stub_fetch(1);
    // Every region slow: 150 ms per request.
    replace(
        "fetch",
        r#"function(input) {
            const url = typeof input === "string" ? input : input.url;
            window.__calls.push(url);
            return new Promise(ok => setTimeout(() => ok(new Response("")), 150));
        }"#,
    );
    let (el, handle, results) = mount(LATENCY);
    tick(400).await;
    let started = region_calls();
    assert!(started >= 1, "the run had started");
    drop(handle);
    el.remove();
    tick(900).await;
    assert!(
        region_calls() <= started + 1,
        "{started} → {}",
        region_calls()
    );
    assert!(results.latency.try_get_untracked().flatten().is_none());
    restore("fetch", orig);
}

#[wasm_bindgen_test]
fn latency_docs_describe_the_browser_run() {
    use web::content::tools::{api_line, cli_line, find};
    let doc = find(LATENCY).expect("doc");
    assert_eq!(doc.endpoint, "", "no API endpoint: it runs in the browser");
    assert!(!cli_line(doc).starts_with("curl"), "{}", cli_line(doc));
    assert_eq!(api_line(doc), None);
    let sample = serde_json::to_value(shared::results::EdgeLatency {
        code: "IAD".into(),
        ms: 1.0,
        lat: 0.0,
        lng: 0.0,
        jitter_ms: Some(0.1),
        loss_pct: Some(0.0),
        city: Some("N. Virginia".into()),
    })
    .unwrap();
    for f in doc.fields {
        assert!(
            sample.get(f.0).is_some(),
            "documents {}, not in a result",
            f.0
        );
    }
    let all = format!("{} {:?} {:?}", doc.summary, doc.how, doc.tips);
    for claim in ["NYC", "anycast", "edges", "Draws arcs on the globe colored"] {
        assert!(!all.contains(claim), "claims {claim:?}: {all}");
    }
    for region in ["IAD", "SFO", "LHR", "FRA", "NRT"] {
        assert!(all.contains(region), "{region}: {all}");
    }
    let leak = find("DNS Leak Test").unwrap();
    assert_eq!(api_line(leak), Some(("POST", "/api/leak".to_string())));
    let ip = find("IP Infos & Network").unwrap();
    assert_eq!(api_line(ip).map(|l| l.0), Some("GET"));
}
