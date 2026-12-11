// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the SSL / TLS Checker page (`/api/tls`). `fetch` is stubbed; no request
//! leaves the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::security::TlsPage;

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

/// Logs every URL; `/api/tls/{host}` answers `body`, anything else a 400.
fn api(host: &str, body: &str) -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (r) => new Promise(ok => setTimeout(() => ok(r), 5));
            if (url.includes('/api/tls/{host}')) return later(new Response({body:?}, {{ status: 200 }}));
            return later(new Response('{{"error":{{"code":"x","message":"nope"}}}}', {{ status: 400 }}));
        }}"#
    )
}

/// A report: `trusted`, `trust_error`, `name_matches`, `days_left`.
fn report(trusted: bool, error: Option<&str>, matches: bool, days: i64) -> String {
    let err = error.map_or("null".to_string(), |e| format!("{e:?}"));
    format!(
        r#"{{"host":"site.example","ip":"198.51.100.40","port":443,"protocol":"TLSv1.3",
"cipher":"TLS13_AES_128_GCM_SHA256","alpn":"h2","trusted":{trusted},"trust_error":{err},
"name_matches":{matches},"days_left":{days},"chain":[
{{"subject":"CN=site.example","issuer":"CN=Test CA <b>bold</b>","sans":["site.example","*.site.example"],
"not_before":"2026-01-01","not_after":"2027-01-01","serial":"0a:1b","signature":"ecdsa-with-SHA256","key":"EC P-256"}},
{{"subject":"CN=Test CA <b>bold</b>","issuer":"CN=Test Root","sans":[],
"not_before":"2025-01-01","not_after":"2035-01-01","serial":"01","signature":"ecdsa-with-SHA256","key":"EC P-384"}}]}}"#
    )
}

fn mount() -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), || view! { <TlsPage /> });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn type_host(el: &web_sys::HtmlElement, value: &str) {
    let i: web_sys::HtmlInputElement = el
        .query_selector("[data-part='tls'] input")
        .unwrap()
        .expect("host input")
        .unchecked_into();
    i.set_value(value);
    i.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

fn pick_port(el: &web_sys::HtmlElement, port: &str) {
    let s: web_sys::HtmlSelectElement = el
        .query_selector("[data-part='tls'] select")
        .unwrap()
        .expect("port select")
        .unchecked_into();
    s.set_value(port);
    s.dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
}

fn run(el: &web_sys::HtmlElement) {
    let b: web_sys::HtmlElement = el
        .query_selector("[data-action='tls']")
        .unwrap()
        .expect("run button")
        .unchecked_into();
    b.click();
}

async fn settle(el: &web_sys::HtmlElement, until: &str) {
    for _ in 0..40 {
        if text(el).contains(until) {
            break;
        }
        tick(25).await;
    }
}

fn verdict(el: &web_sys::HtmlElement) -> String {
    el.query_selector("[data-part='verdict']")
        .unwrap()
        .and_then(|n| n.text_content())
        .unwrap_or_default()
}

/// Mounts, checks `site.example` against `body`, and returns the page and the verdict.
async fn check(body: String) -> (web_sys::HtmlElement, impl Drop, String) {
    reset_calls();
    let fetch = replace("fetch", &api("site.example", &body));
    let (el, handle) = mount();
    type_host(&el, "site.example");
    run(&el);
    settle(&el, "198.51.100.40").await;
    restore("fetch", fetch);
    let v = verdict(&el);
    (el, handle, v)
}

#[wasm_bindgen_test]
async fn nothing_is_sent_until_run() {
    reset_calls();
    let fetch = replace("fetch", &api("site.example", &report(true, None, true, 80)));
    let (el, handle) = mount();
    type_host(&el, "site.example");
    pick_port(&el, "993");
    tick(150).await;
    assert!(text(&el).contains("SSL / TLS CHECKER"), "{}", text(&el));
    assert!(
        calls().iter().all(|c| !c.contains("/api/tls")),
        "{:?}",
        calls()
    );
    run(&el);
    settle(&el, "198.51.100.40").await;
    restore("fetch", fetch);
    let sent = calls();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].ends_with("/api/tls/site.example?port=993"),
        "{sent:?}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn a_valid_certificate_shows_days_left_and_the_chain() {
    let (el, handle, v) = check(report(true, None, true, 80)).await;
    assert_eq!(v, "VALID · 80 days left");
    let rows = el.query_selector_all("[data-part='chain'] .cb-tr").unwrap();
    assert_eq!(rows.length(), 2);
    let first = rows.item(0).unwrap().text_content().unwrap();
    for part in ["CN=site.example", "2026-01-01", "2027-01-01"] {
        assert!(first.contains(part), "{first}");
    }
    let t = text(&el);
    for part in [
        "TLSv1.3",
        "TLS13_AES_128_GCM_SHA256",
        "h2",
        "site.example, *.site.example",
    ] {
        assert!(t.contains(part), "{part}: {t}");
    }
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn fourteen_days_or_fewer_reads_expires_soon() {
    let (el, handle, v) = check(report(true, None, true, 14)).await;
    assert_eq!(v, "EXPIRES SOON · 14 days");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_expired_certificate_says_how_long_ago() {
    let body = report(false, Some("certificate has expired"), true, -3);
    let (el, handle, v) = check(body).await;
    assert_eq!(v, "EXPIRED 3 days ago");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn a_wrong_name_reads_name_mismatch() {
    let body = report(
        false,
        Some("certificate is not valid for this name"),
        false,
        80,
    );
    let (el, handle, v) = check(body).await;
    assert_eq!(v, "NAME MISMATCH");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_untrusted_chain_gives_the_reason() {
    let body = report(false, Some("issuer is not trusted"), true, 80);
    let (el, handle, v) = check(body).await;
    assert_eq!(v, "NOT TRUSTED: issuer is not trusted");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_unreadable_certificate_reads_not_available() {
    // The verifier may have said yes, but nothing readable was described: never a mismatch.
    for days in [r#""days_left":null,"#, ""] {
        let body = report(true, None, false, 0).replace(r#""days_left":0,"#, days);
        assert_ne!(body, report(true, None, false, 0), "the stub changed");
        let (el, handle, v) = check(body).await;
        assert_eq!(v, "not available: the certificate could not be read");
        let t = text(&el);
        assert!(!t.contains("MISMATCH") && !t.contains("days"), "{t}");
        drop(handle);
        el.remove();
    }
}

#[wasm_bindgen_test]
async fn certificate_text_is_shown_as_text() {
    let (el, handle, _) = check(report(true, None, true, 80)).await;
    assert!(
        el.query_selector("b").unwrap().is_none(),
        "markup was rendered"
    );
    assert!(
        text(&el).contains("CN=Test CA <b>bold</b>"),
        "{}",
        text(&el)
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_error_from_the_server_is_shown() {
    reset_calls();
    let fetch = replace("fetch", &api("site.example", &report(true, None, true, 80)));
    let (el, handle) = mount();
    type_host(&el, "other.example");
    run(&el);
    settle(&el, "nope").await;
    restore("fetch", fetch);
    assert!(text(&el).contains("nope"), "{}", text(&el));
    drop(handle);
    el.remove();
}
