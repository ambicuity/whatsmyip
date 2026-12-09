// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! How this page was loaded (protocol, handshake, DNS lookup), from Navigation Timing, and
//! the protocol of our own API requests, from Resource Timing.

use super::{invoke, prop};
use wasm_bindgen::JsValue;

/// `nextHopProtocol` of the page load (`h3`, `h2`, `http/1.1`); `None` when not reported.
pub fn next_hop() -> Option<String> {
    let perf = prop(web_sys::window()?.as_ref(), "performance")?;
    let entries = invoke(&perf, "getEntriesByType", &["navigation".into()])?;
    let first = js_sys::Array::from(&entries).get(0);
    prop(&first, "nextHopProtocol")?
        .as_string()
        .filter(|p| !p.is_empty())
}

/// Page-load timings; a phase that took no time (connection reused, lookup cached) or was
/// not reported is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timing {
    /// TCP and TLS setup (`connectEnd - connectStart`).
    pub handshake_ms: Option<f64>,
    pub dns_ms: Option<f64>,
    pub protocol: Option<String>,
}

fn span(entry: &JsValue, from: &str, to: &str) -> Option<f64> {
    let d = prop(entry, to)?.as_f64()? - prop(entry, from)?.as_f64()?;
    (d.is_finite() && d > 0.0).then_some(d)
}

/// Timings of the page load.
pub fn page_load() -> Timing {
    let entry = web_sys::window()
        .and_then(|w| prop(w.as_ref(), "performance"))
        .and_then(|perf| invoke(&perf, "getEntriesByType", &["navigation".into()]))
        .map(|list| js_sys::Array::from(&list).get(0));
    let Some(entry) = entry.filter(|e| !e.is_undefined()) else {
        return Timing::default();
    };
    Timing {
        handshake_ms: span(&entry, "connectStart", "connectEnd"),
        dns_ms: span(&entry, "domainLookupStart", "domainLookupEnd"),
        protocol: next_hop(),
    }
}

/// `nextHopProtocol` of the latest resource whose URL contains `part` and that shows it
/// (a cross-origin answer without `Timing-Allow-Origin` reports an empty one).
pub fn protocol_of(part: &str) -> Option<String> {
    let perf = prop(web_sys::window()?.as_ref(), "performance")?;
    let list = js_sys::Array::from(&invoke(&perf, "getEntriesByType", &["resource".into()])?);
    list.iter()
        .rev()
        .filter(|e| {
            prop(e, "name")
                .and_then(|n| n.as_string())
                .is_some_and(|n| n.contains(part))
        })
        .find_map(|e| {
            prop(&e, "nextHopProtocol")?
                .as_string()
                .filter(|p| !p.is_empty())
        })
}
