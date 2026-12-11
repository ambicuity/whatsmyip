// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! One run of the blocking test. Each network row is a single credential-less, opaque
//! request to the tracker host: a failure to connect means something (an extension, a DNS
//! filter, a firewall) blocked it. That holds only while the network works, so the run
//! first asks this site's own `/api/health`; if that fails too, no row is judged. Requests
//! leave only when the visitor presses Run.

use crate::pages::values::Latest;
use crate::probe::fingerprint;
use crate::visitor::ResultsCtx;
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::privacy::Reading;
use shared::trackers::{CATALOGUE, Kind, Outcome};
use std::cell::RefCell;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// How long one host may take before it counts as timed out.
const DEADLINE_MS: i32 = 4000;

/// The control request: this site's own origin, never cached.
const CONTROL_URL: &str = "/api/health";

thread_local! {
    static BASE_OVERRIDE: RefCell<Option<String>> = const { RefCell::new(None) };
    static CONTROL_OVERRIDE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Tests only: send every network row to `base` instead of the tracker host.
pub fn set_base_override(base: Option<String>) {
    BASE_OVERRIDE.with(|b| *b.borrow_mut() = base);
}

/// Tests only: send the control request to `url` instead of `/api/health`.
pub fn set_control_override(url: Option<String>) {
    CONTROL_OVERRIDE.with(|c| *c.borrow_mut() = url);
}

/// Whether this site itself answers; any HTTP answer counts.
async fn control_ok() -> bool {
    let url = CONTROL_OVERRIDE
        .with(|c| c.borrow().clone())
        .unwrap_or_else(|| CONTROL_URL.to_string());
    probe(&url).await == Outcome::Allowed
}

fn target(url: &str) -> String {
    BASE_OVERRIDE.with(|b| match b.borrow().as_ref() {
        Some(base) => format!("{base}/"),
        None => url.to_string(),
    })
}

fn init(signal: &web_sys::AbortSignal) -> Option<web_sys::RequestInit> {
    let init = web_sys::RequestInit::new();
    let js: &JsValue = init.as_ref();
    for (k, v) in [
        ("mode", "no-cors"),
        ("credentials", "omit"),
        ("cache", "no-store"),
        ("referrerPolicy", "no-referrer"),
    ] {
        js_sys::Reflect::set(js, &k.into(), &v.into()).ok()?;
    }
    init.set_signal(Some(signal));
    Some(init)
}

/// Blocked, Allowed or TimedOut for one host.
async fn probe(url: &str) -> Outcome {
    let (Some(win), Ok(ctl)) = (web_sys::window(), web_sys::AbortController::new()) else {
        return Outcome::Unmeasured;
    };
    let Some(init) = init(&ctl.signal()) else {
        return Outcome::Unmeasured;
    };
    let abort = wasm_bindgen::closure::Closure::once_into_js(move || ctl.abort());
    let timer = win
        .set_timeout_with_callback_and_timeout_and_arguments_0(abort.unchecked_ref(), DEADLINE_MS)
        .ok();
    let got = JsFuture::from(win.fetch_with_str_and_init(url, &init)).await;
    if let Some(t) = timer {
        win.clear_timeout_with_handle(t);
    }
    match got {
        Ok(_) => Outcome::Allowed,
        Err(e) if is_abort(&e) => Outcome::TimedOut,
        Err(_) => Outcome::Blocked,
    }
}

fn is_abort(e: &JsValue) -> bool {
    js_sys::Reflect::get(e, &"name".into())
        .ok()
        .and_then(|n| n.as_string())
        .is_some_and(|n| n == "AbortError")
}

fn from_reading(r: Reading) -> Outcome {
    match r {
        Reading::Hidden => Outcome::Protected,
        Reading::Exposed => Outcome::Exposed,
        Reading::Unmeasured => Outcome::Unmeasured,
    }
}

/// The test's state; `run` may be called again at any time and the newest run wins.
#[derive(Clone, Copy)]
pub struct TrackerState {
    /// One outcome per catalogue row.
    pub outcomes: RwSignal<Vec<Outcome>>,
    /// Rows resolved in the current run.
    pub shown: RwSignal<usize>,
    pub running: RwSignal<bool>,
    latest: Latest,
}

impl TrackerState {
    pub fn new() -> Self {
        Self {
            outcomes: RwSignal::new(vec![Outcome::Unmeasured; CATALOGUE.len()]),
            shown: RwSignal::new(0),
            running: RwSignal::new(false),
            latest: Latest::new(),
        }
    }

    /// Starts a run, superseding any run in flight.
    pub fn run(self) {
        let id = self.latest.next();
        self.outcomes
            .set(vec![Outcome::Unmeasured; CATALOGUE.len()]);
        self.shown.set(0);
        self.running.set(true);
        let results = use_context::<ResultsCtx>();
        spawn_local(async move {
            let probe_fp = fingerprint::run().await;
            if let Some(r) = results {
                let _ = r.fingerprint.try_set(Some(probe_fp));
            }
            let online = control_ok().await;
            for (i, t) in CATALOGUE.iter().enumerate() {
                let outcome = match t.kind {
                    Kind::Network { url } if online => probe(&target(url)).await,
                    Kind::Network { .. } => Outcome::Unmeasured,
                    Kind::Canvas => from_reading(probe_fp.canvas.0),
                    Kind::Audio => from_reading(probe_fp.audio.0),
                };
                if !self.latest.is(id) {
                    return;
                }
                let _ = self.outcomes.try_update(|o| o[i] = outcome);
                let _ = self.shown.try_set(i + 1);
            }
            let _ = self.running.try_set(false);
            if let (Some(r), Some(all)) = (results, self.outcomes.try_get_untracked()) {
                let _ = r.trackers.try_set(Some(all));
            }
        });
    }
}

impl Default for TrackerState {
    fn default() -> Self {
        Self::new()
    }
}
