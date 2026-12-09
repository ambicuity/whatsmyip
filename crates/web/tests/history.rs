// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Snapshot History, the floating buttons and the Diagnostic Report.
//! Run with `cargo test -p web --target wasm32-unknown-unknown --test history`.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use shared::settings::Settings;
use shared::snapshot::{self, KEY, SnapData, Snapshot};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::pages::snapshots::SnapshotsPage;
use web::snapshots::{SnapshotCtx, provide_snapshots};
use web::theme::{Theme, ThemeCtx};
use web::visitor::{Load, ResultsCtx, VisitorCtx, WebrtcRun, provide_results};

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

fn storage() -> web_sys::Storage {
    web_sys::window().unwrap().local_storage().unwrap().unwrap()
}

fn host() -> web_sys::HtmlElement {
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", "width:1280px;position:relative")
        .unwrap();
    doc.body().unwrap().append_child(&el).unwrap();
    el
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn button(el: &web_sys::HtmlElement, label: &str) -> web_sys::HtmlElement {
    let list = el.query_selector_all("button").unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i))
        .map(|n| n.unchecked_into::<web_sys::HtmlElement>())
        .find(|b| b.text_content().unwrap_or_default().contains(label))
        .unwrap_or_else(|| panic!("no button {label}"))
}

fn info(ip: &str) -> IpInfo {
    IpInfo {
        country: Some("United Kingdom".into()),
        ..IpInfo::new(ip.into())
    }
}

fn snap(id: &str, ts: f64, ip: &str, pinned: bool) -> Snapshot {
    Snapshot {
        id: id.into(),
        ts,
        ts2: ts,
        name: String::new(),
        pinned,
        data: SnapData {
            ip: snapshot::ip_group(&info(ip)),
            ..SnapData::default()
        },
    }
}

struct World {
    el: web_sys::HtmlElement,
    visitor: VisitorCtx,
    snaps: SnapshotCtx,
    settings: RwSignal<Settings>,
    results: ResultsCtx,
}

/// Mounts the page with a fresh visitor (Loading) and `history` as given.
fn mount(stored: Option<&str>, history: bool) -> (World, impl Drop + use<>) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    match stored {
        Some(s) => storage().set_item(KEY, s).unwrap(),
        None => storage().remove_item(KEY).unwrap(),
    }
    let el = host();
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = slot.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        let settings = RwSignal::new(Settings {
            history,
            ..Settings::default()
        });
        provide_context(ThemeCtx {
            settings,
            effective: Memo::new(|_| Theme::Dark),
        });
        let visitor = VisitorCtx {
            info: RwSignal::new(Load::Loading),
            latency_ms: RwSignal::new(None),
        };
        provide_context(visitor);
        let results = provide_results();
        let snaps = provide_snapshots();
        out.set(Some((visitor, snaps, settings, results)));
        view! { <SnapshotsPage /> }
    });
    let (visitor, snaps, settings, results) = slot.take().unwrap();
    let world = World {
        el,
        visitor,
        snaps,
        settings,
        results,
    };
    (world, handle)
}

fn done<H>(w: World, handle: H) {
    drop(handle);
    w.el.remove();
    storage().remove_item(KEY).unwrap();
}

#[wasm_bindgen_test]
async fn snapshots_empty_without_storage() {
    let (w, h) = mount(None, true);
    tick(20).await;
    let t = text(&w.el);
    assert!(
        t.contains("No snapshots yet. Save one to start tracking changes."),
        "{t}"
    );
    assert!(t.contains("No snapshot selected."));
    assert!(t.contains("SNAPSHOTS · 0"));
    assert!(t.contains("Dashboard/Advanced Tools/Snapshot History"));
    assert!(!t.contains("203.0.113.142") && !t.contains("172.56.21.84"));
    done(w, h);
}

#[wasm_bindgen_test]
async fn visit_records_once_and_extends() {
    let (w, h) = mount(None, true);
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(30).await;
    let first = w.snaps.list.get_untracked();
    assert_eq!(first.len(), 1);
    assert_eq!(w.snaps.visit.get_untracked(), Some(first[0].id.clone()));
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(30).await;
    let again = w.snaps.list.get_untracked();
    assert_eq!(again.len(), 1);
    assert!(
        again[0].ts2 > first[0].ts2,
        "{} vs {}",
        again[0].ts2,
        first[0].ts2
    );
    let stored = snapshot::from_json(&storage().get_item(KEY).unwrap().unwrap());
    assert_eq!(stored, again);
    assert!(text(&w.el).contains("This visit"));
    done(w, h);
}

#[wasm_bindgen_test]
async fn save_now_prepends() {
    let stored = snapshot::to_json(&[snap("s1", 1.0e12, "81.2.69.142", false)]);
    let (w, h) = mount(Some(&stored), false);
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(20).await;
    assert_eq!(
        w.snaps.list.get_untracked().len(),
        1,
        "history off: no auto-record"
    );
    button(&w.el, "Save snapshot now").click();
    tick(20).await;
    let list = w.snaps.list.get_untracked();
    assert_eq!(list.len(), 2);
    assert_ne!(list[0].id, "s1");
    assert!(text(&w.el).contains("Saved"));
    done(w, h);
}

#[wasm_bindgen_test]
async fn pin_survives_trim() {
    let mut all: Vec<Snapshot> = (0..snapshot::MAX)
        .map(|i| snap(&format!("s{i}"), 1.0e12 - i as f64, "81.2.69.142", false))
        .collect();
    all[snapshot::MAX - 1].pinned = true;
    let (w, h) = mount(Some(&snapshot::to_json(&all)), false);
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(20).await;
    button(&w.el, "Save snapshot now").click();
    tick(20).await;
    let list = w.snaps.list.get_untracked();
    assert_eq!(list.len(), snapshot::MAX);
    assert!(
        list.iter()
            .any(|s| s.id == format!("s{}", snapshot::MAX - 1))
    );
    assert!(
        !list
            .iter()
            .any(|s| s.id == format!("s{}", snapshot::MAX - 2))
    );
    done(w, h);
}

#[wasm_bindgen_test]
async fn corrupt_storage_renders_empty() {
    let (w, h) = mount(Some("{not json"), true);
    tick(20).await;
    let t = text(&w.el);
    assert!(t.contains("No snapshots yet."), "{t}");
    done(w, h);
}

#[wasm_bindgen_test]
async fn compare_shows_changed_ip() {
    let stored = snapshot::to_json(&[
        snap("s2", 1.0e12 + 3.6e6, "81.2.69.160", false),
        snap("s1", 1.0e12, "81.2.69.142", false),
    ]);
    let (w, h) = mount(Some(&stored), false);
    tick(20).await;
    let t = text(&w.el);
    assert!(t.contains("1 field changed since"), "{t}");
    assert!(t.contains("IP changed") && t.contains("Comparing"));
    assert!(w.el.query_selector(".sn-row.del").unwrap().is_some());
    assert!(w.el.query_selector(".sn-row.add").unwrap().is_some());
    assert!(t.contains("Not run in this snapshot"));
    done(w, h);
}

#[wasm_bindgen_test]
async fn history_off_records_nothing() {
    let (w, h) = mount(None, false);
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(30).await;
    assert!(w.snaps.list.get_untracked().is_empty());
    assert!(storage().get_item(KEY).unwrap().is_none());
    assert!(text(&w.el).contains("Auto-record off"));
    button(&w.el, "Auto-record off").click();
    tick(30).await;
    assert!(w.settings.get_untracked().history);
    assert_eq!(
        w.snaps.list.get_untracked().len(),
        1,
        "turning it on records this visit"
    );
    done(w, h);
}

// ---- Floating buttons and Diagnostic Report ----

use web::components::fabs::Fabs;
use web::components::report::{ReportCtx, ReportPanel, provide_report};
use web::pages::dashboard::DrawerCtx;

struct App {
    el: web_sys::HtmlElement,
    settings: RwSignal<Settings>,
    report: ReportCtx,
    results: ResultsCtx,
}

fn mount_app(ready: bool) -> (App, impl Drop + use<>) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host();
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = slot.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        let settings = RwSignal::new(Settings::default());
        let theme = ThemeCtx {
            settings,
            effective: Memo::new(|_| Theme::Dark),
        };
        provide_context(theme);
        provide_context(DrawerCtx(RwSignal::new(false)));
        let load = if ready {
            Load::Ready(info("81.2.69.142"))
        } else {
            Load::Loading
        };
        provide_context(VisitorCtx {
            info: RwSignal::new(load),
            latency_ms: RwSignal::new(None),
        });
        let results = provide_results();
        let report = provide_report();
        web::shortcuts::install(theme);
        out.set(Some((settings, report, results)));
        view! { <Fabs /> <ReportPanel /> }
    });
    let (settings, report, results) = slot.take().unwrap();
    (
        App {
            el,
            settings,
            report,
            results,
        },
        handle,
    )
}

fn key(k: &str) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(k);
    init.set_bubbles(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    web_sys::window().unwrap().dispatch_event(&ev).unwrap();
}

fn by_title(el: &web_sys::HtmlElement, title: &str) -> web_sys::HtmlElement {
    el.query_selector(&format!("button[title='{title}']"))
        .unwrap()
        .unwrap_or_else(|| panic!("no button titled {title}"))
        .unchecked_into()
}

fn dialog(el: &web_sys::HtmlElement) -> Option<web_sys::Element> {
    el.query_selector("[role='dialog']").unwrap()
}

fn open_report(app: &App) {
    by_title(&app.el, "Share diagnostic report").click();
}

fn ip_filter() -> String {
    let doc = web_sys::window().unwrap().document().unwrap();
    let html: web_sys::HtmlElement = doc.document_element().unwrap().unchecked_into();
    html.style().get_property_value("--ip-filter").unwrap()
}

/// Streamer mode must blur addresses: every IP element's CSS reads
/// `filter: var(--ip-filter, none)`, so the theme has to set that variable.
#[wasm_bindgen_test]
async fn hide_ip_sets_the_blur_filter() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host();
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = slot.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        out.set(Some(web::theme::provide_theme()));
        view! { <span></span> }
    });
    let theme = slot.take().unwrap();
    theme.settings.update(|s| s.blur_ip = true);
    tick(10).await;
    assert_eq!(ip_filter(), "blur(7px)");
    theme.settings.update(|s| s.blur_ip = false);
    tick(10).await;
    assert_eq!(ip_filter(), "none");
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn fabs_privacy_toggles_blur() {
    let (app, h) = mount_app(true);
    tick(10).await;
    by_title(&app.el, "Hide IP addresses").click();
    tick(10).await;
    assert!(app.settings.get_untracked().blur_ip);
    by_title(&app.el, "Show IP addresses").click();
    tick(10).await;
    assert!(!app.settings.get_untracked().blur_ip);
    drop(h);
    app.el.remove();
}

#[wasm_bindgen_test]
async fn r_opens_report_and_esc_closes() {
    let (app, h) = mount_app(true);
    tick(10).await;
    assert!(dialog(&app.el).is_none());
    key("r");
    tick(20).await;
    assert!(dialog(&app.el).is_some());
    let active = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .active_element()
        .unwrap();
    assert_eq!(active.get_attribute("title").as_deref(), Some("Close"));
    key("Escape");
    tick(20).await;
    assert!(dialog(&app.el).is_none());
    assert!(app.report.0.get_untracked().is_none());
    drop(h);
    app.el.remove();
}

fn chip(el: &web_sys::HtmlElement, label: &str) -> web_sys::HtmlButtonElement {
    let list = el.query_selector_all(".rp-chip").unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i))
        .map(|n| n.unchecked_into::<web_sys::HtmlButtonElement>())
        .find(|b| b.text_content().unwrap_or_default().starts_with(label))
        .unwrap_or_else(|| panic!("no chip {label}"))
}

#[wasm_bindgen_test]
async fn report_lists_only_available_sections() {
    let (app, h) = mount_app(true);
    open_report(&app);
    tick(20).await;
    let t = text(&app.el);
    assert!(t.contains("2 of 2 completed tests selected"), "{t}");
    assert!(!chip(&app.el, "IP Infos").disabled());
    assert!(!chip(&app.el, "Browser Information").disabled());
    for name in [
        "Speed Test",
        "WebRTC Leak Test",
        "Ad & Tracker Blocking Test",
        "In-depth DNS Leak Test",
        "MTR Test",
    ] {
        let c = chip(&app.el, name);
        assert!(c.disabled(), "{name} should be disabled");
        assert!(c.text_content().unwrap().contains("(not tested)"));
    }
    drop(h);
    app.el.remove();
}

#[wasm_bindgen_test]
async fn report_mask_hides_ip_in_preview() {
    let (app, h) = mount_app(true);
    open_report(&app);
    tick(20).await;
    button(&app.el, "Preview shared content").click();
    tick(10).await;
    let pre = || {
        app.el
            .query_selector(".rp-json")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap()
    };
    assert!(pre().contains("81.2.69.142"), "{}", pre());
    button(&app.el, "Mask IP tails").click();
    tick(10).await;
    assert!(
        pre().contains("81.2.69.xxx") && !pre().contains("81.2.69.142"),
        "{}",
        pre()
    );
    assert!(pre().contains("\"tool\": \"whatsmyip.riteshrana.engineer\""));
    drop(h);
    app.el.remove();
}

fn swap_fetch(js: &str) -> wasm_bindgen::JsValue {
    let w: wasm_bindgen::JsValue = web_sys::window().unwrap().into();
    let orig = js_sys::Reflect::get(&w, &"fetch".into()).unwrap();
    let make = js_sys::Function::new_with_args("orig", &format!("return ({js});"));
    let new = make.call1(&wasm_bindgen::JsValue::NULL, &orig).unwrap();
    js_sys::Reflect::set(&w, &"fetch".into(), &new).unwrap();
    orig
}

fn unswap_fetch(orig: wasm_bindgen::JsValue) {
    let w: wasm_bindgen::JsValue = web_sys::window().unwrap().into();
    js_sys::Reflect::set(&w, &"fetch".into(), &orig).unwrap();
}

fn posted() -> Option<String> {
    js_sys::Reflect::get(&web_sys::window().unwrap(), &"__posted".into())
        .unwrap()
        .as_string()
}

/// `POST /api/report` answers `status` with `body`, keeping what was sent in `__posted`.
fn stub_report_post(status: u16, body: &str) -> wasm_bindgen::JsValue {
    js_sys::Reflect::set(
        &web_sys::window().unwrap(),
        &"__posted".into(),
        &wasm_bindgen::JsValue::UNDEFINED,
    )
    .unwrap();
    swap_fetch(&format!(
        r#"function(input, init) {{
            const url = typeof input === "string" ? input : input.url;
            if (!url.endsWith("/api/report")) return orig.apply(window, arguments);
            return (typeof input === "string" ? Promise.resolve(init && init.body) : input.text()).then(b => {{
                window.__posted = b;
                return new Response({body:?}, {{status: {status}, headers: {{"content-type": "application/json"}}}});
            }});
        }}"#
    ))
}

#[wasm_bindgen_test]
async fn share_link_posts_the_masked_report_and_shows_the_link() {
    let orig = stub_report_post(
        200,
        r#"{"id":"aZ09bY18cX","expires":"2026-12-09T12:15:00Z"}"#,
    );
    let (app, h) = mount_app(true);
    open_report(&app);
    tick(20).await;
    button(&app.el, "Mask IP tails").click();
    tick(10).await;
    button(&app.el, "Create Share Link").click();
    tick(150).await;
    let chosen = app
        .el
        .query_selector(".rp-expire select")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlSelectElement>()
        .value();
    let sent: serde_json::Value = serde_json::from_str(&posted().expect("posted")).unwrap();
    assert_eq!(
        sent["ttl_s"].as_u64(),
        shared::report::ttl_of(&chosen).map(u64::from),
        "{chosen}"
    );
    assert_eq!(sent["report"]["tool"], "whatsmyip.riteshrana.engineer");
    let raw = sent.to_string();
    assert!(
        !raw.contains("81.2.69.142") && raw.contains("81.2.69.xxx"),
        "{raw}"
    );
    let t = text(&app.el);
    assert!(
        t.contains("https://whatsmyip.riteshrana.engineer/r/aZ09bY18cX"),
        "{t}"
    );
    assert!(t.contains(&format!("xpires in {chosen}")), "{t}");
    // Changing what is shared drops the old link.
    button(&app.el, "Mask IP tails").click();
    tick(10).await;
    assert!(!text(&app.el).contains("/r/aZ09bY18cX"));
    assert!(text(&app.el).contains("Create Share Link"));
    drop(h);
    app.el.remove();
    unswap_fetch(orig);
}

#[wasm_bindgen_test]
async fn share_link_failure_is_shown_in_place() {
    let orig = stub_report_post(
        429,
        r#"{"error":{"code":"rate_limited","message":"Too many requests; try again shortly"}}"#,
    );
    let (app, h) = mount_app(true);
    open_report(&app);
    tick(20).await;
    button(&app.el, "Create Share Link").click();
    tick(150).await;
    let t = text(&app.el);
    assert!(t.contains("Too many requests; try again shortly"), "{t}");
    assert!(!t.contains("/r/"), "{t}");
    drop(h);
    app.el.remove();
    unswap_fetch(orig);
}

#[wasm_bindgen_test]
async fn download_noop_when_none_selected() {
    let (app, h) = mount_app(true);
    // Count object URLs and keep anchor clicks from downloading or navigating.
    let install = js_sys::Function::new_no_args(
        "window.__dl = 0; window.__orig = [URL.createObjectURL, HTMLAnchorElement.prototype.click];\
         URL.createObjectURL = function (b) { window.__dl += 1; return window.__orig[0].call(URL, b); };\
         HTMLAnchorElement.prototype.click = function () {};",
    );
    let restore = js_sys::Function::new_no_args(
        "URL.createObjectURL = window.__orig[0]; HTMLAnchorElement.prototype.click = window.__orig[1];",
    );
    install.call0(&wasm_bindgen::JsValue::NULL).unwrap();
    let count = || {
        js_sys::Reflect::get(&web_sys::window().unwrap(), &"__dl".into())
            .unwrap()
            .as_f64()
            .unwrap_or(0.0)
    };
    open_report(&app);
    tick(20).await;
    let before = count();
    chip(&app.el, "IP Infos").click();
    chip(&app.el, "Browser Information").click();
    tick(10).await;
    assert!(text(&app.el).contains("0 of 2 completed tests selected"));
    button(&app.el, "Download JSON").click();
    tick(10).await;
    assert_eq!(count(), before, "nothing selected: no file");
    chip(&app.el, "IP Infos").click();
    tick(10).await;
    button(&app.el, "Download JSON").click();
    tick(10).await;
    assert_eq!(
        count(),
        before + 1.0,
        "control: one file once something is selected"
    );
    restore.call0(&wasm_bindgen::JsValue::NULL).unwrap();
    drop(h);
    app.el.remove();
}

// ---- Phase 3d: connectivity, WebRTC and speed results ----

fn conn_result() -> shared::results::ConnResult {
    shared::results::ConnResult {
        v4: Some("81.2.69.142".into()),
        v6: None,
        rtt: shared::netstats::LatencyStats {
            median: Some(12.0),
            min: Some(10.0),
            jitter: Some(1.5),
            loss_pct: Some(0.0),
        },
        handshake_ms: Some(30.0),
        dns_ms: None,
        protocol: Some("h2".into()),
        udp: Some(true),
        reachable: (3, 3),
    }
}

fn webrtc_run() -> WebrtcRun {
    let parse = |s: &str| shared::webrtc::parse(s).unwrap();
    WebrtcRun {
        candidates: vec![
            parse("candidate:1 1 udp 2122260223 2d1c-uuid.local 54321 typ host"),
            parse("candidate:2 1 udp 1686052607 81.2.69.160 61000 typ srflx raddr 0.0.0.0 rport 0"),
        ],
        stun_rtt_ms: Some(24.0),
    }
}

fn speed_result() -> shared::results::SpeedResult {
    shared::results::SpeedResult {
        down_mbps: 88.4,
        up_mbps: 21.7,
        ping_ms: 14.0,
        samples: vec![0.5, 1.0],
        jitter_ms: Some(2.0),
        loss_pct: Some(0.0),
        bufferbloat: Some("A".into()),
        server: Some("ipv4.whatsmyip.riteshrana.engineer".into()),
    }
}

#[wasm_bindgen_test]
async fn snapshot_records_connectivity_webrtc_speed() {
    let (w, h) = mount(None, true);
    w.visitor.info.set(Load::Ready(info("81.2.69.142")));
    tick(30).await;
    w.results.connectivity.set(Some(conn_result()));
    w.results.webrtc.set(Some(webrtc_run()));
    w.results.speed.set(Some(speed_result()));
    tick(30).await;
    let list = w.snaps.list.get_untracked();
    assert_eq!(list.len(), 1, "same visit, one snapshot");
    let d = &list[0].data;
    let rows = |g: &[snapshot::Group]| format!("{g:?}");
    assert!(
        rows(&d.conn).contains("Reachable") && rows(&d.conn).contains("3/3 endpoints"),
        "{:?}",
        d.conn
    );
    assert!(
        rows(&d.webrtc).contains("81.2.69.160") && rows(&d.webrtc).contains("24 ms"),
        "{:?}",
        d.webrtc
    );
    assert!(
        rows(&d.webrtc).contains("2d1c-uuid.local"),
        "{:?}",
        d.webrtc
    );
    assert!(
        format!("{:?}", d.speed).contains("88.4 Mbps"),
        "{:?}",
        d.speed
    );
    let stored = snapshot::from_json(&storage().get_item(KEY).unwrap().unwrap());
    assert_eq!(stored[0].data, *d, "persisted");
    done(w, h);
}

async fn preview(app: &App) -> String {
    button(&app.el, "Preview shared content").click();
    tick(10).await;
    app.el
        .query_selector(".rp-json")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap()
}

#[wasm_bindgen_test]
async fn report_offers_network_connectivity() {
    let (app, h) = mount_app(true);
    app.results.connectivity.set(Some(conn_result()));
    open_report(&app);
    tick(20).await;
    let c = chip(&app.el, "Network Connectivity");
    assert!(!c.disabled(), "offered once Connectivity ran");
    tick(10).await;
    let pre = preview(&app).await;
    assert!(pre.contains("\"Network Connectivity\""), "{pre}");
    assert!(pre.contains("\"udp_stun\": \"Reachable\""), "{pre}");
    drop(h);
    app.el.remove();
}

#[wasm_bindgen_test]
async fn report_masks_candidate_ips() {
    let (app, h) = mount_app(true);
    app.results.webrtc.set(Some(webrtc_run()));
    app.results.leak.set(Some(shared::webrtc::verdict(
        &webrtc_run().candidates,
        &["81.2.69.142".parse().unwrap()],
    )));
    open_report(&app);
    tick(20).await;
    let pre = preview(&app).await;
    tick(10).await;
    assert!(pre.contains("81.2.69.160"), "candidate listed: {pre}");
    button(&app.el, "Mask IP tails").click();
    tick(10).await;
    let masked = app
        .el
        .query_selector(".rp-json")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        masked.contains("81.2.69.xxx") && !masked.contains("81.2.69.160"),
        "{masked}"
    );
    drop(h);
    app.el.remove();
}

// ---- Shared report viewer ----

use web::pages::report_view::ReportView;

fn stub_report_get(status: u16, body: &str) -> wasm_bindgen::JsValue {
    swap_fetch(&format!(
        r#"function(input) {{
            const url = typeof input === "string" ? input : input.url;
            window.__got = url;
            return Promise.resolve(new Response({body:?}, {{status: {status}, headers: {{"content-type": "application/json"}}}}));
        }}"#
    ))
}

fn mount_view(id: &'static str) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let doc = web_sys::window().unwrap().document().unwrap();
    let el: web_sys::HtmlElement = doc.create_element("div").unwrap().unchecked_into();
    doc.body().unwrap().append_child(&el).unwrap();
    let h = leptos::mount::mount_to(
        el.clone(),
        move || view! { <ReportView id=id.to_string() /> },
    );
    (el, h)
}

#[wasm_bindgen_test]
async fn viewer_shows_the_report_as_text() {
    let orig = stub_report_get(
        200,
        r#"{"tool":"whatsmyip.riteshrana.engineer","results":{"Note":"<img src=x onerror=alert(1)>"}}"#,
    );
    let (el, h) = mount_view("aZ09bY18cX");
    tick(150).await;
    let got = js_sys::Reflect::get(&web_sys::window().unwrap(), &"__got".into())
        .unwrap()
        .as_string()
        .unwrap();
    assert!(got.ends_with("/api/report/aZ09bY18cX"), "{got}");
    let t = text(&el);
    assert!(
        t.contains("\"tool\": \"whatsmyip.riteshrana.engineer\""),
        "{t}"
    );
    assert!(
        t.contains("<img src=x onerror=alert(1)>"),
        "shown as text: {t}"
    );
    assert!(
        el.query_selector("img").unwrap().is_none(),
        "no HTML from the report"
    );
    assert!(button(&el, "Download JSON").is_connected());
    drop(h);
    el.remove();
    unswap_fetch(orig);
}

#[wasm_bindgen_test]
async fn viewer_says_when_a_report_has_expired() {
    let orig = stub_report_get(
        404,
        r#"{"error":{"code":"not_found","message":"This report has expired or does not exist"}}"#,
    );
    let (el, h) = mount_view("aZ09bY18cX");
    tick(150).await;
    let t = text(&el);
    assert!(
        t.contains("This report has expired or does not exist."),
        "{t}"
    );
    assert!(el.query_selector(".rp-json").unwrap().is_none());
    drop(h);
    el.remove();
    unswap_fetch(orig);
}

#[wasm_bindgen_test]
fn privacy_text_says_what_share_links_and_status_keep() {
    let store = web::content::pages::PRIVACY_SECTIONS
        .iter()
        .find(|(h, _)| *h == "What we store")
        .unwrap()
        .1;
    assert!(
        store.contains("share link") && store.contains("until its link expires"),
        "{store}"
    );
    assert!(store.contains("Mask IP tails"), "{store}");
    assert!(store.contains("which hours the API was running"), "{store}");
    assert!(
        !store.contains("error rates"),
        "nothing counts errors: {store}"
    );
}
