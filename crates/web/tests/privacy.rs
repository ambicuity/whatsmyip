// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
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
