// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Icons from `icons.svg`.

use leptos::prelude::*;

/// URL of a symbol in the sprite.
pub fn href(id: &str) -> String {
    format!("icons.svg#{id}")
}

/// An icon from the sprite, sized in CSS pixels. Decorative: hidden from screen readers.
#[component]
pub fn Icon(
    #[prop(into)] id: Signal<String>,
    #[prop(default = 16)] size: u32,
    #[prop(optional)] style: &'static str,
) -> impl IntoView {
    view! {
        <svg width=size height=size style=style aria-hidden="true">
            <use href=move || href(&id.get())></use>
        </svg>
    }
}

/// The design's coloured dot used for the WebRTC tool instead of an svg icon.
#[component]
pub fn WebRtcDot() -> impl IntoView {
    view! {
        <span
            aria-hidden="true"
            style="width:14px;height:14px;flex-shrink:0;border-radius:50%;background:conic-gradient(#EA4335 0 25%,#FBBC05 0 50%,#34A853 0 75%,#4285F4 0);display:grid;place-items:center;"
        ></span>
    }
}
