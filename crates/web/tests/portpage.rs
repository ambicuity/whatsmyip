// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Port Check page (`/api/port`). `fetch` is stubbed; no request leaves
//! the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::security::PortsPage;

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

const REPORT: &str = r#"{"ip":"81.2.69.142","ports":[
{"port":80,"state":"open","service":"HTTP"},
{"port":443,"state":"closed","service":"HTTPS"},
{"port":8080,"state":"filtered","service":"HTTP alternate"},
{"port":8443,"state":"unknown","service":null}]}"#;

/// Logs every URL; `/api/port` answers [`REPORT`].
fn api() -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (r) => new Promise(ok => setTimeout(() => ok(r), 5));
            if (url.includes('/api/port')) return later(new Response({REPORT:?}, {{ status: 200 }}));
            return later(new Response('{{"error":{{"code":"x","message":"nope"}}}}', {{ status: 400 }}));
        }}"#
    )
}

fn mount() -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), || view! { <PortsPage /> });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn field(el: &web_sys::HtmlElement) -> web_sys::HtmlInputElement {
    el.query_selector("[data-part='ports'] input")
        .unwrap()
        .expect("ports input")
        .unchecked_into()
}

fn type_ports(el: &web_sys::HtmlElement, value: &str) {
    let i = field(el);
    i.set_value(value);
    i.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

fn click(el: &web_sys::HtmlElement, selector: &str) {
    let b: web_sys::HtmlElement = el
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("{selector}"))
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

#[wasm_bindgen_test]
async fn presets_fill_the_field_and_nothing_is_sent_until_run() {
    reset_calls();
    let fetch = replace("fetch", &api());
    let (el, handle) = mount();
    click(&el, "[data-preset='Remote']");
    tick(30).await;
    assert_eq!(field(&el).value(), "22, 3389, 5900");
    click(&el, "[data-preset='Web']");
    tick(100).await;
    assert_eq!(field(&el).value(), "80, 443, 8080, 8443");
    assert!(
        calls().iter().all(|c| !c.contains("/api/port")),
        "{:?}",
        calls()
    );
    let t = text(&el);
    for label in ["Web", "Remote", "Mail", "Games"] {
        assert!(t.contains(label), "{label}: {t}");
    }
    restore("fetch", fetch);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn a_report_lists_each_port_with_its_state() {
    reset_calls();
    let fetch = replace("fetch", &api());
    let (el, handle) = mount();
    click(&el, "[data-preset='Web']");
    click(&el, "[data-action='ports']");
    settle(&el, "81.2.69.142").await;
    restore("fetch", fetch);
    let sent = calls();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].ends_with("/api/port?ports=80,443,8080,8443"),
        "{sent:?}"
    );
    let rows = el
        .query_selector_all("[data-part='port-rows'] .cb-tr")
        .unwrap();
    let rows: Vec<String> = (0..rows.length())
        .filter_map(|i| rows.item(i).and_then(|n| n.text_content()))
        .collect();
    assert_eq!(
        rows,
        [
            "80HTTPopen",
            "443HTTPSclosed",
            "8080HTTP alternatefiltered",
            "8443not availablenot available",
        ],
        "{rows:?}"
    );
    let t = text(&el);
    assert!(
        t.contains("open means our server could connect to this port on your public address."),
        "{t}"
    );
    assert!(
        t.contains("Some hosting providers block outbound mail ports; a filtered result on 25, 465 or 587 can come from our side."),
        "{t}"
    );
    let ip = el
        .query_selector(".mt-ip")
        .unwrap()
        .expect("masked address");
    assert_eq!(ip.text_content().unwrap(), "81.2.69.142");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_invalid_list_shows_the_validators_message_and_sends_nothing() {
    reset_calls();
    let fetch = replace("fetch", &api());
    let (el, handle) = mount();
    for (input, message) in [
        ("80, abc", "Not a valid port (1 to 65535)"),
        (
            "1 2 3 4 5 6 7 8 9 10 11",
            "Not a valid port list: at most 10 ports",
        ),
        ("   ", "Nothing was given"),
    ] {
        type_ports(&el, input);
        click(&el, "[data-action='ports']");
        tick(60).await;
        assert!(text(&el).contains(message), "{input}: {}", text(&el));
    }
    restore("fetch", fetch);
    assert!(calls().is_empty(), "{:?}", calls());
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn an_error_from_the_server_is_shown() {
    reset_calls();
    let fetch = replace(
        "fetch",
        r#"(input) => {
            window.__calls = (window.__calls || []).concat([String(input.url || input)]);
            return Promise.resolve(new Response('{"error":{"code":"invalid_input","message":"Port Check needs a public IPv4 address"}}', { status: 400 }));
        }"#,
    );
    let (el, handle) = mount();
    type_ports(&el, "443");
    click(&el, "[data-action='ports']");
    settle(&el, "public IPv4").await;
    restore("fetch", fetch);
    assert!(
        text(&el).contains("Port Check needs a public IPv4 address"),
        "{}",
        text(&el)
    );
    drop(handle);
    el.remove();
}
