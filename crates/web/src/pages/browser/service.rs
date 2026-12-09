// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Rust Axum API & GeoIP Engine" card: what `/api/health` and the browser's own timing of
//! it can say. Uptime history, throughput and memory have no source until Phase 4.

use crate::components::icon::Icon;
use crate::net::{get_json, timed_get};
use crate::pages::research::Query;
use crate::pages::values::NA;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use std::cell::Cell;
use std::time::Duration;

const HEALTH_PATH: &str = "/api/health";
/// How often the page times `/api/health`, and how many samples the average keeps.
const POLL: Duration = Duration::from_secs(5);
const KEEP: usize = 10;
/// Bars in the uptime timeline, as in the design.
const BARS: usize = 60;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Health {
    pub geoip: HealthBuilds,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HealthBuilds {
    pub city: Option<String>,
}

#[derive(Clone, Copy)]
pub struct ServiceState {
    pub health: RwSignal<Query<Health>>,
    /// Round trips to `/api/health` in ms, newest last.
    pub samples: RwSignal<Vec<f64>>,
}

impl ServiceState {
    pub fn new() -> Self {
        Self {
            health: RwSignal::new(Query::Idle),
            samples: RwSignal::new(Vec::new()),
        }
    }

    /// Fetches the health document.
    pub fn load(self) {
        self.health.set(Query::Busy);
        spawn_local(async move {
            let q = match get_json::<Health>(HEALTH_PATH).await {
                Ok(h) => Query::Done(h),
                Err(e) => Query::from_error(&e),
            };
            let _ = self.health.try_set(q);
        });
    }

    fn sample(self) {
        spawn_local(async move {
            if let Ok(ms) = timed_get(HEALTH_PATH).await {
                let _ = self.samples.try_update(|v| {
                    v.push(ms);
                    let extra = v.len().saturating_sub(KEEP);
                    v.drain(..extra);
                });
            }
        });
    }

    /// Loads, then times `/api/health` every 5 s until the owner is cleaned up.
    pub fn start(self) {
        self.load();
        self.sample();
        POLLS.with(|n| n.set(n.get() + 1));
        let handle = set_interval_with_handle(move || self.sample(), POLL).ok();
        on_cleanup(move || {
            POLLS.with(|n| n.set(n.get().saturating_sub(1)));
            if let Some(h) = handle {
                h.clear();
            }
        });
    }
}

impl Default for ServiceState {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    static POLLS: Cell<usize> = const { Cell::new(0) };
}

/// Health pollers still running (for tests: each must stop on unmount).
pub fn active_polls() -> usize {
    POLLS.with(Cell::get)
}

/// `4.2ms` from the samples, or "not available".
pub fn mean_ms(samples: &[f64]) -> String {
    if samples.is_empty() {
        return NA.to_string();
    }
    format!(
        "{:.1}ms",
        samples.iter().sum::<f64>() / samples.len() as f64
    )
}

fn metric(k: &'static str, v: impl IntoView + 'static) -> impl IntoView {
    view! { <div class="br-metric"><span class="br-k">{k}</span><span class="br-big">{v}</span></div> }
}

fn gateway(icon: &'static str, k: &'static str, v: Signal<String>) -> impl IntoView {
    view! {
        <div class="br-gw">
            <span class="br-gw-k"><Icon id=icon size=13 />{k}</span>
            <span class="br-gw-v" class:na=move || v.with(|v| v == NA)>{v}</span>
        </div>
    }
}

fn badge(state: ServiceState) -> impl IntoView {
    move || match state.health.get() {
        Query::Done(_) => view! { <span class="br-badge green">"OPERATIONAL"</span> }.into_any(),
        Query::Failed { .. } => view! {
            <span class="br-badge-row">
                <span class="br-badge red">"UNREACHABLE"</span>
                <button class="br-retry" on:click=move |_| state.load()>"Retry"</button>
            </span>
        }
        .into_any(),
        _ => view! { <span class="br-badge">"CHECKING…"</span> }.into_any(),
    }
}

fn timeline() -> impl IntoView {
    view! {
        <div class="br-timeline">
            <span class="br-k">"Visual Uptime Timeline"</span>
            <div class="br-bars">
                {(0..BARS).map(|_| view! { <span class="br-bar" title="No history yet"></span> }).collect_view()}
            </div>
            <div class="br-bars-legend"><span>"30 days ago"</span><span>"Today"</span></div>
        </div>
    }
}

fn database(state: ServiceState) -> impl IntoView {
    let synced = move || match state.health.get() {
        Query::Done(Health {
            geoip: HealthBuilds { city: Some(d) },
        }) => format!("Synced (Updated {d})"),
        _ => NA.to_string(),
    };
    view! {
        <div class="br-db">
            <span class="br-db-mark">"R"</span>
            <span class="br-db-text"><span class="br-db-name">"GeoLite2-City.mmdb"</span><span class="br-k">{synced}</span></span>
        </div>
    }
}

/// IPv4 / IPv6 gateway values from the visitor's own address family.
#[derive(Clone, Copy)]
pub struct Gateways {
    pub v4: Signal<String>,
    pub v6: Signal<String>,
}

#[component]
pub fn ServiceCard(
    state: ServiceState,
    #[prop(into)] active: Signal<bool>,
    #[prop(optional)] gateways: Option<Gateways>,
) -> impl IntoView {
    let na = || Signal::derive(|| NA.to_string());
    let gw = gateways.unwrap_or(Gateways { v4: na(), v6: na() });
    view! {
        <div class="br-card" class:active=move || active.get() data-part="service">
            <div class="br-card-head spread">
                <span class="br-title"><Icon id="i-cpu" size=17 />"Rust Axum API & GeoIP Engine"</span>
                {badge(state)}
            </div>
            <div class="br-body">
                <div class="br-metrics">
                    {metric("Avg Latency", move || state.samples.with(|s| mean_ms(s)))}
                    {metric("Throughput", NA)}
                    {metric("Memory", NA)}
                    {metric("Local GeoIP Lookup", NA)}
                </div>
                {timeline()}
                <div class="br-split">
                    {database(state)}
                    <div class="br-gws">
                        {gateway("icon-globe", "DNS Anycast", na())}
                        {gateway("i-zap", "IPv4 Gateway", gw.v4)}
                        {gateway("i-zap", "IPv6 Gateway", gw.v6)}
                        {gateway("icon-terminal", "CLI Endpoint (curl)", na())}
                    </div>
                </div>
            </div>
        </div>
    }
}
