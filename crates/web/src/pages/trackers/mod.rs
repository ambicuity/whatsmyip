// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Trackers Snapshots": the Ad, Tracker & Telemetry Blocking test and CLI quick access.
//! Nothing leaves for a tracker host until the visitor presses Run.

mod run;

pub use run::{TrackerState, set_base_override, set_control_override};

use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::ip_info::{identity, summary};
use crate::pages::values::{NA, copy_flash};
use crate::visitor::VisitorCtx;
use leptos::prelude::*;
use shared::trackers::{CATALOGUE, Outcome, Tally, tally, verdict};

pub const TRACKERS: &str = "Ad & Tracker Blocking";
const CLI: &str = "curl whatsmyip.riteshrana.engineer";

fn risk_color(risk: &str) -> &'static str {
    match risk {
        "Critical" => "var(--red)",
        "High" => "#EA580C",
        _ => "#D97706",
    }
}

fn pill_class(o: Outcome) -> &'static str {
    match o {
        Outcome::Blocked | Outcome::Protected => "tr-pill green",
        Outcome::Allowed | Outcome::Exposed => "tr-pill red",
        _ => "tr-pill",
    }
}

fn rows(state: TrackerState) -> impl IntoView {
    CATALOGUE
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let outcome = move || state.outcomes.with(|o| o.get(i).copied().unwrap_or_default());
            let lit = move || i < state.shown.get();
            view! {
                <div class="tr-row" style:opacity=move || if lit() { "1" } else { "0.15" }>
                    <span class="tr-name"><span class="tr-logo" style:background=t.logo>{t.initial}</span><span class="tr-ellipsis">{t.name}</span></span>
                    <span>{t.kind_label}</span>
                    <span class="tr-wrap">{t.domain}</span>
                    <span style:color=risk_color(t.risk)>{t.risk}</span>
                    <span class=move || pill_class(outcome())>{move || outcome().label()}</span>
                </div>
            }
        })
        .collect_view()
}

/// Totals of the rows resolved so far; `None` before any run.
fn live_tally(state: TrackerState) -> Option<Tally> {
    (state.shown.get() > 0).then(|| state.outcomes.with(|o| tally(o)))
}

fn head_total(state: TrackerState) -> impl IntoView {
    move || match live_tally(state) {
        None => view! { <span class="tr-total">"Not run yet"</span> }.into_any(),
        Some(t) if t.answered == 0 && !state.running.get() => {
            view! { <span class="tr-total">{format!("Requests blocked: {NA}")}</span> }.into_any()
        }
        Some(t) => {
            let pct = match (t.percent, verdict(&t)) {
                (Some(p), Some(v)) => format!("({p:.1}% requests blocked · {v})"),
                _ => format!("({NA})"),
            };
            view! {
                <span class="tr-total"><span class="tr-ring"></span>{format!("{} / {} BLOCKED", t.blocked, t.answered)}" "<span class="tr-pct">{pct}</span></span>
            }
            .into_any()
        }
    }
}

fn tile(k: &'static str, v: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! { <div class="tr-tile"><span class="tr-tile-k">{k}</span><span class="tr-tile-v">{v}</span></div> }
}

fn side(state: TrackerState) -> impl IntoView {
    let count = move |f: fn(&Tally) -> usize| {
        move || live_tally(state).map_or_else(|| NA.to_string(), |t| f(&t).to_string())
    };
    // Request counts mean nothing when no request could be judged.
    let requests = move |f: fn(&Tally) -> usize| {
        move || {
            live_tally(state)
                .filter(|t| t.answered > 0)
                .map_or_else(|| NA.to_string(), |t| f(&t).to_string())
        }
    };
    let label = move || {
        let n = state.shown.get();
        match (state.running.get(), n) {
            (true, _) => format!("Testing {n}/{}…", CATALOGUE.len()),
            (false, 0) => "Run blocking test".to_string(),
            (false, _) => "Re-run blocking test".to_string(),
        }
    };
    view! {
        <div class="tr-side">
            {tile("Trackers Intercepted", requests(|t| t.blocked))}
            {tile("Scripts Blocked", requests(|t| t.scripts))}
            {tile("Fingerprint Attempts Neutralized", count(|t| t.fingerprint))}
            <button class="tr-run" disabled=move || state.running.get() on:click=move |_| state.run()>
                <Icon id="i-refresh" size=15 />{label}
            </button>
        </div>
    }
}

fn ad_card(state: TrackerState, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="tr-card" class:active=move || active.get() data-part="trackers">
            <div class="tr-head">
                <span class="tr-title"><Icon id="i-ban" size=16 />"AD, TRACKER & TELEMETRY BLOCKING TEST"</span>
                {head_total(state)}
            </div>
            <div class="tr-body">
                <div class="tr-scroll">
                    <div class="tr-table">
                        <div class="tr-row tr-cols"><span>"TRACKER / NETWORK"</span><span>"TYPE"</span><span>"ENDPOINT / DOMAIN"</span><span>"RISK LEVEL"</span><span>"STATUS"</span></div>
                        {rows(state)}
                    </div>
                </div>
                {side(state)}
            </div>
        </div>
    }
}

fn cli_bar() -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let done = move || copied.get() == Some("cli");
    view! {
        <div class="tr-cli">
            <span class="tr-title"><Icon id="icon-terminal" size=16 />"CLI QUICK ACCESS"</span>
            <div class="tr-cli-box">
                <span class="tr-cli-cmd">{CLI}</span>
                <button class="tr-cli-copy" title="Copy" aria-label="Copy"
                    style:color=move || if done() { "var(--green-text)" } else { "var(--text-2)" }
                    on:click=move |_| copy_flash(CLI, "cli", copied)>
                    {move || view! { <Icon id=if done() { "i-check" } else { "i-copy" } size=14 /> }}
                </button>
            </div>
        </div>
    }
}

#[component]
pub fn TrackersPage(
    #[prop(into)] tool: Signal<String>,
    /// Tests pass their own state to drive a run.
    #[prop(optional)]
    state: Option<TrackerState>,
) -> impl IntoView {
    let state = state.unwrap_or_default();
    fit::refit_on(move || {
        state.shown.track();
    });
    let active = Signal::derive(move || tool.get() == TRACKERS);
    let visitor = use_context::<VisitorCtx>();
    view! {
        <div class="tr" data-screen="trackers">
            {visitor.map(|v| view! { {identity(v, "COPY IP")} {summary(v)} })}
            {ad_card(state, active)}
            {cli_bar()}
        </div>
    }
}
