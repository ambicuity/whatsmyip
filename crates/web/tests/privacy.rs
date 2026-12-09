// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3c: probes, Browser Information, Ad & Tracker Blocking, Security.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::privacy::Reading;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::probe::{fingerprint, gpu, navigator, timing};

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
fn canvas_probe_reads_stable_in_headless_chrome() {
    let (reading, label) = fingerprint::canvas();
    assert_eq!((reading, label), (Reading::Exposed, "Stable"));
}

#[wasm_bindgen_test]
async fn audio_probe_returns_a_reading() {
    let (reading, label) = fingerprint::audio().await;
    assert!(
        matches!(reading, Reading::Exposed | Reading::Unmeasured),
        "{reading:?}"
    );
    assert!(!label.is_empty());
}

#[wasm_bindgen_test]
async fn audio_probe_gives_up_when_rendering_never_settles() {
    let win: wasm_bindgen::JsValue = web_sys::window().unwrap().into();
    let ctor = js_sys::Reflect::get(&win, &"OfflineAudioContext".into()).unwrap();
    let proto = js_sys::Reflect::get(&ctor, &"prototype".into()).unwrap();
    let original = js_sys::Reflect::get(&proto, &"startRendering".into()).unwrap();
    let stalled = js_sys::Function::new_no_args("return new Promise(() => {})");
    js_sys::Reflect::set(&proto, &"startRendering".into(), &stalled).unwrap();
    let out = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = out.clone();
    wasm_bindgen_futures::spawn_local(async move {
        *slot.borrow_mut() = Some(fingerprint::audio().await);
    });
    tick(3000).await;
    js_sys::Reflect::set(&proto, &"startRendering".into(), &original).unwrap();
    assert_eq!(*out.borrow(), Some((Reading::Unmeasured, "not available")));
}

#[wasm_bindgen_test]
fn navigator_facts_have_ua_and_languages() {
    let nav = navigator::read();
    let ua = web_sys::window().unwrap().navigator().user_agent().unwrap();
    assert_eq!(nav.ua, ua);
    assert!(!nav.languages.is_empty());
    assert!(nav.storage);
    assert!(!nav.https, "test server is plain http");
    let g = navigator::geometry();
    assert!(g.vw > 0 && g.sw > 0 && g.dpr > 0.0);
}

#[wasm_bindgen_test]
fn webgl_and_protocol_never_panic() {
    if let Some(gl) = gpu::webgl() {
        assert!(gl.max_texture > 0);
        assert!(gl.version.starts_with("WebGL"));
    }
    if let Some(p) = timing::next_hop() {
        assert!(!p.is_empty());
    }
}

#[wasm_bindgen_test]
async fn fps_stops_after_unmount() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("");
    let fps = RwSignal::new(None::<u32>);
    let handle = leptos::mount::mount_to(el.clone(), move || {
        let f = gpu::use_fps();
        Effect::new(move |_| fps.try_set(f.get()));
    });
    assert_eq!(gpu::active_fps_loops(), 1);
    tick(1200).await;
    assert!(fps.get_untracked().is_some_and(|n| n > 0));
    drop(handle);
    tick(100).await;
    assert_eq!(gpu::active_fps_loops(), 0);
    el.remove();
}

// ---- Service Status & Browser Information ----

use shared::api::{HeaderEcho, IpInfo};
use web::pages::browser::{
    BROWSER, BrowserPage, HeadersCard, HeadersState, Health, HealthBuilds, ServiceCard,
    ServiceState, TlsCard, active_polls,
};
use web::pages::research::Query;
use web::visitor::{Load, VisitorCtx, provide_results};

/// Design sample values that must never be shown as ours.
const SAMPLES: [&str; 10] = [
    "203.0.113.142",
    "99.998%",
    "18.4 MB",
    "SFO-Edge",
    "TLS_AES_256_GCM_SHA384",
    "t13d1516h2",
    "771,4865",
    "14,820",
    "<0.12ms",
    "2606:4700:4700::1111",
];

fn london_visitor() -> VisitorCtx {
    VisitorCtx {
        info: RwSignal::new(Load::Ready(IpInfo::new("81.2.69.142".into()))),
        latency_ms: RwSignal::new(None),
    }
}

fn mount_with(page: impl FnOnce() -> AnyView + 'static) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        provide_context(london_visitor());
        provide_results();
        page()
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

fn assert_no_samples(t: &str) {
    for s in SAMPLES {
        assert!(!t.contains(s), "design sample {s} shown");
    }
}

#[wasm_bindgen_test]
async fn browser_page_shows_real_ua_and_no_samples() {
    let (el, handle) = mount_with(|| view! { <BrowserPage tool=BROWSER.to_string() /> }.into_any());
    tick(50).await;
    let t = text(&el);
    let ua = web_sys::window().unwrap().navigator().user_agent().unwrap();
    assert!(t.contains(&ua), "UA shown");
    assert!(t.contains("81.2.69.142"));
    assert!(t.contains("SERVICE STATUS & BROWSER INFORMATION"));
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn service_card_unreachable_shows_retry() {
    let state = ServiceState::new();
    state.health.set(Query::Failed {
        status: Some(502),
        message: "Bad gateway".into(),
    });
    let (el, handle) =
        mount_with(move || view! { <ServiceCard state=state active=false /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("UNREACHABLE"), "{t}");
    assert!(el.query_selector("button.br-retry").unwrap().is_some());
    assert!(!t.contains("OPERATIONAL"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn service_card_operational_with_measured_latency() {
    let state = ServiceState::new();
    state.health.set(Query::Done(Health {
        geoip: HealthBuilds {
            city: Some("2026-12-01".into()),
        },
    }));
    state.samples.set(vec![4.0, 4.4]);
    let (el, handle) =
        mount_with(move || view! { <ServiceCard state=state active=true /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("OPERATIONAL") && t.contains("4.2ms"), "{t}");
    assert!(t.contains("Synced (Updated 2026-12-01)"));
    assert!(
        t.contains("not available"),
        "throughput and memory have no source yet"
    );
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn headers_card_lists_echo() {
    let state = HeadersState::new();
    state.query.set(Query::Done(HeaderEcho {
        headers: vec![
            ("user-agent".into(), "TestAgent/1.0".into()),
            ("accept-language".into(), "en-GB".into()),
        ],
    }));
    let (el, handle) = mount_with(move || view! { <HeadersCard state=state /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("User-Agent: TestAgent/1.0"), "{t}");
    assert!(t.contains("Accept-Language: en-GB"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn tls_fields_not_available() {
    let (el, handle) =
        mount_with(|| view! { <TlsCard next_hop=Some("h2".to_string()) /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert_eq!(t.matches("not available").count(), 3, "{t}");
    assert!(!t.contains("Verified"));
    assert!(t.contains("HTTP/2") && t.contains("h2"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn health_polling_stops_on_unmount() {
    let before = active_polls();
    let (el, handle) = mount_with(|| view! { <BrowserPage tool=BROWSER.to_string() /> }.into_any());
    tick(20).await;
    assert_eq!(active_polls(), before + 1);
    drop(handle);
    tick(20).await;
    assert_eq!(active_polls(), before);
    el.remove();
}

// ---- Ad & Tracker Blocking ----

use shared::trackers::{CATALOGUE, Kind, Outcome};
use web::pages::trackers::{TRACKERS, TrackerState, TrackersPage, set_base_override};

fn resource_hosts() -> Vec<String> {
    let perf = web_sys::window().unwrap().performance().unwrap();
    perf.get_entries_by_type("resource")
        .iter()
        .filter_map(|e| js_sys::Reflect::get(&e, &"name".into()).ok()?.as_string())
        .collect()
}

fn catalogue_hosts() -> Vec<&'static str> {
    CATALOGUE
        .iter()
        .filter(|t| matches!(t.kind, Kind::Network { .. }))
        .map(|t| t.domain)
        .collect()
}

#[wasm_bindgen_test]
async fn trackers_send_nothing_until_run() {
    let (el, handle) =
        mount_with(|| view! { <TrackersPage tool=TRACKERS.to_string() /> }.into_any());
    tick(200).await;
    let sent = resource_hosts();
    for h in catalogue_hosts() {
        assert!(!sent.iter().any(|u| u.contains(h)), "{h} requested on open");
    }
    let t = text(&el);
    assert!(
        t.contains("Run blocking test") && t.contains("Not run yet"),
        "{t}"
    );
    assert!(t.contains("AD, TRACKER & TELEMETRY BLOCKING TEST"));
    assert!(!t.contains("112") && !t.contains("/ 120"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn trackers_unreachable_hosts_count_blocked() {
    set_base_override(Some("http://127.0.0.1:9".into()));
    let state = TrackerState::new();
    let (el, handle) = mount_with(move || {
        view! { <TrackersPage tool=TRACKERS.to_string() state=state /> }.into_any()
    });
    state.run();
    for _ in 0..60 {
        if !state.running.get_untracked() {
            break;
        }
        tick(100).await;
    }
    let outcomes = state.outcomes.get_untracked();
    let net: Vec<Outcome> = CATALOGUE
        .iter()
        .zip(&outcomes)
        .filter(|(t, _)| matches!(t.kind, Kind::Network { .. }))
        .map(|(_, o)| *o)
        .collect();
    assert!(net.iter().all(|o| *o == Outcome::Blocked), "{net:?}");
    let t = text(&el);
    assert!(t.contains("8 / 8 BLOCKED"), "{t}");
    assert!(t.contains("100.0% Protection · SECURE"));
    assert!(t.contains("Re-run blocking test"));
    set_base_override(None);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn trackers_rerun_supersedes_old_run() {
    set_base_override(Some("http://127.0.0.1:9".into()));
    let state = TrackerState::new();
    let (el, handle) = mount_with(move || {
        view! { <TrackersPage tool=TRACKERS.to_string() state=state /> }.into_any()
    });
    state.run();
    state.run();
    for _ in 0..60 {
        if !state.running.get_untracked() {
            break;
        }
        tick(100).await;
    }
    assert_eq!(state.shown.get_untracked(), CATALOGUE.len());
    assert!(
        !state
            .outcomes
            .get_untracked()
            .contains(&Outcome::Unmeasured)
    );
    set_base_override(None);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn trackers_header_bar_uses_visitor() {
    let (el, handle) =
        mount_with(|| view! { <TrackersPage tool=TRACKERS.to_string() /> }.into_any());
    tick(20).await;
    let t = text(&el);
    assert!(t.contains("81.2.69.142") && t.contains("COPY IP"), "{t}");
    assert!(t.contains("WebRTC: not available"));
    assert!(t.contains("curl whatsmyip.riteshrana.engineer"));
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

// ---- Security page ----

use shared::results::LeakResult;
use web::pages::security::{CHECKLIST, SecurityPage};
use web::probe::fingerprint::FingerprintProbe;
use web::visitor::ResultsCtx;

const SECURITY_SAMPLES: [&str; 8] = [
    "98.4%",
    "0.89",
    "14.2 bits",
    "0/124",
    "Spamhaus",
    "172.64.12.1",
    "24 Server Queries",
    "San Francisco",
];

fn mount_security(
    tool: &'static str,
    setup: impl FnOnce(ResultsCtx) + 'static,
) -> (web_sys::HtmlElement, impl Drop, ResultsCtx) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;position:relative");
    let slot = std::rc::Rc::new(std::cell::Cell::new(None));
    let out = slot.clone();
    let handle = leptos::mount::mount_to(el.clone(), move || {
        let info = IpInfo {
            timezone: web::probe::navigator::timezone(),
            ..IpInfo::new("81.2.69.142".into())
        };
        provide_context(VisitorCtx {
            info: RwSignal::new(Load::Ready(info)),
            latency_ms: RwSignal::new(None),
        });
        let results = provide_results();
        setup(results);
        out.set(Some(results));
        view! { <SecurityPage tool=tool.to_string() /> }
    });
    let results = slot.take().unwrap();
    (el, handle, results)
}

#[wasm_bindgen_test]
async fn security_shows_no_design_samples() {
    let (el, handle, _) = mount_security(CHECKLIST, |_| {});
    tick(300).await;
    let t = text(&el);
    assert!(t.contains("SECURITY AUDIT & CYBER ARCHETYPE ATLAS"));
    assert!(t.contains("81.2.69.142"));
    for s in SECURITY_SAMPLES {
        assert!(!t.contains(s), "design sample {s} shown");
    }
    assert_no_samples(&t);
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn invisibility_score_from_signals() {
    let (el, handle, _) = mount_security("Invisibility Test", |r| {
        r.leak.set(Some(LeakResult {
            webrtc_leak: Some(false),
            local_ip: None,
            dns_servers: None,
            dns_leaks: None,
        }));
        let mut o = vec![Outcome::Blocked; CATALOGUE.len()];
        o[6] = Outcome::Exposed;
        o[7] = Outcome::Exposed;
        r.trackers.set(Some(o));
        r.fingerprint.set(Some(FingerprintProbe {
            canvas: (Reading::Exposed, "Stable"),
            audio: (Reading::Exposed, "Stable"),
        }));
    });
    tick(50).await;
    let t = text(&el);
    // WebRTC, time zone and trackers hidden; DNT, canvas and audio exposed: 3 of 6.
    assert!(t.contains("Invisibility Score:50%"), "{t}");
    assert!(t.contains("PARTIALLY VISIBLE"));
    assert!(t.contains("Signals Measured6 of 6") || t.contains("6 of 6"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn checklist_marks_untested_items() {
    let (el, handle, _) = mount_security(CHECKLIST, |_| {});
    tick(300).await;
    let t = text(&el);
    assert!(
        t.contains("Encrypted DNS (DoH/DoT) Enabled (not tested)"),
        "{t}"
    );
    assert!(t.contains("Zero Blocklist Triggers (100% Clean) (not tested)"));
    assert!(t.contains("SECURITY CHECKLIST ("));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn security_summary_written_to_results() {
    let (el, handle, results) = mount_security(CHECKLIST, |_| {});
    tick(300).await;
    let s = results.security.get_untracked().expect("summary written");
    assert!(s.percent <= 100);
    assert!(s.blocklists.is_none());
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn unopened_server_cards_say_not_run() {
    // The blocklist card runs only when its own tool is open; this is the DNS leak tool.
    let (el, handle, _) = mount_security("In-depth DNS Leak Test", |_| {});
    tick(50).await;
    let t = text(&el);
    assert!(t.contains("IN-DEPTH DNS LEAK TEST") && t.contains("IP BLOCKLIST CHECK"));
    assert!(t.matches("NOT RUN").count() >= 2, "{t}");
    assert!(t.contains("Runs with the server-side tools"));
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn atlas_toggles_rotation_label() {
    let (el, handle, _) = mount_security("Cyber Archetype Atlas", |_| {});
    tick(50).await;
    assert!(text(&el).contains("3D ROTATION: AUTO"));
    let btn: web_sys::HtmlElement = el
        .query_selector("button[data-action='rotate']")
        .unwrap()
        .unwrap()
        .unchecked_into();
    btn.click();
    tick(20).await;
    assert!(text(&el).contains("3D ROTATION: PAUSED"));
    drop(handle);
    el.remove();
}
