// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The design's tool loading state (`WhatsMyIP.dc.html` lines 299–309). Shown only
//! while a tool is really waiting; `step` says what it is waiting for.

use leptos::prelude::*;

/// Skeleton card heights, as in the design.
const SKELETON: [&str; 3] = ["120px", "120px", "120px"];

#[component]
pub fn ToolLoading(
    #[prop(into)] tool: Signal<String>,
    #[prop(into)] step: Signal<String>,
) -> impl IntoView {
    view! {
        <div class="tool-loading" data-screen-label="Loading" role="status" aria-live="polite">
            <div class="tl-head">
                <span class="tl-spin" aria-hidden="true"></span>
                <span class="tl-title">"Running " {move || tool.get()}</span>
                <span class="tl-step">{move || step.get()}</span>
            </div>
            <div class="tl-bar" aria-hidden="true"><div></div></div>
            <div class="tl-skel" aria-hidden="true">
                {SKELETON.map(|h| view! { <div class="tl-shimmer" style:height=h></div> })}
            </div>
            <div class="tl-shimmer" style="height:300px;" aria-hidden="true"></div>
        </div>
    }
}
