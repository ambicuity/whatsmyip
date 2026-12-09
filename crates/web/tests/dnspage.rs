// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the DNS Resolution & Censorship Check page. `fetch` is stubbed; no
//! request leaves the machine.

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

fn click_text(el: &web_sys::HtmlElement, sel: &str, label: &str) {
    let b = all(el, sel).into_iter().find(|b| text(b) == label).unwrap();
    b.click();
}

fn enter(el: &web_sys::HtmlElement, value: &str) {
    let input: web_sys::HtmlInputElement = el
        .query_selector(".dn-target")
        .unwrap()
        .unwrap()
        .unchecked_into();
    input.set_value(value);
    let ev = web_sys::Event::new("input").unwrap();
    input.dispatch_event(&ev).unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    let key = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    input.dispatch_event(&key).unwrap();
}

pub const DNS_JSON: &str = r#"{"domain":"riteshrana.engineer","resolver":"cloudflare",
"A":["198.51.100.20","198.51.100.21"],"AAAA":["2001:db8::20"],"CNAME":[],
"MX":["10 mx.example.net."],"TXT":["v=spf1 -all"],"NS":["ns1.example.net."],
"ttl":{"A":120,"AAAA":120,"CNAME":null,"MX":7200,"TXT":60,"NS":86400},"dnssec":DNSSEC}"#;

fn row(name: &str, ip: &str, protos: &str, ok: bool) -> String {
    let samples = if ok {
        "[11.0,12.0,13.0,14.0,15.0,15.0,16.0,17.0,18.0,19.0]"
    } else {
        "[null,null,null,null,null,null,null,null,null,null]"
    };
    let ms = if ok { "15.0" } else { "null" };
    format!(
        r#"{{"name":"{name}","ip":{ip},"protocols":{protos},"samples_ms":{samples},"ms":{ms},
        "answered":{ok},"validates":{v},"answers":["198.51.100.20"]}}"#,
        v = if ok { "true" } else { "null" }
    )
}

pub fn resolvers_json() -> String {
    format!(
        "[{},{},{},{},{}]",
        row("Cloudflare", r#""1.1.1.1""#, r#"["DoH","DoT"]"#, true),
        row("Google", r#""8.8.8.8""#, r#"["DoH","DoT"]"#, true),
        row("Quad9", r#""9.9.9.9""#, r#"["DoH","DoT"]"#, false),
        row("NextDNS", "null", r#"["DoH"]"#, true),
        row("OpenDNS", r#""208.67.222.222""#, r#"["UDP","DoH"]"#, true),
    )
}

pub const BULK: &str = r#"[{"ip":"198.51.100.20","country":"NL","asn":"AS64500 (Example)",
"location":"Amsterdam, NL","error":null,"org":"Example","network":null}]"#;

/// Logs every URL in `window.__calls` and answers the API routes after `ms`.
pub fn api(dnssec: &str, ms: u32) -> String {
    let dns = DNS_JSON.replace("DNSSEC", dnssec);
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (b, s) => new Promise(ok => setTimeout(() => ok(new Response(b, {{ status: s }})), {ms}));
            if (url.includes('/api/dns/')) return later({dns:?}, 200);
            if (url.includes('/api/resolvers/')) return later({res:?}, 200);
            if (url.includes('/api/bulk')) return later({BULK:?}, 200);
            return later('{{}}', 404);
        }}"#,
        res = resolvers_json()
    )
}

async fn settle(el: &web_sys::HtmlElement) {
    for _ in 0..40 {
        if text(el).contains("ANSWERED") && text(el).contains("Amsterdam") {
            break;
        }
        tick(25).await;
    }
    tick(30).await;
}

#[wasm_bindgen_test]
async fn dns_opens_and_fills_records_with_ttl() {
    reset_calls();
    let fetch = replace("fetch", &api("true", 5));
    let (el, handle) = mount(DNS, None);
    settle(&el).await;
    restore("fetch", fetch);
    let t = text(&el);
    let c = calls();
    assert!(
        c.iter()
            .any(|u| u.ends_with("/api/dns/riteshrana.engineer?resolver=cloudflare")),
        "{c:?}"
    );
    assert!(
        c.iter()
            .any(|u| u.ends_with("/api/resolvers/riteshrana.engineer")),
        "{c:?}"
    );
    assert!(t.contains("DNS RESOLUTION & CENSORSHIP CHECK"), "{t}");
    assert!(
        t.contains("198.51.100.20") && t.contains("198.51.100.21"),
        "{t}"
    );
    assert!(
        t.contains("10 mx.example.net.") && t.contains("7200"),
        "{t}"
    );
    assert!(
        t.contains("Amsterdam, NL"),
        "geo of the first A record: {t}"
    );
    assert!(t.contains("No records"), "CNAME is empty: {t}");
    assert!(t.contains("Server: Cloudflare 1.1.1.1 (default)"), "{t}");
    assert!(t.contains("Last Checked: Just now"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_signed_pill_and_status() {
    for (dnssec, pill, status) in [
        ("true", "DNSSEC VALID", "Signed"),
        ("false", "DNSSEC: UNSIGNED", "Unsigned"),
        ("null", "DNSSEC: NOT AVAILABLE", "not available"),
    ] {
        let fetch = replace("fetch", &api(dnssec, 5));
        let (el, handle) = mount(DNS, None);
        settle(&el).await;
        restore("fetch", fetch);
        let pill_el = el.query_selector(".dn-sec").unwrap().unwrap();
        assert!(pill_el.text_content().unwrap().contains(pill), "{dnssec}");
        let statuses: Vec<String> = all(&el, ".dn-rec-status").iter().map(text).collect();
        assert!(
            statuses.iter().any(|s| s == status),
            "{dnssec}: {statuses:?}"
        );
        drop(handle);
        el.remove();
    }
}

#[wasm_bindgen_test]
async fn dns_filter_shows_one_type() {
    let fetch = replace("fetch", &api("true", 5));
    let (el, handle) = mount(DNS, None);
    settle(&el).await;
    restore("fetch", fetch);
    click_text(&el, ".dn-filter", "MX");
    tick(30).await;
    let types: Vec<String> = all(&el, ".dn-rec-type").iter().map(text).collect();
    assert_eq!(types, ["MX"]);
    click_text(&el, ".dn-filter", "DNSSEC");
    tick(30).await;
    assert_eq!(
        all(&el, ".dn-rec-type").len(),
        6,
        "every record with its DNSSEC status"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn resolver_rows_show_measured_samples() {
    let fetch = replace("fetch", &api("true", 5));
    let (el, handle) = mount(DNS, None);
    settle(&el).await;
    restore("fetch", fetch);
    let rows = all(&el, ".dn-res-row");
    assert_eq!(rows.len(), 5);
    let cf = text(&rows[0]);
    assert!(
        cf.contains("Cloudflare") && cf.contains("1.1.1.1") && cf.contains("DoH / DoT"),
        "{cf}"
    );
    assert!(cf.contains("15ms") && cf.contains("ANSWERED"), "{cf}");
    assert_eq!(all(&rows[0], ".dn-bar").len(), 10);
    let q9 = text(&rows[2]);
    assert!(
        q9.contains("FAILED") && q9.contains("not available"),
        "{q9}"
    );
    assert!(text(&rows[4]).contains("UDP / DoH"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_uses_the_resolver_from_settings() {
    reset_calls();
    let fetch = replace("fetch", &api("true", 5));
    let (el, handle) = mount(DNS, Some("Quad9 9.9.9.9"));
    settle(&el).await;
    restore("fetch", fetch);
    assert!(
        calls().iter().any(|u| u.ends_with("?resolver=quad9")),
        "{:?}",
        calls()
    );
    assert!(text(&el).contains("Server: Quad9 9.9.9.9"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_enter_reruns_once() {
    let fetch = replace("fetch", &api("true", 40));
    let (el, handle) = mount(DNS, None);
    settle(&el).await;
    reset_calls();
    enter(&el, "example.org");
    enter(&el, "example.org");
    settle(&el).await;
    tick(100).await;
    restore("fetch", fetch);
    let c = calls();
    assert_eq!(
        c.iter()
            .filter(|u| u.contains("/api/dns/example.org"))
            .count(),
        1,
        "{c:?}"
    );
    assert_eq!(
        c.iter()
            .filter(|u| u.contains("/api/resolvers/example.org"))
            .count(),
        1,
        "{c:?}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn dns_shows_no_design_samples() {
    let fetch = replace("fetch", &api("true", 5));
    for tool in [DNS, CENSORSHIP] {
        let (el, handle) = mount(tool, None);
        settle(&el).await;
        let t = text(&el);
        for s in [
            "185.199.108.153",
            "2606:4700:3030::ac43:3842",
            "protonmail",
            "google-site-verification",
            "Cloudflare Anycast",
            "US Edge",
            "Direct Apex",
            "SFO (USA)",
            "LHR (UK)",
            "0/16",
            "SECURE",
            "TCP RST Injection",
            "Global Anycast",
        ] {
            assert!(!t.contains(s), "{tool}: design sample {s:?} shown");
        }
        drop(handle);
        el.remove();
    }
    restore("fetch", fetch);
}
