// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! In-depth DNS Leak card. It needs the server-side DNS listener (Phase 4), so it says
//! "not run" instead of showing sample resolvers.

use crate::components::icon::Icon;
use leptos::prelude::*;

const LATER: &str = "Runs with the server-side tools (coming soon).";

fn not_run() -> impl IntoView {
    view! { <span class="sc-badge"><Icon id="icon-shield" size=13 />"NOT RUN"</span> }
}

pub fn dns_card(active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="sc-card sc-pad g6" class:active=move || active.get() data-part="dns">
            <span class="sc-title"><Icon id="icon-globe" size=17 style="color:var(--blue);" />"IN-DEPTH DNS LEAK TEST"</span>
            {not_run()}
            <span class="sc-note">{LATER}</span>
        </div>
    }
}
