// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the DNS leak test: the Leak Test page's DNS card and tile, and the
//! Security page's In-depth DNS Leak card. `fetch` is stubbed: `POST /api/leak`, the
//! lookups of the run's names (which fail, as NXDOMAIN does), and the report.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::leak::{DNS_LEAK, LeakPage, LeakState, WEBRTC};
use web::pages::security::{DNS, INVISIBILITY, SecurityPage};
use web::visitor::{Load, ResultsCtx, VisitorCtx, provide_results};

wasm_bindgen_test_configure!(run_in_browser);

const TOKEN: &str = "0123456789abcdef";
const ZONE: &str = "leak.example.net";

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

pub fn calls() -> Vec<String> {
    js_sys::Array::from(&js_sys::Reflect::get(&window(), &"__calls".into()).unwrap())
        .iter()
        .filter_map(|c| c.as_string())
        .collect()
}

pub fn reset_calls() {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
}

fn visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo {
            asn_number: Some(1221),
            org: Some("Telstra Pty Ltd".into()),
            country_code: Some("AU".into()),
            ..IpInfo::new("1.128.0.5".into())
        })),
        latency_ms: RwSignal::new(None),
    }
}

pub fn mount(
    page: impl FnOnce() -> AnyView + 'static,
) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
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
        page()
    });
    (el, handle, out.get().unwrap())
}

fn leak_page(tool: &'static str) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    // A given WebRTC state keeps STUN out of these tests.
    mount(move || view! { <LeakPage tool=tool.to_string() state=LeakState::new() /> }.into_any())
}

pub fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

pub fn part(el: &web_sys::HtmlElement, name: &str) -> String {
    el.query_selector(&format!("[data-part={name}]"))
        .unwrap()
        .map(|p| p.text_content().unwrap_or_default())
        .unwrap_or_default()
}

fn resolver(
    ip: &str,
    asn: &str,
    org: &str,
    cc: &str,
    city: &str,
    kind: &str,
    name: &str,
) -> String {
    let name = if name.is_empty() {
        "null".into()
    } else {
        format!("\"{name}\"")
    };
    format!(
        r#"{{"ip":"{ip}","asn":"{asn}","org":"{org}","country_code":"{cc}","city":"{city}","kind":"{kind}","name":{name},"queries":4}}"#
    )
}

pub fn report() -> String {
    let rows = [
        resolver(
            "1.128.0.1",
            "AS1221",
            "Telstra Pty Ltd",
            "AU",
            "Melbourne",
            "same_network",
            "",
        ),
        resolver(
            "1.1.1.1",
            "AS13335",
            "Cloudflare, Inc.",
            "US",
            "Los Angeles",
            "public",
            "Cloudflare",
        ),
        resolver(
            "12.81.92.1",
            "AS7018",
            "AT&T Services, Inc.",
            "US",
            "Dallas",
            "other",
            "",
        ),
    ];
    format!(
        r#"{{"token":"{TOKEN}","queries":12,"resolvers":[{}],"leaks":1,"score":33}}"#,
        rows.join(",")
    )
}

pub fn clean_report() -> String {
    let row = resolver(
        "1.128.0.1",
        "AS1221",
        "Telstra Pty Ltd",
        "AU",
        "Melbourne",
        "same_network",
        "",
    );
    format!(r#"{{"token":"{TOKEN}","queries":12,"resolvers":[{row}],"leaks":0,"score":0}}"#)
}

/// `start`: status of `POST /api/leak`; `lookup_ms`: how long each name lookup takes to fail.
pub fn api(start: u16, report: &str, lookup_ms: u32) -> String {
    let names: Vec<String> = (0..12).map(|n| format!("\"{n}-{TOKEN}.{ZONE}\"")).collect();
    let started = format!(
        r#"{{"token":"{TOKEN}","zone":"{ZONE}","names":[{}]}}"#,
        names.join(",")
    );
    let refused = r#"{"error":{"code":"upstream_unavailable","message":"The DNS leak test is not available on this server"}}"#;
    format!(
        r#"(input, init) => {{
            const url = typeof input === 'string' ? input : input.url;
            const method = (init && init.method) || (typeof input === 'string' ? 'GET' : input.method);
            window.__calls = (window.__calls || []).concat([method + ' ' + url]);
            const later = (b, s) => new Promise(ok => setTimeout(() => ok(new Response(b, {{ status: s }})), 5));
            if (url.endsWith('/api/leak') && {start} === 200) return later({started:?}, 200);
            if (url.endsWith('/api/leak')) return later({refused:?}, {start});
            if (url.includes('/api/leak/')) return later({report:?}, 200);
            if (url.includes('.{ZONE}/')) return new Promise((_, no) => setTimeout(() => no(new TypeError('Failed to fetch')), {lookup_ms}));
            return later('{{}}', 404);
        }}"#
    )
}

pub async fn settle(el: &web_sys::HtmlElement, part_name: &str) {
    for _ in 0..200 {
        let t = part(el, part_name);
        // The score footer (finished run), or the Security card's verdict badge, or a
        // failure line.
        if t.contains("Score:")
            || t.contains("DETECTED")
            || t.contains("Server Queries Executed")
            || t.contains("not available")
        {
            break;
        }
        tick(25).await;
    }
    tick(50).await;
}

fn leak_calls() -> Vec<String> {
    calls().into_iter().filter(|c| c.contains("leak")).collect()
}

#[wasm_bindgen_test]
async fn dns_leak_runs_only_on_its_tool() {
    reset_calls();
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, _) = leak_page(WEBRTC);
    tick(300).await;
    assert!(leak_calls().is_empty(), "{:?}", calls());
    drop(handle);
    el.remove();
    let (el, handle, _) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let c = leak_calls();
    assert_eq!(
        c.iter()
            .filter(|c| c.starts_with("POST ") && c.ends_with("/api/leak"))
            .count(),
        1,
        "{c:?}"
    );
    let lookups: Vec<&String> = c
        .iter()
        .filter(|c| c.contains(&format!(".{ZONE}/")))
        .collect();
    assert_eq!(lookups.len(), 12, "{c:?}");
    for (n, l) in lookups.iter().enumerate() {
        assert!(
            l.ends_with(&format!("https://{n}-{TOKEN}.{ZONE}/"))
                || l.contains(&format!("-{TOKEN}.{ZONE}/")),
            "{l}"
        );
    }
    assert_eq!(
        c.iter()
            .filter(|c| c.ends_with(&format!("/api/leak/{TOKEN}")))
            .count(),
        1,
        "{c:?}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_card_rows_and_score_from_the_report() {
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, results) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let card = part(&el, "dns");
    for want in [
        "1.128.0.1",
        "Telstra Pty Ltd (AS1221)",
        "Melbourne, AU",
        "Same network",
        "Public",
        "Other network",
        "SECURE",
        "LEAK",
        "DNS Leak Score: 33/100 (Leaking)",
    ] {
        assert!(card.contains(want), "{want:?} in {card}");
    }
    assert!(
        !card.contains("DoH / TLS") && !card.contains("Anycast"),
        "{card}"
    );
    let t = text(&el);
    assert!(
        t.contains("Leak Detected") && t.contains("(1 Exposed Resolver)"),
        "{t}"
    );
    assert!(
        t.contains("DNS Query RTT: ") && !t.contains("DNS Query RTT: not available"),
        "{t}"
    );
    let leak = results.leak.get_untracked().unwrap();
    assert_eq!(leak.dns_leaks, Some(1));
    assert_eq!(leak.dns_servers.as_ref().map(|s| s.0), Some(3));
    assert_eq!(
        leak.webrtc_leak, None,
        "the DNS test says nothing about WebRTC"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn clean_run_reads_no_leak() {
    let fetch = replace("fetch", &api(200, &clean_report(), 5));
    let (el, handle, _) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let t = text(&el);
    assert!(
        t.contains("No Leak Detected") && t.contains("(0 Exposed Resolvers)"),
        "{t}"
    );
    assert!(
        part(&el, "dns").contains("DNS Leak Score: 0/100 (Safe)"),
        "{}",
        part(&el, "dns")
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn unavailable_server_reads_not_available_and_looks_nothing_up() {
    reset_calls();
    let fetch = replace("fetch", &api(503, &report(), 5));
    let (el, handle, results) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let card = part(&el, "dns");
    assert!(card.contains("not available on this server"), "{card}");
    assert!(
        !leak_calls()
            .iter()
            .any(|c| c.contains(&format!(".{ZONE}/")))
    );
    assert_eq!(results.leak.get_untracked().and_then(|l| l.dns_leaks), None);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn leaving_mid_run_stops_lookups() {
    reset_calls();
    let fetch = replace("fetch", &api(200, &report(), 300));
    let (el, handle, _) = leak_page(DNS_LEAK);
    tick(120).await;
    let started = leak_calls()
        .iter()
        .filter(|c| c.contains(&format!(".{ZONE}/")))
        .count();
    assert!(started >= 1, "the run was under way: {:?}", calls());
    drop(handle);
    el.remove();
    tick(1500).await;
    restore("fetch", fetch);
    let c = leak_calls();
    let lookups = c
        .iter()
        .filter(|c| c.contains(&format!(".{ZONE}/")))
        .count();
    assert!(lookups <= 4, "one round at most: {c:?}");
    assert!(
        !c.iter().any(|c| c.ends_with(&format!("/api/leak/{TOKEN}"))),
        "{c:?}"
    );
}

#[wasm_bindgen_test]
async fn rerun_on_the_dns_tool_runs_the_dns_test_again() {
    reset_calls();
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, _) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    let b: web_sys::HtmlElement = el
        .query_selector(".lk-rerun")
        .unwrap()
        .unwrap()
        .unchecked_into();
    b.click();
    b.click();
    tick(100).await;
    settle(&el, "dns").await;
    tick(200).await;
    restore("fetch", fetch);
    let posts = leak_calls()
        .iter()
        .filter(|c| c.starts_with("POST "))
        .count();
    assert_eq!(posts, 2, "{:?}", calls());
    drop(handle);
    el.remove();
}

fn security(tool: &'static str) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    mount(move || view! { <SecurityPage tool=tool.to_string() /> }.into_any())
}

#[wasm_bindgen_test]
async fn security_dns_card_lists_resolvers_and_queries() {
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, results) = security(DNS);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let card = part(&el, "dns");
    for want in [
        "LEAK · 1 RESOLVER IN ANOTHER NETWORK",
        "12 Server Queries Executed",
        "Telstra Pty Ltd (AU)",
        "Cloudflare (US)",
        "AT&T Services, Inc. (US)",
        "12.81.92.1",
        "Other network",
    ] {
        assert!(card.contains(want), "{want:?} in {card}");
    }
    for sample in [
        "24 Server Queries",
        "172.64.12.1",
        "Encrypted DoH",
        "Verified DNSSEC",
        "Encrypted DoT",
    ] {
        assert!(!card.contains(sample), "design sample {sample:?}");
    }
    assert_eq!(
        results.leak.get_untracked().and_then(|l| l.dns_leaks),
        Some(1)
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn security_dns_card_clean_run_reads_zero_leaks() {
    let fetch = replace("fetch", &api(200, &clean_report(), 5));
    let (el, handle, _) = security(DNS);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let card = part(&el, "dns");
    assert!(card.contains("SECURE · ZERO LEAKS DETECTED"), "{card}");
    assert!(card.contains("No resolver outside your network"), "{card}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn security_dns_card_waits_for_its_tool() {
    reset_calls();
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, _) = security(INVISIBILITY);
    tick(300).await;
    restore("fetch", fetch);
    assert!(leak_calls().is_empty(), "{:?}", calls());
    assert!(part(&el, "dns").contains("NOT RUN"), "{}", part(&el, "dns"));
    drop(handle);
    el.remove();
}

fn keys(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => m.iter().for_each(|(k, v)| {
            out.push(k.clone());
            keys(v, out);
        }),
        serde_json::Value::Array(a) => a.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

#[wasm_bindgen_test]
fn dns_leak_docs_describe_the_real_run() {
    let sample: serde_json::Value = serde_json::from_str(&report()).unwrap();
    let mut found = Vec::new();
    keys(&sample, &mut found);
    for tool in [DNS_LEAK, DNS] {
        let doc = web::content::tools::find(tool).expect("doc");
        for f in doc.fields {
            assert!(
                found.iter().any(|k| k == f.0),
                "{tool} documents {}, not in its JSON",
                f.0
            );
        }
        assert_eq!(doc.endpoint, "leak", "{tool}");
        assert!(
            web::content::tools::cli_line(doc).starts_with("curl -X POST "),
            "{tool}"
        );
        let all = format!("{} {:?} {:?}", doc.summary, doc.how, doc.tips);
        for claim in [
            "24",
            "IPv6",
            "DoH",
            "DoT",
            "encrypt",
            "authoritative servers",
            "tunnel",
        ] {
            assert!(!all.contains(claim), "{tool} claims {claim:?}: {all}");
        }
    }
}

#[wasm_bindgen_test]
fn privacy_text_says_what_the_dns_leak_test_keeps() {
    let store = web::content::pages::PRIVACY_SECTIONS
        .iter()
        .find(|(h, _)| *h == "What we store")
        .unwrap()
        .1;
    assert!(
        store.contains("DNS leak test") && store.contains("2 minutes"),
        "{store}"
    );
    assert!(store.contains("resolver"), "{store}");
    // A visitor running their own resolver is the resolver: say so instead of denying it.
    assert!(!store.contains("not your own address"), "{store}");
    assert!(store.contains("your own resolver"), "{store}");
}

#[wasm_bindgen_test]
async fn a_failed_rerun_clears_the_previous_dns_result() {
    let fetch = replace("fetch", &api(200, &report(), 5));
    let (el, handle, results) = leak_page(DNS_LEAK);
    settle(&el, "dns").await;
    restore("fetch", fetch);
    assert_eq!(
        results.leak.get_untracked().and_then(|l| l.dns_leaks),
        Some(1)
    );
    let fetch = replace("fetch", &api(503, &report(), 5));
    let b: web_sys::HtmlElement = el
        .query_selector(".lk-rerun")
        .unwrap()
        .unwrap()
        .unchecked_into();
    b.click();
    tick(100).await;
    settle(&el, "dns").await;
    restore("fetch", fetch);
    let leak = results.leak.get_untracked().unwrap();
    assert_eq!(
        (leak.dns_leaks, leak.dns_servers),
        (None, None),
        "Home must not keep the old verdict"
    );
    drop(handle);
    el.remove();
}
