// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Round trips to our own API, timed in the browser.

use super::{now_ms, sleep};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, AbortSignal, RequestCache, RequestCredentials, RequestInit, Response,
};

/// A round trip that takes longer than this counts as lost.
const PING_DEADLINE_MS: i32 = 5000;

/// A no-store, no-cookie request with `method` that `signal` can abort.
pub(crate) fn init(method: &str, signal: &AbortSignal) -> RequestInit {
    let init = RequestInit::new();
    init.set_method(method);
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    init.set_signal(Some(signal));
    init
}

/// Aborts `ctl` after `ms`; returns the timer to clear.
pub(crate) fn abort_after(ctl: &AbortController, ms: i32) -> Option<i32> {
    let ctl = ctl.clone();
    let abort = wasm_bindgen::closure::Closure::once_into_js(move || ctl.abort());
    web_sys::window()?
        .set_timeout_with_callback_and_timeout_and_arguments_0(abort.unchecked_ref(), ms)
        .ok()
}

/// One GET to `url` with its body read, in ms; `None` when it failed or timed out.
pub async fn ping(url: &str) -> Option<f64> {
    let win = web_sys::window()?;
    let ctl = AbortController::new().ok()?;
    let timer = abort_after(&ctl, PING_DEADLINE_MS);
    let start = now_ms()?;
    let answer =
        JsFuture::from(win.fetch_with_str_and_init(url, &init("GET", &ctl.signal()))).await;
    let read = match answer.ok().and_then(|a| a.dyn_into::<Response>().ok()) {
        Some(r) if r.ok() => match r.text() {
            Ok(p) => JsFuture::from(p).await.is_ok(),
            Err(_) => false,
        },
        _ => false,
    };
    let end = now_ms()?;
    if let Some(t) = timer {
        win.clear_timeout_with_handle(t);
    }
    read.then(|| (end - start).max(0.0))
}

/// `n` pings one after another, `gap_ms` apart; one entry per attempt.
pub async fn series(url: &str, n: usize, gap_ms: i32) -> Vec<Option<f64>> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(ping(url).await);
        if gap_ms > 0 && i + 1 < n {
            sleep(gap_ms).await;
        }
    }
    out
}
