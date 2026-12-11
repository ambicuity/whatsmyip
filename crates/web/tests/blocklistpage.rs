// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the IP Blocklist Check card (`/api/blocklist`). `fetch` is stubbed.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web::pages::security::{BLOCKLIST, CHECKLIST, INVISIBILITY, SecurityPage};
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

fn reset_calls() {
    js_sys::Reflect::set(&window(), &"__calls".into(), &js_sys::Array::new()).unwrap();
}

fn mount(tool: &'static str) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px;position:relative")
        .unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = slot.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(VisitorCtx {
            info: RwSignal::new(Load::Ready(IpInfo::new("81.2.69.142".into()))),
            latency_ms: RwSignal::new(None),
        });
        out.set(Some(provide_results()));
        view! { <SecurityPage tool=tool.to_string() /> }
    });
    let results = slot.take().unwrap();
    (el, handle, results)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn part(el: &web_sys::HtmlElement, name: &str) -> String {
    el.query_selector(&format!("[data-part='{name}']"))
        .unwrap()
        .map(|p| p.text_content().unwrap_or_default())
        .unwrap_or_default()
}

fn list(name: &str, zone: &str, state: &str) -> String {
    format!(r#"{{"name":"{name}","zone":"{zone}","state":"{state}"}}"#)
}

fn network(name: &str, zone: &str, state: &str) -> String {
    format!(r#"{{"name":"{name}","zone":"{zone}","state":"{state}","tier":"network"}}"#)
}

/// SpamCop lists the visitor when `listed`; Manitu never answers. UCEPROTECT L2 (network-wide)
/// lists them, L3 has them clean, Korea Services does not answer.
fn report(listed: bool) -> String {
    let spamcop = if listed { "listed" } else { "clean" };
    let lists = [
        list("Spamhaus ZEN", "zen.spamhaus.org", "clean"),
        list("SpamCop", "bl.spamcop.net", spamcop),
        list("Barracuda BRBL", "b.barracudacentral.org", "clean"),
        list("CBL", "cbl.abuseat.org", "clean"),
        list("PSBL", "psbl.surriel.com", "clean"),
        list("UCEPROTECT L1", "dnsbl-1.uceprotect.net", "clean"),
        list("DroneBL", "dnsbl.dronebl.org", "clean"),
        list("Mailspike", "bl.mailspike.net", "clean"),
        list("s5h", "all.s5h.net", "clean"),
        list("Manitu", "ix.dnsbl.manitu.net", "no_answer"),
        network("UCEPROTECT L2", "dnsbl-2.uceprotect.net", "listed"),
        network("UCEPROTECT L3", "dnsbl-3.uceprotect.net", "clean"),
        network("Korea Services", "korea.services.net", "no_answer"),
    ];
    format!(
        r#"{{"ip":"81.2.69.142","lists":[{}],"listed":{},"answered":9}}"#,
        lists.join(","),
        u8::from(listed)
    )
}

fn api(body: &str, ms: u32) -> String {
    format!(
        r#"(input) => {{
            const url = typeof input === 'string' ? input : input.url;
            window.__calls = (window.__calls || []).concat([url]);
            const later = (b, s) => new Promise(ok => setTimeout(() => ok(new Response(b, {{ status: s }})), {ms}));
            if (url.includes('/api/blocklist/')) return later({body:?}, 200);
            return later('{{}}', 404);
        }}"#
    )
}

async fn settle(el: &web_sys::HtmlElement) {
    for _ in 0..80 {
        let card = part(el, "blocklist");
        if ["CLEAR ON", "LISTED ON", "NO LIST ANSWERED"]
            .iter()
            .any(|v| card.contains(v))
        {
            break;
        }
        tick(25).await;
    }
    tick(30).await;
}

fn blocklist_calls() -> usize {
    calls()
        .iter()
        .filter(|c| c.contains("/api/blocklist/"))
        .count()
}

#[wasm_bindgen_test]
async fn blocklist_runs_only_on_its_tool() {
    reset_calls();
    let fetch = replace("fetch", &api(&report(false), 5));
    let (el, handle, _) = mount(INVISIBILITY);
    tick(200).await;
    assert_eq!(blocklist_calls(), 0, "{:?}", calls());
    assert!(part(&el, "blocklist").contains("NOT RUN"));
    drop(handle);
    el.remove();
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    let c = calls();
    assert!(
        c.iter().any(|u| u.ends_with("/api/blocklist/81.2.69.142")),
        "{c:?}"
    );
    assert_eq!(blocklist_calls(), 1);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn blocklist_counts_answered_lists() {
    let fetch = replace("fetch", &api(&report(true), 5));
    let (el, handle, results) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    let card = part(&el, "blocklist");
    assert!(card.contains("1 / 9"), "{card}");
    assert!(card.contains("LISTED ON 1 OF 9"), "{card}");
    assert!(card.contains("SpamCop[LISTED]"), "{card}");
    assert!(card.contains("Spamhaus ZEN[CLEAN]"), "{card}");
    assert!(
        !card.contains("Manitu"),
        "a list that did not answer is not shown: {card}"
    );
    assert!(
        card.find("SpamCop").unwrap() < card.find("Spamhaus").unwrap(),
        "listed first"
    );
    let bar = part(&el, "summary");
    assert!(
        bar.contains("Blocklist Status: 1/9 Listed (89% Clean)"),
        "{bar}"
    );
    let s = results.security.get_untracked().unwrap();
    assert_eq!(s.blocklists, Some((8, 9)), "(clean, answered)");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn clean_result_passes_the_checklist_item() {
    let fetch = replace("fetch", &api(&report(false), 5));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    assert!(part(&el, "blocklist").contains("CLEAR ON 9 LISTS"));
    assert!(part(&el, "summary").contains("0/9 Listed (100% Clean)"));
    let t = text(&el);
    assert!(t.contains("Zero Blocklist Triggers (100% Clean)"));
    assert!(
        !t.contains("Zero Blocklist Triggers (100% Clean) (not tested)"),
        "{t}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn blocklist_recheck_sends_one_request() {
    let fetch = replace("fetch", &api(&report(false), 60));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    reset_calls();
    let b: web_sys::HtmlElement = el
        .query_selector(".sc-recheck")
        .unwrap()
        .unwrap()
        .unchecked_into();
    b.click();
    b.click();
    tick(20).await;
    assert!(part(&el, "blocklist").contains("Checking…"));
    settle(&el).await;
    tick(100).await;
    restore("fetch", fetch);
    assert_eq!(blocklist_calls(), 1, "{:?}", calls());
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn blocklist_shows_no_design_samples() {
    let fetch = replace("fetch", &api(&report(false), 5));
    for tool in [BLOCKLIST, CHECKLIST] {
        let (el, handle, _) = mount(tool);
        settle(&el).await;
        let t = text(&el);
        for s in [
            "124",
            "AbuseIPDB",
            "Project Honey Pot",
            "[0 Reports]",
            "WHITELISTED",
        ] {
            assert!(!t.contains(s), "{tool}: design sample {s:?}");
        }
        drop(handle);
        el.remove();
    }
    restore("fetch", fetch);
}

#[wasm_bindgen_test]
async fn failed_recheck_does_not_keep_old_lists() {
    let fetch = replace("fetch", &api(&report(true), 5));
    let (el, handle, results) = mount(BLOCKLIST);
    settle(&el).await;
    assert!(part(&el, "blocklist").contains("SpamCop"));
    restore("fetch", fetch);
    let busy = r#"{"error":{"code":"busy","message":"Checks are busy, try again shortly"}}"#;
    let fetch = replace(
        "fetch",
        &format!(
            r#"(input) => {{
                const url = typeof input === 'string' ? input : input.url;
                return new Promise(ok => setTimeout(() => ok(new Response({busy:?}, {{ status: 503 }})), 5));
            }}"#
        ),
    );
    let b: web_sys::HtmlElement = el
        .query_selector(".sc-recheck")
        .unwrap()
        .unwrap()
        .unchecked_into();
    b.click();
    tick(200).await;
    restore("fetch", fetch);
    let card = part(&el, "blocklist");
    assert!(card.contains("busy"), "{card}");
    assert!(!card.contains("SpamCop"), "stale rows: {card}");
    assert!(!card.contains("1 / 9"), "stale gauge: {card}");
    assert!(text(&el).contains("Blocklist Status: not available"));
    assert_eq!(
        results
            .security
            .with_untracked(|s| s.as_ref().and_then(|s| s.blocklists)),
        None
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn network_wide_lists_are_shown_apart_and_not_counted() {
    let fetch = replace("fetch", &api(&report(false), 5));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    let card = part(&el, "blocklist");
    assert!(card.contains("CLEAR ON 9 LISTS"), "{card}");
    assert!(card.contains("9 lists answered of 10 asked."), "{card}");
    let main = part(&el, "blocklist-listings");
    assert!(!main.contains("UCEPROTECT L2"), "{main}");
    let wide = part(&el, "blocklist-network");
    assert!(
        wide.contains("Network-wide lists (do not affect the result)"),
        "{wide}"
    );
    assert!(wide.contains("UCEPROTECT L2[LISTED]"), "{wide}");
    assert!(wide.contains("UCEPROTECT L3[CLEAN]"), "{wide}");
    assert!(
        !wide.contains("Korea Services"),
        "no answer is not shown: {wide}"
    );
    assert!(
        card.find("Spamhaus ZEN").unwrap() < card.find("Network-wide").unwrap(),
        "{card}"
    );
    assert!(part(&el, "summary").contains("0/9 Listed (100% Clean)"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn network_block_is_absent_when_no_network_list_answered() {
    let lists = [
        list("SpamCop", "bl.spamcop.net", "clean"),
        network("Korea Services", "korea.services.net", "no_answer"),
    ];
    let body = format!(
        r#"{{"ip":"81.2.69.142","lists":[{}],"listed":0,"answered":1}}"#,
        lists.join(",")
    );
    let fetch = replace("fetch", &api(&body, 5));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    let card = part(&el, "blocklist");
    assert!(card.contains("1 lists answered of 1 asked."), "{card}");
    assert!(!card.contains("Network-wide"), "{card}");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn a_spamhaus_policy_listing_is_explained_and_not_counted() {
    let lists = [
        list("Spamhaus ZEN", "zen.spamhaus.org", "policy"),
        list("SpamCop", "bl.spamcop.net", "clean"),
    ];
    let body = format!(
        r#"{{"ip":"81.2.69.142","lists":[{}],"listed":0,"answered":2}}"#,
        lists.join(",")
    );
    let fetch = replace("fetch", &api(&body, 5));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    let card = part(&el, "blocklist");
    assert!(card.contains("CLEAR ON 2 LISTS"), "{card}");
    let main = part(&el, "blocklist-listings");
    assert!(main.contains("Spamhaus ZEN[POLICY]"), "{main}");
    assert!(!main.contains("Spamhaus ZEN[CLEAN]"), "{main}");
    assert!(!main.contains("Spamhaus ZEN[LISTED]"), "{main}");
    assert!(
        card.contains(
            "Policy listing: this address range is not expected to send mail directly. Normal for home connections."
        ),
        "{card}"
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn no_policy_note_without_a_policy_listing() {
    let fetch = replace("fetch", &api(&report(false), 5));
    let (el, handle, _) = mount(BLOCKLIST);
    settle(&el).await;
    restore("fetch", fetch);
    assert!(!part(&el, "blocklist").contains("Policy listing"));
    drop(handle);
    el.remove();
}
