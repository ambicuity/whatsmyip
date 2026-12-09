// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Measurements taken inside the browser. Every browser API that is missing or throws gives
//! "unknown", never a guess. Only `rtt`, `speed`, `routing` (our API) and `stun` (Cloudflare
//! STUN, on the pages that need it) send anything.

pub mod doh;
pub mod fingerprint;
pub mod gpu;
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
