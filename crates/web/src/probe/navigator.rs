// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What `navigator`, `screen` and the window say about the browser and the device.

use super::prop;
use leptos::prelude::*;
use wasm_bindgen::JsValue;

/// Browser facts read from `navigator` and the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NavFacts {
    pub ua: String,
    pub platform: String,
    pub languages: Vec<String>,
    pub cookies: bool,
    pub storage: bool,
    /// Do Not Track or Global Privacy Control is sent.
    pub dnt_gpc: bool,
    /// User-Agent Client Hints: platform and `(brand, version)` pairs, when the browser has them.
    pub ua_ch: Option<(String, Vec<(String, String)>)>,
    /// IANA time zone from `Intl`.
    pub timezone: Option<String>,
    pub https: bool,
}

fn string_of(v: Option<JsValue>) -> Option<String> {
    v.and_then(|v| v.as_string())
}

fn languages(nav: &web_sys::Navigator) -> Vec<String> {
    let list: Vec<String> = nav
        .languages()
        .iter()
        .filter_map(|v| v.as_string())
        .collect();
    if list.is_empty() {
        nav.language().into_iter().collect()
    } else {
        list
    }
}

fn dnt_gpc(nav: &JsValue) -> bool {
    let dnt = string_of(prop(nav, "doNotTrack")).is_some_and(|v| v == "1");
    let gpc = prop(nav, "globalPrivacyControl").is_some_and(|v| v.as_bool() == Some(true));
    dnt || gpc
}

fn ua_ch(nav: &JsValue) -> Option<(String, Vec<(String, String)>)> {
    let data = prop(nav, "userAgentData")?;
    let platform = string_of(prop(&data, "platform")).unwrap_or_default();
    let brands = prop(&data, "brands")
        .map(|b| js_sys::Array::from(&b))
        .map(|arr| {
            arr.iter()
                .filter_map(|b| {
                    let brand = string_of(prop(&b, "brand"))?;
                    Some((brand, string_of(prop(&b, "version")).unwrap_or_default()))
                })
                .collect()
        })
        .unwrap_or_default();
    Some((platform, brands))
}

/// The browser's IANA time zone, e.g. `Europe/London`.
pub fn timezone() -> Option<String> {
    let fmt = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    string_of(prop(&fmt.resolved_options(), "timeZone")).filter(|z| !z.is_empty())
}

/// Reads every fact; a missing window gives the defaults.
pub fn read() -> NavFacts {
    let Some(win) = web_sys::window() else {
        return NavFacts::default();
    };
    let nav = win.navigator();
    let nav_js: &JsValue = nav.as_ref();
    NavFacts {
        ua: nav.user_agent().unwrap_or_default(),
        platform: nav.platform().unwrap_or_default(),
        languages: languages(&nav),
        cookies: prop(nav_js, "cookieEnabled").is_some_and(|v| v.as_bool() == Some(true)),
        storage: win.local_storage().ok().flatten().is_some(),
        dnt_gpc: dnt_gpc(nav_js),
        ua_ch: ua_ch(nav_js),
        timezone: timezone(),
        https: win.location().protocol().is_ok_and(|p| p == "https:"),
    }
}

/// Viewport, screen and input facts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Geometry {
    pub vw: u32,
    pub vh: u32,
    pub sw: u32,
    pub sh: u32,
    pub dpr: f64,
    pub depth: u32,
    pub touch: u32,
}

fn num(v: Result<JsValue, JsValue>) -> u32 {
    v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u32
}

pub fn geometry() -> Geometry {
    let Some(win) = web_sys::window() else {
        return Geometry::default();
    };
    let screen = prop(win.as_ref(), "screen");
    let screen_num = |k: &str| {
        screen
            .as_ref()
            .and_then(|s| prop(s, k))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as u32
    };
    Geometry {
        vw: num(win.inner_width()),
        vh: num(win.inner_height()),
        sw: screen_num("width"),
        sh: screen_num("height"),
        dpr: win.device_pixel_ratio(),
        depth: screen_num("colorDepth"),
        touch: win.navigator().max_touch_points().max(0) as u32,
    }
}

/// The viewport size, updated on resize until the owner is cleaned up.
pub fn use_viewport() -> Signal<(u32, u32)> {
    let g = geometry();
    let size = RwSignal::new((g.vw, g.vh));
    let handle = window_event_listener(leptos::ev::resize, move |_| {
        let g = geometry();
        size.try_set((g.vw, g.vh));
    });
    on_cleanup(move || handle.remove());
    size.into()
}
