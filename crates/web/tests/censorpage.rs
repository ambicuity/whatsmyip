// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Censorship Check card: server vantages from `/api/censorship`,
//! the visitor's own DoH answers, and HTTPS reach. `fetch` is stubbed.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::dns::{CENSORSHIP, DNS, DnsPage};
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
            country_code: Some("GB".into()),
            ..IpInfo::new("81.2.69.142".into())
        })),
        latency_ms: RwSignal::new(None),
    }
}

pub fn mount(
    tool: &'static str,
    resolver: Option<&'static str>,
) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px").unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(visitor());
        provide_results();
        if let Some(r) = resolver {
            provide_context(ThemeCtx {
                settings: RwSignal::new(shared::settings::Settings {
                    resolver: r.into(),
                    ..Default::default()
                }),
                effective: Memo::new(|_| Theme::Dark),
            });
        }
        view! { <DnsPage tool=tool.to_string() /> }
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn all(el: &web_sys::HtmlElement, sel: &str) -> Vec<web_sys::HtmlElement> {
    let list = el.query_selector_all(sel).unwrap();
    (0..list.length())
        .filter_map(|i| list.get(i))
        .map(|n| n.unchecked_into())
        .collect()
}

/// A server vantage; a private answer has no network, as the API reports it.
fn vantage(name: &str, ip: &str) -> String {
    let asns = if ip.starts_with("104.") {
        r#"["AS13335"]"#
    } else {
        "[]"
    };
    format!(
        r#"{{"name":"{name}","place":"server","outcome":"answers","answers":["{ip}"],"asns":{asns},"ms":12.0}}"#
    )
}

fn censorship_json_for(ip: &str) -> String {
    let names = [
        "Cloudflare DoH",
        "Google DoH",
        "Quad9 DoH",
        "NextDNS DoH",
        "OpenDNS DoH",
        "Cloudflare UDP",
    ];
    let list: Vec<String> = names.iter().map(|n| vantage(n, ip)).collect();
    format!(
        r#"{{"domain":"riteshrana.engineer","server":[{}],"reach":{{"ok":true,"status":200,"detail":"HTTP 200","ms":120.0}}}}"#,
        list.join(",")
    )
}

/// `google`: the A record dns.google gives the browser. `reach_ok`: the site answers.
fn api(google: &str, reach_ok: bool) -> String {
    api_full("104.16.1.1", "104.16.1.1", google, reach_ok)
}

/// `server`: every server vantage's answer; `cf` and `google`: the browser's answers.
fn api_full(server: &str, cf: &str, google: &str, reach_ok: bool) -> String {
    let doh = |ip: &str| {
        format!(
            r#"{{"Status":0,"Answer":[{{"name":"riteshrana.engineer.","type":1,"TTL":60,"data":"{ip}"}}]}}"#
        )
    };
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (b, s) => new Promise(ok => setTimeout(() => ok(new Response(b, {{ status: s }})), 5));
            if (window.__bulkfail && url.includes('/api/bulk')) return later('{{}}', 503);
            if (window.__slowcf && url.startsWith('https://cloudflare-dns.com/'))
                return new Promise(ok => setTimeout(() => ok(new Response({cf:?}, {{ status: 200 }})), 400));
            if (url.includes('/api/censorship/')) return later({cen:?}, 200);
            if (url.startsWith('https://cloudflare-dns.com/')) return later({cf:?}, 200);
            if (url.startsWith('https://dns.google/')) return later({gg:?}, 200);
            if (url.includes('/api/bulk')) return later({bulk:?}, 200);
            if (url === 'https://riteshrana.engineer/') return {reach} ? later('', 200) : Promise.reject(new TypeError('blocked'));
            if (url.includes('/api/dns/') || url.includes('/api/resolvers/')) return later('{{"error":{{"code":"x","message":"x"}}}}', 503);
            return later('{{}}', 404);
        }}"#,
        cen = censorship_json_for(server),
        cf = doh(cf),
        gg = doh(google),
        bulk = r#"[{"ip":"104.16.1.1","country":"US","asn":"AS13335 (Cloudflare)","location":null,"error":null,"org":null,"network":null}]"#,
        reach = if reach_ok { "true" } else { "false" },
    )
}

async fn settle(el: &web_sys::HtmlElement) {
    for _ in 0..200 {
        if text(el).contains("vantage points)") {
            break;
        }
        tick(25).await;
    }
    tick(50).await;
}

fn third_party(c: &[String]) -> Vec<String> {
    c.iter()
        .filter(|u| {
            u.contains("dns-query")
                || u.contains("dns.google")
                || u.contains("/api/censorship")
                || u.starts_with("https://riteshrana")
        })
        .cloned()
        .collect()
}

#[wasm_bindgen_test]
async fn censorship_runs_only_on_its_tool() {
    reset_calls();
    let fetch = replace("fetch", &api("104.16.1.1", true));
    let (el, handle) = mount(DNS, None);
    tick(300).await;
    assert!(third_party(&calls()).is_empty(), "{:?}", calls());
    drop(handle);
    el.remove();
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    let c = third_party(&calls());
    assert!(
        c.iter()
            .any(|u| u.ends_with("/api/censorship/riteshrana.engineer")),
        "{c:?}"
    );
    assert!(
        c.iter()
            .any(|u| u == "https://cloudflare-dns.com/dns-query?name=riteshrana.engineer&type=A"),
        "{c:?}"
    );
    assert!(
        c.iter()
            .any(|u| u == "https://dns.google/resolve?name=riteshrana.engineer&type=A"),
        "{c:?}"
    );
    assert!(
        c.iter().any(|u| u == "https://riteshrana.engineer/"),
        "{c:?}"
    );
    assert_eq!(c.len(), 4, "each once: {c:?}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn censorship_tiles_from_server_and_browser() {
    let fetch = replace("fetch", &api("104.16.1.1", true));
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    let tiles = all(&el, ".dn-node");
    assert_eq!(tiles.len(), 8);
    assert!(text(&tiles[0]).contains("Cloudflare DoH") && text(&tiles[0]).contains("SV"));
    assert!(
        text(&tiles[0]).contains("Match · 12ms"),
        "{}",
        text(&tiles[0])
    );
    assert!(
        text(&tiles[6]).contains("your browser") && text(&tiles[6]).contains("GB"),
        "{}",
        text(&tiles[6])
    );
    assert!(text(&tiles[7]).contains("AS13335"), "{}", text(&tiles[7]));
    let t = text(&el);
    assert!(t.contains("0/8"), "{t}");
    assert!(
        t.contains("0.0%") && t.contains("(0 of 8 vantage points)"),
        "{t}"
    );
    assert!(t.contains("Vantage Point Verification Matrix"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn censorship_flags_private_answer() {
    let fetch = replace("fetch", &api("10.10.34.35", true));
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    let tiles = all(&el, ".dn-node");
    assert!(
        text(&tiles[7]).contains("Bogus answer"),
        "{}",
        text(&tiles[7])
    );
    let t = text(&el);
    assert!(t.contains("1/8"), "{t}");
    assert!(
        t.contains("12.5%") && t.contains("(1 of 8 vantage points)"),
        "{t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn censorship_private_answer_everyone_agrees_on_is_not_tampering() {
    // localtest.me: 127.0.0.1 from every resolver, server and browser alike.
    let fetch = replace(
        "fetch",
        &api_full("127.0.0.1", "127.0.0.1", "127.0.0.1", true),
    );
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    let tiles = all(&el, ".dn-node");
    for t in &tiles {
        assert!(text(t).contains("Match"), "{}", text(t));
    }
    let t = text(&el);
    assert!(!t.contains("Bogus"), "{t}");
    assert!(t.contains("0/8"), "{t}");
    assert!(
        t.contains("0.0%") && t.contains("(0 of 8 vantage points)"),
        "{t}"
    );
    assert!(
        t.contains("resolves to a private address (127.0.0.1)"),
        "{t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn censorship_reach_rows_from_both_sides() {
    let fetch = replace("fetch", &api("104.16.1.1", false));
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    let rows: Vec<String> = all(&el, ".dn-dpi-row").iter().map(text).collect();
    assert!(
        rows[0].contains("HTTPS reach from your browser") && rows[0].contains("NOT REACHED"),
        "{rows:?}"
    );
    assert!(
        rows[1].contains("HTTPS reach from our server")
            && rows[1].contains("REACHED")
            && rows[1].contains("HTTP 200"),
        "{rows:?}"
    );
    drop(handle);
    el.remove();
}

/// Every key `value` (or its first array item / nested objects) has.
fn keys(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, inner) in m {
                out.push(k.clone());
                keys(inner, out);
            }
        }
        serde_json::Value::Array(items) => items.iter().take(1).for_each(|i| keys(i, out)),
        _ => {}
    }
}

#[wasm_bindgen_test]
fn docs_describe_what_is_measured() {
    use shared::api::{
        BlocklistReport, CensorshipReport, DnsReport, ListResult, ResolverRow, Vantage,
    };
    let cases = [
        (DNS, serde_json::to_value(DnsReport::default()).unwrap()),
        (
            CENSORSHIP,
            serde_json::to_value(CensorshipReport {
                server: vec![Vantage::default()],
                ..Default::default()
            })
            .unwrap(),
        ),
        (
            "IP Blocklist Check",
            serde_json::to_value(BlocklistReport {
                lists: vec![ListResult::default()],
                ..Default::default()
            })
            .unwrap(),
        ),
    ];
    for (tool, sample) in cases {
        let doc = web::content::tools::find(tool).expect("doc");
        let mut found = Vec::new();
        keys(&sample, &mut found);
        for f in doc.fields {
            assert!(
                found.iter().any(|k| k == f.0),
                "{tool} documents {}, not in its JSON",
                f.0
            );
        }
        let all = format!("{} {:?} {:?}", doc.summary, doc.how, doc.tips);
        for claim in [
            "124",
            "16 ",
            "AbuseIPDB",
            "RST",
            "SNI filtering",
            "authoritative",
            "countries",
        ] {
            assert!(!all.contains(claim), "{tool} claims {claim:?}: {all}");
        }
    }
    let resolvers = serde_json::to_value(vec![ResolverRow::default()]).unwrap();
    let mut found = Vec::new();
    keys(&resolvers, &mut found);
    for k in ["samples_ms", "validates", "protocols"] {
        assert!(found.iter().any(|f| f == k));
    }
}

fn flag(name: &str, on: bool) {
    js_sys::Reflect::set(&window(), &name.into(), &on.into()).unwrap();
}

fn enter(el: &web_sys::HtmlElement, value: &str) {
    let input: web_sys::HtmlInputElement = el
        .query_selector(".dn-target")
        .unwrap()
        .unwrap()
        .unchecked_into();
    input.set_value(value);
    input
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    let key = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    input.dispatch_event(&key).unwrap();
}

#[wasm_bindgen_test]
async fn invalid_domain_sends_nothing_anywhere() {
    let fetch = replace("fetch", &api("104.16.1.1", true));
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    for bad in ["10.0.0.1", "localhost:3000/x", "a..b"] {
        reset_calls();
        enter(&el, bad);
        tick(150).await;
        assert!(calls().is_empty(), "{bad}: {:?}", calls());
        assert!(
            text(&el).contains("not a valid domain") || text(&el).contains("domain"),
            "{bad}"
        );
    }
    restore("fetch", fetch);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn leaving_mid_check_sends_no_more_requests() {
    reset_calls();
    flag("__slowcf", true);
    let fetch = replace("fetch", &api("104.16.1.1", true));
    let (el, handle) = mount(CENSORSHIP, None);
    tick(100).await;
    drop(handle);
    el.remove();
    tick(900).await;
    restore("fetch", fetch);
    flag("__slowcf", false);
    let c = calls();
    assert!(!c.iter().any(|u| u.contains("dns.google")), "{c:?}");
    assert!(!c.iter().any(|u| u.contains("/api/bulk")), "{c:?}");
}

#[wasm_bindgen_test]
async fn unknown_networks_are_not_shown_as_match() {
    flag("__bulkfail", true);
    let fetch = replace("fetch", &api("104.16.1.1", true));
    let (el, handle) = mount(CENSORSHIP, None);
    settle(&el).await;
    restore("fetch", fetch);
    flag("__bulkfail", false);
    let tiles = all(&el, ".dn-node");
    for t in &tiles[6..] {
        let t = text(t);
        assert!(!t.contains("Match"), "{t}");
        assert!(t.contains("not available"), "{t}");
    }
    drop(handle);
    el.remove();
}
