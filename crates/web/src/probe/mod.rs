// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Measurements taken inside the browser. Every browser API that is missing or throws gives
//! "unknown", never a guess. Only `rtt`, `speed`, `routing`, `leak` (our API), `stun`
//! (Cloudflare STUN) and `latency` (AWS regional endpoints), each on the page that needs
//! it, send anything.

pub mod doh;
pub mod fingerprint;
pub mod gpu;
pub mod latency;
pub mod leak;
pub mod navigator;
pub mod routing;
pub mod rtt;
pub mod speed;
pub mod stun;
pub mod timing;

use wasm_bindgen::JsValue;

/// `obj[key]`, or `None` when absent, `undefined`, `null` or throwing.
pub(crate) fn prop(obj: &JsValue, key: &str) -> Option<JsValue> {
    js_sys::Reflect::get(obj, &key.into())
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

/// `obj[name](...args)`, or `None` when it is not a function or throws.
pub(crate) fn invoke(obj: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    use wasm_bindgen::JsCast;
    let f = prop(obj, name)?.dyn_into::<js_sys::Function>().ok()?;
    let list: js_sys::Array = args.iter().collect();
    js_sys::Reflect::apply(&f, obj, &list)
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

/// `performance.now()`, or `None` without a window.
pub(crate) fn now_ms() -> Option<f64> {
    web_sys::window()?.performance().map(|p| p.now())
}

/// Waits `ms` milliseconds (returns at once without a window).
pub(crate) async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

/// One timed `no-cors` GET: how long it took, whether it answered (an opaque response
/// counts; a network error does not), and whether `wait_ms` ran out first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Timed {
    pub ms: f64,
    pub answered: bool,
    pub cut_off: bool,
}

/// GETs `url` with no cookies, no cache and no readable response, cut off at `wait_ms`.
pub(crate) async fn timed_get(url: &str, wait_ms: i32) -> Option<Timed> {
    use wasm_bindgen::JsCast;
    use web_sys::{
        AbortController, Request, RequestCache, RequestCredentials, RequestInit, RequestMode,
    };
    let controller = AbortController::new().ok()?;
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_mode(RequestMode::NoCors);
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    init.set_signal(Some(&controller.signal()));
    let request = Request::new_with_str_and_init(url, &init).ok()?;
    let timer = controller.clone();
    leptos::task::spawn_local(async move {
        sleep(wait_ms).await;
        timer.abort();
    });
    let start = now_ms()?;
    let fetch = web_sys::window()?.fetch_with_request(&request);
    let answered = wasm_bindgen_futures::JsFuture::from(fetch)
        .await
        .is_ok_and(|r| r.is_instance_of::<web_sys::Response>());
    let ms = now_ms()? - start;
    let cut_off = controller.signal().aborted() && !answered;
    Some(Timed {
        ms,
        answered,
        cut_off,
    })
}
