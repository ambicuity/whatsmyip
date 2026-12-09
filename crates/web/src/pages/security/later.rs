// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! In-depth DNS Leak and IP Blocklist cards. Both need the server-side tools (Phase 4), so
//! they say "not run" instead of showing sample resolvers or lists.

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

pub fn blocklist_card(active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="sc-card sc-pad" class:active=move || active.get() data-part="blocklist">
            <div class="sc-spread">
                <span class="sc-title"><Icon id="i-ban" size=17 style="color:var(--red);" />"IP BLOCKLIST CHECK"</span>
                <button class="sc-recheck" disabled title=LATER><Icon id="i-refresh" size=12 />"Re-check"</button>
            </div>
            <div class="sc-gauge-row">
                <div class="sc-gauge">
                    <svg width="100" height="56" viewBox="0 0 120 66" aria-hidden="true"><path d="M10 60 A50 50 0 0 1 110 60" fill="none" stroke="var(--track)" stroke-width="7" stroke-linecap="round"></path></svg>
                    <span class="sc-gauge-v">"— / —"</span>
                </div>
                <div class="sc-gauge-text"><span class="sc-k">"Flagged Blocklists"</span>{not_run()}</div>
            </div>
            <span class="sc-note">{LATER}</span>
        </div>
    }
}
