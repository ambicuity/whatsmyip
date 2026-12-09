// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Browser, viewport and WebGL cards: everything read from the browser itself.

use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::gpu::{self, Gl};
use crate::probe::navigator::{self, NavFacts};
use leptos::prelude::*;
use shared::browser;

fn fact(k: &'static str, v: impl IntoView + 'static) -> impl IntoView {
    view! { <div class="br-fact"><span class="br-k">{k}</span><span class="br-v">{v}</span></div> }
}

#[component]
pub fn ClientCard(nav: NavFacts, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    let f = browser::facts(&nav.ua, &nav.platform);
    let lang = if nav.languages.is_empty() {
        NA.to_string()
    } else {
        nav.languages.join(", ")
    };
    view! {
        <div class="br-card" class:active=move || active.get() data-part="browser">
            <span class="br-card-head br-title"><Icon id="i-window" size=17 />"Browser Information & Platform"</span>
            <div class="br-body">
                <div class="br-facts w150">
                    {fact("OS", f.os)}
                    {fact("Architecture", f.arch)}
                    {fact("Browser", f.browser)}
                    {fact("Language", lang)}
                    {fact("Cookies/LocalStorage", browser::storage_label(nav.cookies, nav.storage))}
                </div>
                <div class="br-ua-wrap">
                    <span class="br-k">"User-Agent"</span>
                    <div class="br-ua">{nav.ua}</div>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn ViewportCard() -> impl IntoView {
    let size = navigator::use_viewport();
    let g = navigator::geometry();
    view! {
        <div class="br-card" data-part="viewport">
            <span class="br-card-head br-title"><Icon id="i-monitor" size=17 />"Viewport & Screen Geometry"</span>
            <div class="br-body br-facts w150 gap16">
                {fact("Viewport", move || { let (w, h) = size.get(); format!("{w} × {h} px") })}
                {fact("Screen Resolution", format!("{} × {} px", g.sw, g.sh))}
                {fact("Device Pixel Ratio", browser::dpr_label(g.dpr))}
                {fact("Color Depth", format!("{}-bit", g.depth))}
                {fact("Orientation", move || { let (w, h) = size.get(); browser::orientation(w, h) })}
                {fact("Touch Support", browser::touch_label(g.touch))}
            </div>
        </div>
    }
}

/// The design's renderer values, or its "Unavailable" set without WebGL.
fn gl_values(gl: Option<Gl>) -> [String; 6] {
    match gl {
        Some(g) => [
            g.version.to_string(),
            "Supported / Enabled".to_string(),
            or_na(g.vendor),
            or_na(g.renderer),
            format!("{0} × {0}", g.max_texture),
            format!("{} active", g.extensions),
        ],
        None => [
            "WebGL".to_string(),
            "Unavailable".to_string(),
            NA.to_string(),
            NA.to_string(),
            NA.to_string(),
            NA.to_string(),
        ],
    }
}

fn or_na(s: String) -> String {
    if s.is_empty() { NA.to_string() } else { s }
}

const IMAGE_ICON: &str = r#"<rect x="3" y="3" width="18" height="18" rx="2"></rect><circle cx="9" cy="9" r="2"></circle><path d="m21 15-3.09-3.09a2 2 0 0 0-2.82 0L6 21"></path>"#;
const CUBE_ICON: &str = r#"<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"></path><path d="m3.3 7 8.7 5 8.7-5"></path><path d="M12 22V12"></path>"#;

#[component]
pub fn GlCard() -> impl IntoView {
    let [ver, support, vendor, renderer, tex, ext] = gl_values(gpu::webgl());
    let fps = gpu::use_fps();
    let fps_text = move || {
        fps.get()
            .map_or_else(|| "Measuring…".to_string(), |n| format!("{n}.0 FPS"))
    };
    view! {
        <div class="br-card" data-part="webgl">
            <span class="br-card-head br-title">
                <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" inner_html=IMAGE_ICON></svg>
                "Canvas & WebGL Renderer Telemetry"
            </span>
            <div class="br-body br-gl">
                <div class="br-gl-art">
                    <svg width="54" height="54" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" inner_html=CUBE_ICON></svg>
                </div>
                <div class="br-facts w130 gl">
                    <div class="br-fact"><span class="br-k">{ver}</span><span class="br-v sm">{support}</span></div>
                    <div class="br-fact"><span class="br-k">"GPU Vendor"</span><span class="br-v sm wrap">{vendor}</span></div>
                    <div class="br-fact"><span class="br-k">"Unmasked Renderer"</span><span class="br-v sm wrap">{renderer}</span></div>
                    <div class="br-fact"><span class="br-k">"Max Texture Size"</span><span class="br-v sm">{tex}</span></div>
                    <div class="br-fact"><span class="br-k">"Extensions"</span><span class="br-v sm">{ext}</span></div>
                    <div class="br-fact"><span class="br-k">"Framerate"</span><span class="br-v sm">{fps_text}</span></div>
                </div>
            </div>
        </div>
    }
}
