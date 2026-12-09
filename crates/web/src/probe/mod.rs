// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Measurements taken inside the browser. None of them sends a request; every browser API
//! that is missing or throws gives "unknown", never a guess.

pub mod fingerprint;
pub mod gpu;
pub mod navigator;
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
