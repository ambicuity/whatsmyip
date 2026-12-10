// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Ping Test page (`/api/ping`). `fetch` is stubbed; no request leaves
//! the machine.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::mtr::PingPage;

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

/// Logs every URL; `/api/ping/` answers with the body for the first matching target.
fn api(answers: &[(&str, &str)]) -> String {
    let cases: String = answers
        .iter()
        .map(|(target, body)| {
            format!(
                "if (url.includes('/api/ping/{target}')) return later(new Response({body:?}, {{ status: 200 }}));"
            )
        })
        .collect();
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (r) => new Promise(ok => setTimeout(() => ok(r), 5));
            {cases}
            return later(new Response('{{"error":{{"code":"x","message":"nope"}}}}', {{ status: 400 }}));
        }}"#
    )
}

const REACHED: &str = r#"{"target":"one.example","ip":"198.51.100.20","sent":5,"recv":4,
"loss_pct":20.0,"best_ms":4.1,"avg_ms":4.27,"worst_ms":4.6,"stdev_ms":0.21,"reached":true}"#;

const SILENT: &str = r#"{"target":"quiet.example","ip":"198.51.100.30","sent":5,"recv":0,
"loss_pct":100.0,"best_ms":null,"avg_ms":null,"worst_ms":null,"stdev_ms":null,"reached":false}"#;

fn mount() -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), || view! { <PingPage /> });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn input(el: &web_sys::HtmlElement) -> web_sys::HtmlInputElement {
    el.query_selector("[data-part='ping'] input")
        .unwrap()
        .expect("ping input")
        .unchecked_into()
}

fn type_target(el: &web_sys::HtmlElement, value: &str) {
    let i = input(el);
    i.set_value(value);
    i.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

fn run(el: &web_sys::HtmlElement) {
    let b: web_sys::HtmlElement = el
        .query_selector("[data-action='ping']")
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

fn tiles(el: &web_sys::HtmlElement) -> Vec<String> {
    let list = el.query_selector_all(".cb-tile").unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i).and_then(|n| n.text_content()))
        .collect()
}

#[wasm_bindgen_test]
async fn nothing_is_sent_until_run() {
    reset_calls();
    let fetch = replace("fetch", &api(&[("one.example", REACHED)]));
    let (el, handle) = mount();
    type_target(&el, "one.example");
    tick(150).await;
    let t = text(&el);
    assert!(t.contains("PING"), "{t}");
    assert!(
        calls().iter().all(|c| !c.contains("/api/ping")),
        "{:?}",
        calls()
    );
    drop(handle);
    el.remove();
    restore("fetch", fetch);
}

#[wasm_bindgen_test]
async fn a_reached_target_fills_five_tiles() {
    reset_calls();
    let fetch = replace("fetch", &api(&[("one.example", REACHED)]));
    let (el, handle) = mount();
    type_target(&el, "one.example");
    run(&el);
    settle(&el, "198.51.100.20").await;
    restore("fetch", fetch);
    let sent = calls();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].ends_with("/api/ping/one.example?count=5"),
        "{sent:?}"
    );
    let got = tiles(&el);
    assert_eq!(
        got,
        [
            "Sent / Received5 / 4",
            "Loss20.0%",
            "Best4.1 ms",
            "Average4.3 ms",
            "Worst ± stdev4.6 ms ± 0.2",
        ],
        "{got:?}"
    );
    assert!(!text(&el).contains("No reply"), "{}", text(&el));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn a_silent_target_says_it_may_block_ping() {
    reset_calls();
    let fetch = replace("fetch", &api(&[("quiet.example", SILENT)]));
    let (el, handle) = mount();
    type_target(&el, "quiet.example");
    let enter = web_sys::KeyboardEventInit::new();
    enter.set_key("Enter");
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &enter).unwrap();
    input(&el).dispatch_event(&ev).unwrap();
    settle(&el, "No reply").await;
    restore("fetch", fetch);
    let t = text(&el);
    assert!(
        t.contains("No reply from the target (it may block ping)"),
        "{t}"
    );
    let got = tiles(&el);
    assert_eq!(got[0], "Sent / Received5 / 0", "{got:?}");
    assert_eq!(got[1], "Loss100.0%", "{got:?}");
    assert!(
        got[2..].iter().all(|t| t.contains("not available")),
        "{got:?}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn results_are_kept_per_target_and_errors_shown() {
    reset_calls();
    let fetch = replace(
        "fetch",
        &api(&[("one.example", REACHED), ("quiet.example", SILENT)]),
    );
    let (el, handle) = mount();
    type_target(&el, "one.example");
    run(&el);
    settle(&el, "198.51.100.20").await;
    type_target(&el, "quiet.example");
    run(&el);
    settle(&el, "No reply").await;
    type_target(&el, "One.Example");
    tick(30).await;
    assert!(text(&el).contains("198.51.100.20"), "kept: {}", text(&el));
    assert_eq!(
        calls().len(),
        2,
        "switching back sends nothing: {:?}",
        calls()
    );
    type_target(&el, "bad.example");
    run(&el);
    settle(&el, "nope").await;
    restore("fetch", fetch);
    assert!(text(&el).contains("nope"), "{}", text(&el));
    drop(handle);
    el.remove();
}
