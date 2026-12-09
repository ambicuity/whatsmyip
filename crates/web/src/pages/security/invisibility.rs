// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "INVISIBILITY TEST": the score, its badge, and the six signals it counts.

use super::signals::Audit;
use crate::components::icon::Icon;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::privacy::{self, Reading, SIGNALS, Signal as Sig, Tone};

const FORMULA: &str = "Score = signals hidden ÷ signals measured (needs 3 or more)";

fn row_label(s: Sig) -> &'static str {
    match s {
        Sig::Webrtc => "WebRTC Address Exposure:",
        Sig::Timezone => "Time Zone vs IP Location:",
        Sig::DntGpc => "Do Not Track / GPC:",
        Sig::Canvas => "Canvas Readback:",
        Sig::Audio => "Audio Output:",
        Sig::Trackers => "Tracker Requests:",
    }
}

fn reading_text(r: Reading) -> &'static str {
    match r {
        Reading::Hidden => "Hidden",
        Reading::Exposed => "Exposed",
        Reading::Unmeasured => "not tested",
    }
}

fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Blue => "sc-badge blue",
        Tone::Amber => "sc-badge amber",
        Tone::Red => "sc-badge red",
        Tone::Neutral => "sc-badge",
    }
}

pub fn invisibility_card(audit: Audit, active: Signal<bool>) -> impl IntoView {
    let badge = move || privacy::stealth_badge(audit.score.get());
    let score = move || {
        audit
            .score
            .get()
            .map_or_else(|| NA.to_string(), |s| format!("{s}%"))
    };
    let width = move || format!("{}%", audit.score.get().unwrap_or(0));
    let rows = SIGNALS
        .iter()
        .map(|&s| {
            let r = move || audit.signals.get().get(s);
            view! {
                <div class="sc-irow">
                    <span class="sc-label">{row_label(s)}</span>
                    <span class="sc-text" class:na=move || r() == Reading::Unmeasured>{move || reading_text(r())}</span>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="sc-card sc-pad g6" class:active=move || active.get() data-part="invisibility">
            <span class="sc-title"><Icon id="i-eye" size=17 style="color:var(--text-2);" />"INVISIBILITY TEST"</span>
            <span class=move || tone_class(badge().1)><Icon id="icon-shield" size=13 />{move || badge().0}</span>
            <div class="sc-score">"Invisibility Score:"<span class="sc-score-v">{score}</span></div>
            <div class="sc-track"><div class="sc-fill" style:width=width></div></div>
            <div class="sc-irows">{rows}</div>
            <span class="sc-note">{FORMULA}</span>
        </div>
    }
}
