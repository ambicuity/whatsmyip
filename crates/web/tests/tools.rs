// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for the Phase 3b utility tools (IP Calculator, Bulk, Whois, ASN, MAC).

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::{AsnProfile, BulkItem, IpInfo, Whois};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::components::charts::{Spark, SparkVariant};
use web::components::fit::Refit;
use web::components::search::PendingInput;
use web::net::{self, NetError};
use web::pages::calc::{BulkCard, BulkState, CalcPage, rows as calc_rows};
use web::pages::research::{
    AsnCard, AsnState, LinksCard, MacCard, MacResult, MacState, Query, ResearchPage, Timings,
    WhoisCard, WhoisState,
};
use web::pages::values::pending_for;
use web::visitor::{Load, VisitorCtx};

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

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn host(style: &str) -> web_sys::HtmlElement {
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", style).unwrap();
    doc().body().unwrap().append_child(&el).unwrap();
    el
}

#[wasm_bindgen_test]
async fn post_json_reports_http_error() {
    let got = net::post_json::<serde_json::Value>("/no-such-api/bulk", "1.1.1.1").await;
    assert!(
        matches!(got, Err(NetError::Http { status, .. }) if status >= 400),
        "{got:?}"
    );
}

/// Sum of alpha over the canvas once it has drawn a frame.
async fn ink(samples: Vec<f64>) -> u64 {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:200px;height:46px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        view! { <Spark variant=SparkVariant::Mini samples=samples /> }
    });
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    for _ in 0..20 {
        if canvas.width() >= 200 {
            break;
        }
        tick(50).await;
    }
    tick(50).await;
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    let data = ctx.get_image_data(0.0, 0.0, w, h).unwrap().data();
    drop(handle);
    el.remove();
    data.iter().skip(3).step_by(4).map(|a| u64::from(*a)).sum()
}

#[wasm_bindgen_test]
async fn spark_mini_draws_samples() {
    assert!(
        ink(vec![0.2, 0.9, 0.4]).await > 0,
        "line drawn through samples"
    );
    assert_eq!(ink(Vec::new()).await, 0, "nothing to draw without samples");
}

#[wasm_bindgen_test]
fn pending_input_is_consumed_once() {
    let owner = Owner::new();
    owner.set();
    provide_context(PendingInput(RwSignal::new(Some((
        "MAC Lookup".to_string(),
        "02:00:00:00:00:01".to_string(),
    )))));
    assert_eq!(pending_for("Whois Search"), None, "other tools leave it");
    assert_eq!(
        pending_for("MAC Lookup").as_deref(),
        Some("02:00:00:00:00:01")
    );
    assert_eq!(pending_for("MAC Lookup"), None, "taken once");
}

fn london_visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo::new("81.2.69.142".into()))),
        latency_ms: RwSignal::new(None),
    }
}

/// Mounts a page with a visitor and an optional search input; returns host and handle.
fn mount_page(
    pending: Option<(&str, &str)>,
    page: impl FnOnce() -> AnyView + 'static,
) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let pending = pending.map(|(t, i)| (t.to_string(), i.to_string()));
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(PendingInput(RwSignal::new(pending)));
        provide_context(london_visitor());
        page()
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn input_value(el: &web_sys::HtmlElement, sel: &str) -> String {
    let i: web_sys::HtmlInputElement = el.query_selector(sel).unwrap().unwrap().unchecked_into();
    i.value()
}

fn type_into(el: &web_sys::HtmlElement, sel: &str, value: &str) {
    let i: web_sys::HtmlInputElement = el.query_selector(sel).unwrap().unwrap().unchecked_into();
    i.set_value(value);
    i.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

fn calc_page(tool: &'static str) -> impl FnOnce() -> AnyView {
    move || view! { <CalcPage tool=tool.to_string() /> }.into_any()
}

#[wasm_bindgen_test]
async fn calc_uses_visitor_ipv4_and_design_maths() {
    let (el, _h) = mount_page(None, calc_page("IP Calculator"));
    tick(30).await;
    assert_eq!(input_value(&el, ".cb-input"), "81.2.69.142");
    let t = text(&el);
    for want in [
        "255.255.255.0",
        "81.2.69.0",
        "81.2.69.255",
        "254 (Class A)",
        "0.0.0.255",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    assert!(
        el.query_selector("[data-part=calc].active")
            .unwrap()
            .is_some()
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn calc_invalid_ip_shows_invalid_tile() {
    let (el, _h) = mount_page(None, calc_page("IP Calculator"));
    tick(30).await;
    type_into(&el, ".cb-input", "300.1.1.1");
    tick(10).await;
    assert!(text(&el).contains("Enter a valid IPv4 address"));
    assert!(el.query_selector(".cb-input.invalid").unwrap().is_some());
    el.remove();
}

#[wasm_bindgen_test]
async fn calc_pending_input_sets_prefix() {
    let (el, _h) = mount_page(
        Some(("IP Calculator", "10.0.0.0/8")),
        calc_page("IP Calculator"),
    );
    tick(30).await;
    assert_eq!(
        input_value(&el, ".cb-input"),
        "10.0.0.0",
        "search input beats the visitor's IP"
    );
    assert!(text(&el).contains("16,777,214 (Class A)"));
    el.remove();
}

#[wasm_bindgen_test]
async fn bulk_empty_state_and_count() {
    let (el, _h) = mount_page(None, calc_page("Bulk IP Lookup"));
    tick(30).await;
    let t = text(&el);
    assert!(
        t.contains("No results yet. Paste IPs and analyze the batch."),
        "{t}"
    );
    assert!(t.contains("Analyze Batch (0 IPs detected)"));
    let area: web_sys::HtmlTextAreaElement = el
        .query_selector(".cb-batch")
        .unwrap()
        .unwrap()
        .unchecked_into();
    area.set_value("1.1.1.1, 8.8.8.8");
    area.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    tick(10).await;
    assert!(text(&el).contains("Analyze Batch (2 IPs detected)"));
    assert!(
        el.query_selector("[data-part=bulk].active")
            .unwrap()
            .is_some()
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn bulk_table_renders_preset_rows() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let _h = leptos::mount::mount_to(el.clone(), || {
        let state = BulkState::default();
        state.rows.set(calc_rows(vec![
            BulkItem {
                ip: "81.2.69.142".into(),
                country: Some("GB".into()),
                asn: Some("AS20712 (Andrews & Arnold Ltd)".into()),
                location: Some("London, England, United Kingdom".into()),
                error: None,
                org: Some("Andrews & Arnold Ltd".into()),
                network: Some("81.2.69.128/26".into()),
                city_source: None,
            },
            BulkItem {
                ip: "193.0.6.139".into(),
                country: Some("NL".into()),
                asn: Some("AS3333 (RIPE NCC)".into()),
                location: Some("Amsterdam, NL".into()),
                error: None,
                org: Some("RIPE NCC".into()),
                network: Some("193.0.0.0/21".into()),
                city_source: Some("dbip".into()),
            },
            BulkItem::failed("nope".into(), "Not a valid IP address".into()),
        ]));
        view! { <BulkCard state=state active=false /> }
    });
    tick(20).await;
    let t = text(&el);
    for want in [
        "GB",
        "London, England",
        "AS20712",
        "Andrews & Arnold Ltd",
        "81.2.69.128/26",
        "Amsterdam, NL (approximate)",
        "Not a valid IP address",
        "✓",
        "!",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    assert!(!t.contains("No results yet"));
    el.remove();
}

#[wasm_bindgen_test]
async fn calc_page_never_shows_design_samples() {
    let (el, _h) = mount_page(None, calc_page("Bulk IP Lookup"));
    tick(30).await;
    let t = text(&el);
    for sample in [
        "203.0.113.142",
        "Mountain View",
        "Cloudflare",
        "CleanBrowsing",
        "Zürich",
    ] {
        assert!(!t.contains(sample), "{sample}");
    }
    el.remove();
}

/// Mounts one card on its own (no visitor, no search input).
fn mount_card(card: impl FnOnce() -> AnyView + 'static) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), card);
    (el, handle)
}

fn research_page(tool: &'static str) -> impl FnOnce() -> AnyView {
    move || view! { <ResearchPage tool=tool.to_string() /> }.into_any()
}

fn record() -> Whois {
    Whois {
        domain: "example.com".into(),
        registrar: Some("RESERVED-Internet Assigned Numbers Authority".into()),
        created: Some("1995-08-14".into()),
        updated: None,
        expires: Some("2027-08-13".into()),
        status: vec![
            "client delete prohibited".into(),
            "client transfer prohibited".into(),
        ],
        nameservers: vec!["a.iana-servers.net".into(), "b.iana-servers.net".into()],
        dnssec: Some(true),
        registrant: Some("Redacted for privacy".into()),
    }
}

#[wasm_bindgen_test]
async fn whois_card_shows_record_and_ok_badge() {
    let (el, _h) = mount_card(|| {
        let state = WhoisState::default();
        state.query.set(Query::Done(record()));
        view! { <WhoisCard state=state active=true /> }.into_any()
    });
    tick(20).await;
    let t = text(&el);
    for want in [
        "RDAP Registry Record · example.com",
        "200 OK · VERIFIED",
        "client delete prohibited / client transfer prohibited",
        "RESERVED-Internet Assigned Numbers Authority",
        "1995-08-14",
        "2027-08-13",
        "a.iana-servers.net, b.iana-servers.net",
        "Redacted for privacy",
        "Signed",
        "Domain Name: EXAMPLE.COM",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn whois_failure_badge_not_ok() {
    let (el, _h) = mount_card(|| {
        let state = WhoisState::default();
        state.query.set(Query::Failed {
            status: Some(503),
            message: "The registry did not answer.".into(),
        });
        view! { <WhoisCard state=state active=true /> }.into_any()
    });
    tick(20).await;
    let t = text(&el);
    assert!(!t.contains("200 OK"), "{t}");
    assert!(t.contains("503 · FAILED") && t.contains("The registry did not answer."));
    assert!(
        el.query_selector("[data-part=whois] [data-action=retry]")
            .unwrap()
            .is_some()
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn asn_card_from_profile() {
    let (el, _h) = mount_card(|| {
        let state = AsnState::default();
        state.query.set(Query::Done(AsnProfile {
            asn: "AS1221".into(),
            name: "Telstra Pty Ltd".into(),
            prefixes_v4: 1842,
            prefixes_v6: 12,
            ipv4_addresses: 14_800_000,
            announced_v4: Some(1900),
            announced_v6: Some(30),
        }));
        view! { <AsnCard state=state active=true /> }.into_any()
    });
    tick(20).await;
    let t = text(&el);
    for want in [
        "AS1221 · TELSTRA PTY LTD",
        "Announced Prefixes:IPv4: 1,900 prefixes  |  IPv6: 30 prefixes",
        "~14.8M IPv4 addresses",
        "GeoLite2 ASN",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    assert!(
        el.query_selector("[data-part=asn].active")
            .unwrap()
            .is_some()
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn mac_local_needs_no_request() {
    let (el, _h) = mount_page(None, research_page("MAC Lookup"));
    tick(20).await;
    type_into(&el, "[data-part=mac] input", "02:00:5e:10:00:01");
    let btn: web_sys::HtmlElement = el
        .query_selector("[data-part=mac] [data-action=lookup]")
        .unwrap()
        .unwrap()
        .unchecked_into();
    btn.click();
    tick(10).await;
    let t = text(&el);
    assert!(t.contains("Locally Administered (Randomized)"), "{t}");
    assert!(t.contains("PRIVATE / RANDOM") && t.contains("Randomized by device (privacy MAC)"));
    assert!(t.contains("curl -s whatsmyip.riteshrana.engineer/api/mac/02:00:5E:10:00:01"));
    el.remove();
}

#[wasm_bindgen_test]
async fn links_avg_na_before_queries() {
    let (el, _h) = mount_page(None, research_page("MAC Lookup"));
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("Query Latency (Avg: not available)"), "{t}");
    for want in ["MaxMind GeoLite2", "RDAP (IANA bootstrap)", "IEEE MA-L"] {
        assert!(t.contains(want), "{want}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn research_page_never_shows_design_samples() {
    let (el, _h) = mount_page(None, research_page("Whois Search"));
    tick(30).await;
    let t = text(&el);
    for sample in [
        "riteshrana.engineer · ",
        "Cloudflare, Inc.",
        "2023-11-14",
        "Privacy Protected",
        "3C:D9:2B",
        "742",
        "Avg: 22ms",
        "Updated 1 hr ago",
        "Routeviews",
        "Tier-1",
    ] {
        assert!(!t.contains(sample), "{sample} in {t}");
    }
    assert!(t.contains("Enter a domain and query its registry record."));
    el.remove();
}

#[wasm_bindgen_test]
async fn mac_unregistered_text() {
    let (el, _h) = mount_card(|| {
        let state = MacState::default();
        let facts = shared::macfacts::facts("00:00:0c:12:34:56").unwrap();
        state.result.set(MacResult::Global(
            facts,
            Query::Failed {
                status: Some(404),
                message: "Not found".into(),
            },
        ));
        view! { <MacCard state=state active=false /> }.into_any()
    });
    tick(20).await;
    let t = text(&el);
    for want in [
        "IEEE OUI Registration Result · Unregistered OUI",
        "NOT IN REGISTRY",
        "Not in IEEE registry",
        "Assignment Date: not available",
        "00:00:0C:00:00:00 to 00:00:0C:FF:FF:FF",
    ] {
        assert!(t.contains(want), "{want} in {t}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn bulk_results_ask_the_page_to_refit() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let fired = RwSignal::new(0u32);
    let state = BulkState::default();
    let _h = leptos::mount::mount_to(el.clone(), move || {
        let refit = Refit::new();
        provide_context(refit);
        Effect::new(move |_| {
            refit.track();
            fired.update(|n| *n += 1);
        });
        view! { <BulkCard state=state active=false /> }
    });
    tick(20).await;
    let before = fired.get_untracked();
    state.rows.set(calc_rows(vec![BulkItem::failed(
        "x".into(),
        "Not a valid IP address".into(),
    )]));
    tick(20).await;
    assert!(
        fired.get_untracked() > before,
        "rows changed but no refit was asked for"
    );
    el.remove();
}

/// Canvas ink inside `el` (sum of alpha), once the canvas has its size.
async fn canvas_ink(el: &web_sys::HtmlElement) -> u64 {
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    for _ in 0..20 {
        if canvas.width() >= 100 {
            break;
        }
        tick(50).await;
    }
    tick(80).await;
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    let data = ctx.get_image_data(0.0, 0.0, w, h).unwrap().data();
    data.iter().skip(3).step_by(4).map(|a| u64::from(*a)).sum()
}

#[wasm_bindgen_test]
async fn latency_chart_draws_millisecond_timings() {
    // Tests load no stylesheet; give the chart box its design height.
    let style = doc().create_element("style").unwrap();
    style.set_text_content(Some(".rs-spark{height:46px;position:relative}"));
    doc().head().unwrap().append_child(&style).unwrap();
    let (el, _h) = mount_card(|| {
        let timings = Timings(RwSignal::new(vec![120.0, 340.0, 80.0]));
        view! { <LinksCard timings=timings /> }.into_any()
    });
    assert!(
        canvas_ink(&el).await > 0,
        "query timings in ms must show on the chart"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn bulk_clear_drops_the_answer_in_flight() {
    let (el, _h) = mount_card(|| {
        let state = BulkState::default();
        state.batch.set("1.1.1.1".into());
        state.run();
        // Clear while the request is out.
        state.batch.set(String::new());
        state.rows.set(Vec::new());
        state.cancel();
        view! { <BulkCard state=state active=false /> }.into_any()
    });
    tick(300).await;
    let t = text(&el);
    assert!(
        t.contains("No results yet. Paste IPs and analyze the batch."),
        "{t}"
    );
    assert!(
        el.query_selector("[data-action=retry]").unwrap().is_none(),
        "old answer shown: {t}"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn whois_newer_query_wins() {
    let (el, _h) = mount_card(|| {
        let state = WhoisState::default();
        state.input.set("example.com".into());
        state.run();
        state.input.set("not a domain".into());
        state.run();
        view! { <WhoisCard state=state active=true /> }.into_any()
    });
    tick(300).await;
    let t = text(&el);
    assert!(
        t.contains("Enter a domain such as example.com."),
        "older answer replaced the newer: {t}"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn asn_newer_query_wins() {
    let (el, _h) = mount_card(|| {
        let state = AsnState::default();
        state.input.set("AS3333".into());
        state.run();
        state.input.set("nope".into());
        state.run();
        view! { <AsnCard state=state active=true /> }.into_any()
    });
    tick(300).await;
    let t = text(&el);
    assert!(
        t.contains("Enter a public AS number, such as AS3333."),
        "{t}"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn mac_newer_query_wins() {
    let (el, _h) = mount_card(|| {
        let state = MacState::default();
        state.input.set("00:00:0c:12:34:56".into());
        state.run();
        state.input.set("zz".into());
        state.run();
        view! { <MacCard state=state active=true /> }.into_any()
    });
    tick(300).await;
    let t = text(&el);
    assert!(t.contains("Invalid Address"), "{t}");
    el.remove();
}

#[wasm_bindgen_test]
async fn mac_multicast_and_broadcast_stay_local() {
    for (mac, head) in [
        ("01:00:5e:00:00:fb", "Multicast / Group Address"),
        ("33:33:00:00:00:01", "Multicast / Group Address"),
        ("ff:ff:ff:ff:ff:ff", "Broadcast Address"),
    ] {
        let (el, _h) = mount_card(move || {
            let state = MacState::default();
            state.input.set(mac.into());
            state.run();
            assert!(
                matches!(state.result.get_untracked(), MacResult::Multicast(_)),
                "{mac} must not be sent to the API"
            );
            view! { <MacCard state=state active=true /> }.into_any()
        });
        tick(20).await;
        let t = text(&el);
        assert!(t.contains(head), "{mac}: {t}");
        assert!(
            !t.contains("Randomized") && !t.contains("Unregistered OUI"),
            "{mac}: {t}"
        );
        el.remove();
    }
}

#[wasm_bindgen_test]
async fn search_while_on_the_tool_applies_at_once() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let pending = RwSignal::new(None::<(String, String)>);
    let _h = leptos::mount::mount_to(el.clone(), move || {
        provide_context(PendingInput(pending));
        provide_context(london_visitor());
        view! { <ResearchPage tool="MAC Lookup".to_string() /> }
    });
    tick(30).await;
    pending.set(Some(("MAC Lookup".into(), "02:00:5e:10:00:01".into())));
    tick(30).await;
    assert_eq!(
        input_value(&el, "[data-part=mac] input"),
        "02:00:5e:10:00:01"
    );
    assert!(text(&el).contains("Locally Administered (Randomized)"));
    assert_eq!(pending.get_untracked(), None, "taken once");
    el.remove();
}

#[wasm_bindgen_test]
async fn asn_card_without_ripestat_says_not_available() {
    let (el, _h) = mount_card(|| {
        let state = AsnState::default();
        state.query.set(Query::Done(AsnProfile {
            asn: "AS1221".into(),
            name: "Telstra Pty Ltd".into(),
            prefixes_v4: 1842,
            prefixes_v6: 12,
            ipv4_addresses: 14_800_000,
            announced_v4: None,
            announced_v6: None,
        }));
        view! { <AsnCard state=state active=true /> }.into_any()
    });
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("Announced Prefixes:not available"), "{t}");
    assert!(!t.contains("blocks"), "{t}");
    el.remove();
}
