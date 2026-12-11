// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Rust Axum API & GeoIP Engine" card: `/api/health`, the browser's own timing of it, and
//! `/api/status` (the API's hourly record, request rate and memory), read once on open.

use crate::components::icon::Icon;
use crate::net::{get_json, timed_get};
use crate::pages::research::Query;
use crate::pages::values::NA;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use shared::api::{Status, StatusBar};
use std::cell::Cell;
use std::time::Duration;

const HEALTH_PATH: &str = "/api/health";
const STATUS_PATH: &str = "/api/status";
const MIB: f64 = 1_048_576.0;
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
    pub status: RwSignal<Query<Status>>,
}

impl ServiceState {
    pub fn new() -> Self {
        Self {
            health: RwSignal::new(Query::Idle),
            samples: RwSignal::new(Vec::new()),
            status: RwSignal::new(Query::Idle),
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

    /// Fetches the uptime record, request rate and memory once.
    pub fn load_status(self) {
        self.status.set(Query::Busy);
        spawn_local(async move {
            let q = match get_json::<Status>(STATUS_PATH).await {
                Ok(s) => Query::Done(s),
                Err(e) => Query::from_error(&e),
            };
            let _ = self.status.try_set(q);
        });
    }

    /// `96.67%` from the record, when there is one.
    pub fn uptime(self) -> Option<String> {
        self.status.with(|q| match q {
            Query::Done(s) => s.uptime_pct.map(|p| format!("{p:.2}%")),
            _ => None,
        })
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
        self.load_status();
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

/// `0.25 req/s` / `42 req/s`, or "not available".
pub fn rate(per_s: Option<f64>) -> String {
    match per_s {
        Some(r) if r < 10.0 => format!("{r:.2} req/s"),
        Some(r) => format!("{r:.0} req/s"),
        None => NA.to_string(),
    }
}

/// `22.5 MiB` of resident memory, or "not available".
pub fn memory(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| NA.to_string(), |b| format!("{:.1} MiB", b as f64 / MIB))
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
        Query::Done(_) => {
            let label = state.uptime().map_or_else(
                || "OPERATIONAL".to_string(),
                |u| format!("OPERATIONAL · {u}"),
            );
            view! { <span class="br-badge green">{label}</span> }.into_any()
        }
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

/// Bar class and tooltip: all hours up, some up, or no record at all.
pub fn bar_look(b: &StatusBar) -> (&'static str, String) {
    let class = match (b.hours_up, b.hours) {
        (_, 0) | (0, _) => "br-bar nodata",
        (up, hours) if up >= hours => "br-bar up",
        _ => "br-bar part",
    };
    let title = if b.hours == 0 {
        format!("{} UTC: no data", b.start)
    } else {
        format!("{} UTC: up {} of {} hours", b.start, b.hours_up, b.hours)
    };
    (class, title)
}

fn timeline(state: ServiceState) -> impl IntoView {
    let bars = move || {
        let looks: Vec<(&'static str, String)> = state.status.with(|q| match q {
            Query::Done(s) if !s.bars.is_empty() => s.bars.iter().map(bar_look).collect(),
            _ => vec![("br-bar nodata", "No data".to_string()); BARS],
        });
        looks
            .into_iter()
            .map(|(class, title)| view! { <span class=class title=title></span> })
            .collect_view()
    };
    view! {
        <div class="br-timeline">
            <span class="br-k">"Visual Uptime Timeline"</span>
            <div class="br-bars">{bars}</div>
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
                    {metric("Throughput", move || state.status.with(|q| match q {
                        Query::Done(s) => rate(s.requests_per_s),
                        _ => NA.to_string(),
                    }))}
                    {metric("Memory", move || state.status.with(|q| match q {
                        Query::Done(s) => memory(s.memory_bytes),
                        _ => NA.to_string(),
                    }))}
                    {metric("Local GeoIP Lookup", NA)}
                </div>
                {timeline(state)}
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

#[cfg(test)]
mod tests {
    #[test]
    fn memory_is_labelled_in_the_unit_it_is_counted_in() {
        assert_eq!(super::memory(Some(23_592_960)), "22.5 MiB");
        assert_eq!(super::memory(None), super::NA);
    }
}
