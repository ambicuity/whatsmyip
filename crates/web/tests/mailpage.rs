// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Email Header Analyzer. `fetch` is replaced by a spy that records
//! every call: Analyze must make none, Look up exactly one.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::research::MailPage;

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

const INFO: &str = r#"{"ip":"81.2.69.142","ipv6":null,"asn":"AS20712 (Andrews & Arnold Ltd)","asn_number":20712,"org":"Andrews & Arnold Ltd","location":null,"city":"London","region":null,"country":"United Kingdom","country_code":"GB","lat":null,"lng":null,"timezone":null,"privacy":null,"latency_ms":null}"#;

/// Records every URL; `/api/ip/` answers [`INFO`], anything else 400.
fn spy() -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (r) => new Promise(ok => setTimeout(() => ok(r), 5));
            if (url.includes('/api/ip/')) return later(new Response({INFO:?}, {{ status: 200 }}));
            return later(new Response('{{"error":{{"code":"x","message":"nope"}}}}', {{ status: 400 }}));
        }}"#
    )
}

const GMAIL: &str = "Delivered-To: alice@example.com
Received: by 2002:a05:6a10:1234:b0:5c1:aaaa:bbbb with SMTP id x12csp123456pxb;
        Tue, 8 Dec 2026 10:00:05 -0800 (PST)
Received: from mail-sor-f41.google.com (mail-sor-f41.google.com. [209.85.220.41])
        by mx.google.com with SMTPS id a1sor123456pfb;
        Tue, 08 Dec 2026 10:00:04 -0800 (PST)
Authentication-Results: mx.google.com;
       dkim=pass header.i=@sender.example;
       spf=pass smtp.mailfrom=bob@sender.example;
       dmarc=fail (p=NONE) header.from=sender.example
Received: from [192.168.1.20] (host.example.net. [81.2.69.142])
        by smtp.sender.example with ESMTPSA id abc123;
        Tue, 08 Dec 2026 17:59:58 +0000
From: Bob <bob@sender.example>
Subject: Lunch on Friday?
";

fn mount() -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    let handle = leptos::mount::mount_to(el.clone(), || view! { <MailPage /> });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn paste(el: &web_sys::HtmlElement, value: &str) {
    let t: web_sys::HtmlTextAreaElement = el
        .query_selector("[data-part='mail'] textarea")
        .unwrap()
        .expect("header box")
        .unchecked_into();
    t.set_value(value);
    t.dispatch_event(&web_sys::Event::new("input").unwrap())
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

fn rows(el: &web_sys::HtmlElement) -> Vec<String> {
    let rows = el
        .query_selector_all("[data-part='mail-hops'] .cb-tr")
        .unwrap();
    (0..rows.length())
        .filter_map(|i| rows.item(i).and_then(|n| n.text_content()))
        .collect()
}

#[wasm_bindgen_test]
async fn analyze_fills_the_table_and_makes_no_request() {
    reset_calls();
    let fetch = replace("fetch", &spy());
    let (el, handle) = mount();
    assert!(text(&el).contains("Your headers stay in this browser."));
    paste(&el, GMAIL);
    click(&el, "[data-action='analyze']");
    tick(150).await;
    let sent = calls();
    restore("fetch", fetch);
    assert!(sent.is_empty(), "Analyze sent {sent:?}");
    let r = rows(&el);
    assert_eq!(r.len(), 3, "{r:?}");
    assert!(
        r[0].starts_with("1[192.168.1.20] [81.2.69.142]smtp.sender.example"),
        "{r:?}"
    );
    assert!(r[0].ends_with("2026-12-08 17:59:58not available"), "{r:?}");
    assert!(r[1].ends_with("2026-12-08 18:00:046 s"), "{r:?}");
    let t = text(&el);
    for want in [
        "Hops3",
        "Total delay7 s",
        "SPFpass",
        "DKIMpass",
        "DMARCfail",
    ] {
        assert!(t.contains(want), "{want}: {t}");
    }
    assert!(t.contains("Lunch on Friday?"), "{t}");
    let origin = el
        .query_selector("[data-part='mail-result'] .mt-ip")
        .unwrap()
        .unwrap();
    assert_eq!(origin.text_content().unwrap(), "81.2.69.142");
    assert!(
        t.contains("First public address in the oldest Received line: 81.2.69.142"),
        "{t}"
    );
    assert!(
        t.contains("The sender's servers write this line; it can be forged."),
        "{t}"
    );
    assert!(!t.contains("Originating IP"), "{t}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn look_up_makes_exactly_one_request_for_the_origin() {
    reset_calls();
    let fetch = replace("fetch", &spy());
    let (el, handle) = mount();
    paste(&el, GMAIL);
    click(&el, "[data-action='analyze']");
    tick(50).await;
    assert!(calls().is_empty());
    click(&el, "[data-action='mail-lookup']");
    for _ in 0..40 {
        if text(&el).contains("AS20712") {
            break;
        }
        tick(25).await;
    }
    let sent = calls();
    restore("fetch", fetch);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].ends_with("/api/ip/81.2.69.142"), "{sent:?}");
    let found = el
        .query_selector("[data-part='mail-lookup']")
        .unwrap()
        .unwrap();
    assert_eq!(
        found.text_content().unwrap(),
        "AS20712 (Andrews & Arnold Ltd) · London · United Kingdom"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn pasted_html_is_shown_as_text() {
    reset_calls();
    let fetch = replace("fetch", &spy());
    let (el, handle) = mount();
    let hostile = "Received: from <b id=\"pwn1\">bold</b> ([81.2.69.142]) by <img id=\"pwn2\" src=x onerror=\"window.__xss=1\"> with <script>window.__xss=2</script>; Tue, 08 Dec 2026 17:59:58 +0000\nSubject: <i id=\"pwn3\">hi</i><svg onload=\"window.__xss=3\"></svg>\n";
    paste(&el, hostile);
    click(&el, "[data-action='analyze']");
    tick(150).await;
    restore("fetch", fetch);
    assert!(calls().is_empty(), "{:?}", calls());
    // The page's own icons are SVG; none may come from the paste.
    let result = el
        .query_selector("[data-part='mail-result']")
        .unwrap()
        .expect("a result");
    for tag in [
        "b",
        "img",
        "script",
        "i",
        "[onload]",
        "[onerror]",
        "#pwn1",
        "#pwn2",
        "#pwn3",
    ] {
        assert!(
            result.query_selector(tag).unwrap().is_none(),
            "an element was made from the paste: {tag}"
        );
    }
    let t = result.text_content().unwrap();
    assert!(t.contains("<b id=\"pwn1\">bold</b>"), "{t}");
    assert!(
        t.contains("<i id=\"pwn3\">hi</i><svg onload=\"window.__xss=3\"></svg>"),
        "{t}"
    );
    assert!(
        js_sys::Reflect::get(&window(), &"__xss".into())
            .unwrap()
            .is_undefined(),
        "no script ran"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn oversized_or_headerless_input_is_refused_without_a_request() {
    reset_calls();
    let fetch = replace("fetch", &spy());
    let (el, handle) = mount();
    paste(
        &el,
        &"Received: from a by b; x\n".repeat(300 * 1024 / 25 + 1),
    );
    click(&el, "[data-action='analyze']");
    tick(100).await;
    assert!(
        text(&el).contains("That is too long to be an email header."),
        "{}",
        text(&el)
    );
    paste(&el, "<html><body>Not a header</body></html>");
    click(&el, "[data-action='analyze']");
    tick(100).await;
    assert!(
        text(&el).contains("No Received lines were found."),
        "{}",
        text(&el)
    );
    restore("fetch", fetch);
    assert!(calls().is_empty(), "{:?}", calls());
    drop(handle);
    el.remove();
}
