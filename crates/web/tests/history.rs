// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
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
        provide_results();
        let snaps = provide_snapshots();
        out.set(Some((visitor, snaps, settings)));
        view! { <SnapshotsPage /> }
    });
    let (visitor, snaps, settings) = slot.take().unwrap();
    let world = World {
        el,
        visitor,
        snaps,
        settings,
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
