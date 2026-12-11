// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser tests for Phase 3: API client, live pages and canvas components.

#![cfg(target_arch = "wasm32")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use leptos::prelude::*;
use shared::api::IpInfo;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web::components::charts::{ArcViz, FlatMap, Spark, SparkVariant};
use web::components::globe::{Globe, GlobeVariant};
use web::components::search::PendingInput;
use web::components::tool_loading::ToolLoading;
use web::net::{self, NetError};
use web::pages::home::Home;
use web::pages::ip_info::IpInfoView;
use web::visitor::{self, Load, VisitorCtx};
use web::{router, storage, theme};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn net_error_texts() {
    assert_eq!(
        NetError::Offline.user_text(),
        "Can't reach the server. Check your connection."
    );
    let limited = NetError::Http {
        status: 429,
        message: "Too many requests. Retry in 20 s.".into(),
    };
    assert_eq!(limited.user_text(), "Too many requests. Retry in 20 s.");
    let bare = NetError::Http {
        status: 502,
        message: String::new(),
    };
    assert_eq!(bare.user_text(), "The server answered with status 502.");
    assert_eq!(
        NetError::Decode.user_text(),
        "The server sent an unexpected answer."
    );
}

#[wasm_bindgen_test]
async fn get_json_reports_http_status_without_an_api() {
    // The test runner's server has no API, so this is a real 404 from a real fetch.
    let got = net::get_json::<serde_json::Value>("/api/does-not-exist").await;
    assert!(
        matches!(got, Err(NetError::Http { status: 404, .. })),
        "{got:?}"
    );
}

#[wasm_bindgen_test]
async fn timed_get_measures_a_real_request() {
    let ms = net::timed_get("/").await;
    assert!(matches!(ms, Ok(t) if t >= 0.0), "{ms:?}");
}

async fn tick(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

fn setup() -> Owner {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let owner = Owner::new();
    owner.set();
    owner
}

#[wasm_bindgen_test]
fn timezone_label_formats_offset_and_abbrev() {
    let label = visitor::timezone_label("America/Los_Angeles").unwrap();
    assert!(label.starts_with("UTC-") && label.contains('('), "{label}");
    let utc = visitor::timezone_label("Etc/UTC").unwrap();
    assert!(utc.starts_with("UTC+0"), "{utc}");
}

#[wasm_bindgen_test]
fn timezone_label_none_for_bad_zone() {
    assert_eq!(visitor::timezone_label("Not/AZone"), None);
    assert_eq!(visitor::timezone_label(""), None);
}

#[wasm_bindgen_test]
async fn visitor_load_fails_cleanly_without_api() {
    let _owner = setup();
    let ctx = visitor::provide_visitor();
    assert!(matches!(ctx.info.get_untracked(), Load::Loading));
    for _ in 0..50 {
        if !matches!(ctx.info.get_untracked(), Load::Loading) {
            break;
        }
        tick(20).await;
    }
    assert!(
        matches!(ctx.info.get_untracked(), Load::Failed(_)),
        "{:?}",
        ctx.info.get_untracked()
    );
    let results = visitor::provide_results();
    assert!(results.speed.get_untracked().is_none() && results.leak.get_untracked().is_none());
}

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// A host element of the given CSS size, attached to the body.
fn host(style: &str) -> web_sys::HtmlElement {
    let el: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    el.set_attribute("style", style).unwrap();
    doc().body().unwrap().append_child(&el).unwrap();
    el
}

fn globe_view(variant: GlobeVariant) -> impl IntoView {
    view! {
        <Globe
            variant=variant
            rotate=true
            satellite=false
            ping=true
            arcs=true
            origin=Some((51.5, -0.12))
            targets=vec![(40.71, -74.0)]
        />
    }
}

#[wasm_bindgen_test]
async fn globe_mounts_canvas_with_label() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:400px;height:300px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), || globe_view(GlobeVariant::Hero));
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    assert_eq!(canvas.get_attribute("role").as_deref(), Some("img"));
    assert_eq!(canvas.get_attribute("aria-label").as_deref(), Some("Globe"));
    first_frame(&canvas, 400).await;
    assert!(
        canvas.width() >= 400,
        "canvas sized from its box: {}",
        canvas.width()
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn globe_survives_zero_size_and_unmount() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:0;height:0");
    let handle = leptos::mount::mount_to(el.clone(), || globe_view(GlobeVariant::Panel));
    tick(80).await;
    drop(handle);
    tick(80).await;
    assert!(el.query_selector("canvas").unwrap().is_none());
    el.remove();
}

/// Waits for the first animation frame to size `canvas`; a busy test browser can be
/// late, so this polls for up to ~1 s.
async fn first_frame(canvas: &web_sys::HtmlCanvasElement, width: u32) {
    for _ in 0..20 {
        if canvas.width() >= width {
            return;
        }
        tick(50).await;
    }
}

async fn mounted_canvas(view: impl FnOnce() -> AnyView + 'static) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:320px;height:120px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), view);
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    first_frame(&canvas, 320).await;
    assert!(
        canvas.width() >= 320,
        "drawn at its box size: {}",
        canvas.width()
    );
    drop(handle);
    el.remove();
}

#[wasm_bindgen_test]
async fn spark_empty_draws_without_series() {
    mounted_canvas(|| {
        view! { <Spark variant=SparkVariant::Line samples={Vec::<f64>::new()} /> }.into_any()
    })
    .await;
    mounted_canvas(|| {
        view! { <Spark variant=SparkVariant::Area samples={vec![0.1, 0.5, 0.3]} /> }.into_any()
    })
    .await;
}

#[wasm_bindgen_test]
async fn flatmap_and_arcviz_mount() {
    mounted_canvas(|| view! { <FlatMap route={Vec::<(f64, f64)>::new()} /> }.into_any()).await;
    mounted_canvas(|| view! { <FlatMap route={vec![(51.5, -0.1), (40.7, -74.0)]} /> }.into_any())
        .await;
    mounted_canvas(|| {
        view! { <ArcViz edges={Vec::<(String, f64)>::new()} origin_label="LON" /> }.into_any()
    })
    .await;
    mounted_canvas(|| {
        view! { <ArcViz edges={vec![("FRA".to_string(), 21.0)]} origin_label="LON" /> }.into_any()
    })
    .await;
}

fn london() -> IpInfo {
    IpInfo {
        ip: "198.51.100.7".into(),
        asn: Some("AS64500 (Example Net)".into()),
        asn_number: Some(64500),
        org: Some("Example Net".into()),
        location: Some("London, England, GB".into()),
        city: Some("London".into()),
        region: Some("England".into()),
        country: Some("United Kingdom".into()),
        country_code: Some("GB".into()),
        lat: Some(51.5074),
        lng: Some(-0.1278),
        timezone: Some("Europe/London".into()),
        ..IpInfo::default()
    }
}

/// Mounts the home page with a visitor context that never fetches.
fn mount_home(info: Load<IpInfo>) -> (web_sys::HtmlElement, impl Drop) {
    mount_live(info, || view! { <Home /> }.into_any())
}

/// Mounts `page` under the contexts the app provides, with a visitor that never fetches.
fn mount_live(info: Load<IpInfo>, page: fn() -> AnyView) -> (web_sys::HtmlElement, impl Drop) {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:1280px;height:800px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        router::provide_router();
        theme::provide_theme();
        provide_context(PendingInput(RwSignal::new(None)));
        provide_context(VisitorCtx {
            info: RwSignal::new(info),
            latency_ms: RwSignal::new(Some(8.4)),
        });
        visitor::provide_results();
        page()
    });
    (el, handle)
}

fn text(el: &web_sys::HtmlElement) -> String {
    el.text_content().unwrap_or_default()
}

#[wasm_bindgen_test]
async fn home_shows_visitor_values() {
    let (el, _h) = mount_home(Load::Ready(london()));
    tick(30).await;
    let t = text(&el);
    for want in [
        "198.51.100.7",
        "IPv4",
        "London, England, United Kingdom",
        "Coords: 51.5074° N, 0.1278° W",
        "Example Net / AS64500",
        "Latency: 8ms",
        "BGP Status: Advertised",
        "not detected",
    ] {
        assert!(t.contains(want), "missing {want:?} in {t}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn home_loading_and_failed_states() {
    let (el, _h) = mount_home(Load::Loading);
    tick(30).await;
    assert!(text(&el).contains("Looking up…"), "{}", text(&el));
    el.remove();
    let (el, _h) = mount_home(Load::Failed("Can't reach the server.".into()));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("Can't reach the server."), "{t}");
    let retry = el.query_selector("[data-action=retry]").unwrap();
    assert!(retry.is_some(), "retry button");
    el.remove();
}

#[wasm_bindgen_test]
async fn home_untested_values_not_available() {
    let (el, _h) = mount_home(Load::Ready(london()));
    tick(30).await;
    let t = text(&el);
    for want in [
        "Down: not available",
        "Up: not available",
        "Ping: not available",
        "DNS Leak: not available",
        "WebRTC: not available",
        "Proxy/VPN: not available",
    ] {
        assert!(t.contains(want), "missing {want:?} in {t}");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn home_controls_persist() {
    web_sys::window()
        .unwrap()
        .local_storage()
        .unwrap()
        .unwrap()
        .clear()
        .unwrap();
    let (el, _h) = mount_home(Load::Ready(london()));
    tick(30).await;
    assert!(storage::load_settings().rotate);
    let rotate: web_sys::HtmlElement = el
        .query_selector("[data-control=rotate]")
        .unwrap()
        .unwrap()
        .unchecked_into();
    rotate.click();
    tick(30).await;
    assert!(!storage::load_settings().rotate);
    assert!(text(&el).contains("Paused. Drag to rotate"));
    let sat: web_sys::HtmlElement = el
        .query_selector("[data-control=satellite]")
        .unwrap()
        .unwrap()
        .unchecked_into();
    sat.click();
    tick(30).await;
    assert_eq!(storage::load_settings().layer, "Satellite");
    el.remove();
}

#[wasm_bindgen_test]
async fn home_never_shows_design_samples() {
    let (el, _h) = mount_home(Load::Ready(london()));
    tick(30).await;
    let t = text(&el);
    for sample in [
        "203.0.113.142",
        "AS13335",
        "942 Mbps",
        "San Francisco",
        "2606:4700",
        "WARP",
    ] {
        assert!(!t.contains(sample), "design sample {sample:?} shown");
    }
    el.remove();
}

fn part(el: &web_sys::HtmlElement, name: &str) -> String {
    el.query_selector(&format!("[data-part={name}]"))
        .unwrap()
        .unwrap_or_else(|| panic!("no data-part={name}"))
        .text_content()
        .unwrap_or_default()
}

#[wasm_bindgen_test]
async fn ip_info_summary_bar_live_values() {
    let (el, _h) = mount_live(Load::Ready(london()), || {
        view! { <IpInfoView /> }.into_any()
    });
    tick(30).await;
    let bar = part(&el, "summary");
    for want in [
        "AS64500 (Example Net)",
        "London, England, United Kingdom",
        "Latency: 8ms",
        "WebRTC: not available",
        "DNS: not available",
    ] {
        assert!(bar.contains(want), "missing {want:?} in {bar}");
    }
    el.remove();
}

/// An address whose city came from DB-IP, as `/api/ip` sends it.
fn amsterdam_dbip() -> IpInfo {
    IpInfo {
        ip: "193.0.6.139".into(),
        location: Some("Amsterdam, NL".into()),
        city: Some("Amsterdam".into()),
        city_source: Some("dbip".into()),
        region: Some("North Holland".into()),
        country: Some("The Netherlands".into()),
        country_code: Some("NL".into()),
        lat: Some(52.3717),
        lng: Some(4.8852),
        ..london()
    }
}

#[wasm_bindgen_test]
async fn dbip_city_is_shown_as_approximate() {
    let want = "Amsterdam, The Netherlands (approximate)";
    let (el, _h) = mount_live(Load::Ready(amsterdam_dbip()), || {
        view! { <IpInfoView /> }.into_any()
    });
    tick(30).await;
    let bar = part(&el, "summary");
    assert!(bar.contains(want), "IP Info: {bar}");
    el.remove();
    let (el, _h) = mount_home(Load::Ready(amsterdam_dbip()));
    tick(30).await;
    let t = text(&el);
    assert!(t.contains(want), "Home: {t}");
    el.remove();
    let (el, _h) = mount_home(Load::Ready(london()));
    tick(30).await;
    assert!(
        !text(&el).contains("approximate"),
        "a GeoLite2 city is not marked"
    );
    el.remove();
}

#[wasm_bindgen_test]
async fn ip_info_cards_not_available_until_run() {
    let (el, _h) = mount_live(Load::Ready(london()), || {
        view! { <IpInfoView /> }.into_any()
    });
    tick(30).await;
    let speed = part(&el, "speed");
    for want in [
        "Download:not available",
        "Upload:not available",
        "Ping:not available",
    ] {
        assert!(speed.contains(want), "missing {want:?} in {speed}");
    }
    let leak = part(&el, "leak");
    for want in [
        "Local IP:not available",
        "WebRTC:not available",
        "DNS Servers:not available",
        "Leaks:not available",
    ] {
        assert!(leak.contains(want), "missing {want:?} in {leak}");
    }
    assert!(part(&el, "latency").contains("not available"));
    let sec = part(&el, "security");
    for want in [
        "Progress:not available",
        "Archetype:not available",
        "Blocklists:not available",
    ] {
        assert!(sec.contains(want), "missing {want:?} in {sec}");
    }
    let t = text(&el);
    for sample in [
        "203.0.113.142",
        "192.168.1.45",
        "SFO",
        "98%",
        "Privacy Guarded",
        "0/124",
    ] {
        assert!(!t.contains(sample), "design sample {sample:?} shown");
    }
    el.remove();
}

#[wasm_bindgen_test]
async fn ip_info_public_ip_row_matches_visitor() {
    let (el, _h) = mount_live(Load::Ready(london()), || {
        view! { <IpInfoView /> }.into_any()
    });
    tick(30).await;
    assert!(part(&el, "leak").contains("Public IP:198.51.100.7"));
    assert!(part(&el, "identity").contains("198.51.100.7"));
    assert!(part(&el, "identity").contains("not detected [IPv6]"));
    el.remove();
}

#[wasm_bindgen_test]
async fn tool_loading_shows_tool_name_and_real_step() {
    let (el, _h) = mount_live(Load::Loading, || view! { <IpInfoView /> }.into_any());
    tick(30).await;
    let t = text(&el);
    assert!(t.contains("Running Your IP Info"), "{t}");
    assert!(t.contains("Contacting the API…"), "{t}");
    assert!(!t.contains("SFO-Edge"), "{t}");
    el.remove();
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let host_el = host("width:600px");
    let handle = leptos::mount::mount_to(host_el.clone(), || {
        view! { <ToolLoading tool="Speed Test" step="Measuring download…" /> }
    });
    tick(30).await;
    assert!(text(&host_el).contains("Running Speed Test"));
    assert!(text(&host_el).contains("Measuring download…"));
    drop(handle);
    host_el.remove();
}

#[wasm_bindgen_test]
fn fit_tool_scales_tall_content_on_wide_windows() {
    let el = host("height:5000px");
    web::components::fit::fit_tool(&el);
    let zoom = el.style().get_property_value("zoom").unwrap();
    let wide = web_sys::window()
        .unwrap()
        .inner_width()
        .unwrap()
        .as_f64()
        .unwrap()
        >= 900.0;
    if wide {
        let z: f64 = zoom.parse().unwrap();
        assert!((0.55..1.0).contains(&z), "zoom {z}");
    } else {
        assert!(zoom.is_empty(), "narrow windows are not scaled: {zoom}");
    }
    el.remove();
}

#[wasm_bindgen_test]
fn fit_home_shrinks_like_the_design() {
    let grid = host("display:grid;padding-bottom:22px;box-sizing:border-box");
    let card: web_sys::HtmlElement = doc().create_element("div").unwrap().unchecked_into();
    card.set_attribute("style", "height:100px").unwrap();
    grid.append_child(&card).unwrap();
    web::components::fit::fit_home(&grid);
    let zoom = grid.style().get_property_value("zoom").unwrap();
    let wide = web_sys::window()
        .unwrap()
        .inner_width()
        .unwrap()
        .as_f64()
        .unwrap()
        >= 900.0;
    if wide {
        // The design counts the space under the lowest card on top of the full height,
        // so even a short grid settles below 1.
        let z: f64 = zoom.parse().unwrap();
        assert!((0.45..1.0).contains(&z), "zoom {z}");
    } else {
        assert!(zoom.is_empty(), "{zoom}");
    }
    grid.remove();
}

/// Collects uncaught errors (a Rust panic in a timer surfaces as one) until dropped.
struct ErrorLog {
    seen: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    listener: wasm_bindgen::closure::Closure<dyn Fn(web_sys::ErrorEvent)>,
}

impl Drop for ErrorLog {
    fn drop(&mut self) {
        let f = self.listener.as_ref().unchecked_ref();
        let _ = web_sys::window()
            .unwrap()
            .remove_event_listener_with_callback("error", f);
    }
}

fn error_log() -> ErrorLog {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = seen.clone();
    let listener = wasm_bindgen::closure::Closure::<dyn Fn(web_sys::ErrorEvent)>::new(
        move |e: web_sys::ErrorEvent| sink.borrow_mut().push(e.message()),
    );
    web_sys::window()
        .unwrap()
        .add_event_listener_with_callback("error", listener.as_ref().unchecked_ref())
        .unwrap();
    ErrorLog { seen, listener }
}

fn button_with_text(el: &web_sys::HtmlElement, label: &str) -> web_sys::HtmlElement {
    let all = el.query_selector_all("button").unwrap();
    (0..all.length())
        .filter_map(|i| all.item(i))
        .find(|b| b.text_content().unwrap_or_default().trim() == label)
        .expect(label)
        .unchecked_into()
}

#[wasm_bindgen_test]
async fn leaving_home_early_never_panics_in_timers() {
    let log = error_log();
    let (el, handle) = mount_home(Load::Ready(london()));
    tick(30).await;
    button_with_text(&el, "COPY IP").click();
    drop(handle);
    el.remove();
    tick(1700).await;
    assert!(log.seen.borrow().is_empty(), "{:?}", log.seen.borrow());
}

#[wasm_bindgen_test]
async fn slow_api_times_out_with_clear_text() {
    let got = net::get_json_within::<serde_json::Value>("/api/ip", std::time::Duration::ZERO).await;
    assert_eq!(got, Err(NetError::Timeout));
    assert_eq!(
        NetError::Timeout.user_text(),
        "The server is taking too long to answer. Try again."
    );
}

/// Mean brightness (0–255) of a 15×15 patch at the panel globe's centre.
async fn panel_centre_brightness(glass: bool) -> f64 {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:400px;height:400px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), move || {
        view! {
            <Globe variant=GlobeVariant::Panel glass=glass rotate=false satellite=false ping=false
                arcs=false origin={None::<(f64, f64)>} targets={Vec::<(f64, f64)>::new()} />
        }
    });
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    first_frame(&canvas, 400).await;
    tick(100).await;
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    let data = ctx
        .get_image_data(w / 2.0 - 7.0, h * 0.52 - 7.0, 15.0, 15.0)
        .unwrap()
        .data();
    let px: Vec<f64> = data
        .chunks(4)
        .map(|c| (f64::from(c[0]) + f64::from(c[1]) + f64::from(c[2])) / 3.0)
        .collect();
    drop(handle);
    el.remove();
    px.iter().sum::<f64>() / px.len() as f64
}

#[wasm_bindgen_test]
async fn glass_globe_draws_a_light_sphere() {
    let glass = panel_centre_brightness(true).await;
    let plain = panel_centre_brightness(false).await;
    assert!(glass > 180.0, "glass sphere is light: {glass}");
    assert!(plain < 130.0, "default sphere is dark: {plain}");
}

/// Counts strongly blue pixels in columns `from..to` (fractions of the width).
fn blue_pixels(
    ctx: &web_sys::CanvasRenderingContext2d,
    w: f64,
    h: f64,
    from: f64,
    to: f64,
) -> usize {
    let data = ctx
        .get_image_data(w * from, 0.0, w * (to - from), h)
        .unwrap()
        .data();
    data.chunks(4)
        .filter(|c| c[3] > 200 && i32::from(c[2]) - i32::from(c[0]) > 80)
        .count()
}

#[wasm_bindgen_test]
async fn download_spark_draws_only_up_to_progress() {
    let _ = any_spawner::Executor::init_wasm_bindgen();
    let el = host("width:320px;height:120px;position:relative");
    let handle = leptos::mount::mount_to(el.clone(), || {
        view! { <Spark variant=SparkVariant::Download samples=vec![0.4, 0.8, 1.0, 0.9] progress=0.5 /> }
    });
    let canvas: web_sys::HtmlCanvasElement = el
        .query_selector("canvas")
        .unwrap()
        .unwrap()
        .unchecked_into();
    first_frame(&canvas, 320).await;
    tick(100).await;
    let ctx: web_sys::CanvasRenderingContext2d =
        canvas.get_context("2d").unwrap().unwrap().unchecked_into();
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    assert!(
        blue_pixels(&ctx, w, h, 0.05, 0.45) > 20,
        "series drawn before progress"
    );
    assert_eq!(
        blue_pixels(&ctx, w, h, 0.6, 1.0),
        0,
        "nothing after progress"
    );
    drop(handle);
    el.remove();
}

fn with_privacy(tor: bool, hosting: bool) -> IpInfo {
    IpInfo {
        privacy: Some(shared::api::Privacy {
            vpn: hosting,
            proxy: tor,
            tor,
            hosting,
            tor_list_age_h: Some(1),
        }),
        ..london()
    }
}

/// The phrase our UI must never show: we cannot detect VPNs.
fn forbidden() -> String {
    ["VPN", "detected"].join(" ")
}

#[wasm_bindgen_test]
async fn ip_info_names_the_network_type_and_never_claims_vpn_detection() {
    for (info, want) in [
        (london(), "Network type: not available"),
        (
            with_privacy(false, false),
            "Network type: Not a known hosting network",
        ),
        (
            with_privacy(false, true),
            "Network type: Hosting or VPN network",
        ),
        (with_privacy(true, false), "Network type: Tor exit"),
        (with_privacy(true, true), "Network type: Tor exit"),
        (
            IpInfo {
                privacy: Some(shared::api::Privacy {
                    tor_list_age_h: None,
                    ..shared::api::Privacy::default()
                }),
                ..london()
            },
            "Network type: not available",
        ),
    ] {
        let (el, _h) = mount_live(Load::Ready(info), || view! { <IpInfoView /> }.into_any());
        tick(30).await;
        let row = part(&el, "network-type");
        assert_eq!(row, want);
        let all = text(&el);
        assert!(
            !all.to_lowercase().contains(&forbidden().to_lowercase()),
            "{all}"
        );
        el.remove();
    }
}
