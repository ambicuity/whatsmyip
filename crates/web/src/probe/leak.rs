// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS leak run from the browser. The server issues random names on its own zone; the
//! browser asks for each one (a no-cors request that fails once the name does not resolve,
//! so nothing is ever fetched), which makes the visitor's resolvers query our DNS
//! listener. The report then lists those resolvers. Stops as soon as the page closes.

use super::{now_ms, sleep};
use crate::net::{get_json, post_json};
use shared::api::{LeakReport, LeakStart};
use shared::netstats::summary;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Request, RequestCache, RequestCredentials, RequestInit, RequestMode,
};

/// Names looked up at once.
pub const ROUND: usize = 4;
/// Longest wait for one name; a lookup cut off here gives no time sample.
const LOOKUP_WAIT_MS: i32 = 4_000;
/// Time for the last resolver queries to reach our listener before the report is read.
const SETTLE_MS: i32 = 800;
/// Polling step while a round finishes.
const POLL_MS: i32 = 25;

/// A finished run: the server's report and the median lookup time ("DNS Query RTT").
#[derive(Debug, Clone, PartialEq)]
pub struct LeakRun {
    pub report: LeakReport,
    pub rtt_ms: Option<f64>,
}

/// One run; `None` once the page has closed (nothing more is sent), else the report or
/// the visitor-facing reason it failed.
pub async fn run(alive: Arc<AtomicBool>) -> Option<Result<LeakRun, String>> {
    let live = || alive.load(Ordering::Relaxed);
    let started = match post_json::<LeakStart>("/api/leak", "").await {
        Ok(s) => s,
        Err(e) => return live().then(|| Err(e.user_text())),
    };
    let mut times = Vec::new();
    for round in started.names.chunks(ROUND) {
        if !live() {
            return None;
        }
        times.extend(lookups(round).await);
    }
    sleep(SETTLE_MS).await;
    if !live() {
        return None;
    }
    let path = format!("/api/leak/{}", js_sys::encode_uri_component(&started.token));
    let got = get_json::<LeakReport>(&path).await;
    let rtt_ms = summary(&times).median;
    live().then(|| {
        got.map(|report| LeakRun { report, rtt_ms })
            .map_err(|e| e.user_text())
    })
}

/// Looks `names` up together; one time sample each (`None` when cut off).
async fn lookups(names: &[String]) -> Vec<Option<f64>> {
    let done: Rc<RefCell<Vec<Option<f64>>>> = Rc::new(RefCell::new(Vec::new()));
    for name in names {
        let (name, done) = (name.clone(), done.clone());
        leptos::task::spawn_local(async move {
            let ms = lookup(&name).await;
            done.borrow_mut().push(ms);
        });
    }
    while done.borrow().len() < names.len() {
        sleep(POLL_MS).await;
    }
    done.take()
}

/// Time until the browser gave up on `https://{name}/`, which is the DNS answer time.
async fn lookup(name: &str) -> Option<f64> {
    let controller = AbortController::new().ok()?;
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_mode(RequestMode::NoCors);
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    init.set_signal(Some(&controller.signal()));
    let request = Request::new_with_str_and_init(&format!("https://{name}/"), &init).ok()?;
    let timer = controller.clone();
    leptos::task::spawn_local(async move {
        sleep(LOOKUP_WAIT_MS).await;
        timer.abort();
    });
    let start = now_ms()?;
    let fetch = web_sys::window()?.fetch_with_request(&request);
    let _ = JsFuture::from(fetch)
        .await
        .map(|r| r.dyn_into::<web_sys::Response>());
    let ms = now_ms()? - start;
    (!controller.signal().aborted()).then_some(ms)
}
