// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Speed Latency" for Speed Test and Global Latency Test. The speed test starts only
//! when the visitor presses the button and runs against the IPv4-only host (this site's own
//! host when that cannot be reached). Global Latency needs the server-side tools (Phase 4).

mod latency;
mod parts;

use crate::pages::values::NA;
use crate::probe::rtt;
use crate::probe::speed::{self, Phase, Progress, SpeedRun};
use crate::visitor::{Load, use_results, use_visitor};
use latency::Latency;
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::connectivity::{ipv4_origin, stack_label};
use shared::format::mark_if_approximate;
use shared::labels;
use shared::netstats::{bufferbloat_of, scaled};
use shared::results::SpeedResult;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const SPEED: &str = "Speed Test";
pub const LATENCY: &str = "Global Latency Test";

/// The test's state: idle until `run`.
#[derive(Clone, Copy)]
pub struct SpeedState {
    pub running: RwSignal<bool>,
    /// The latest progress report of the current run.
    pub live: RwSignal<Option<Progress>>,
    /// Throughput readings during each direction (Mbps), for the meters.
    pub down_trace: RwSignal<Vec<f64>>,
    pub up_trace: RwSignal<Vec<f64>>,
    /// The last finished run.
    pub done: RwSignal<Option<SpeedRun>>,
    /// Host the test ran against.
    pub server: RwSignal<Option<String>>,
    /// Why the latest run ended early; kept apart so a refused retest leaves `done` alone.
    pub error: RwSignal<Option<String>>,
    /// True while the server has asked us to wait before testing again.
    pub held: RwSignal<bool>,
    alive: StoredValue<Arc<AtomicBool>>,
}

impl SpeedState {
    pub fn new() -> Self {
        Self {
            running: RwSignal::new(false),
            live: RwSignal::new(None),
            down_trace: RwSignal::new(Vec::new()),
            up_trace: RwSignal::new(Vec::new()),
            done: RwSignal::new(None),
            server: RwSignal::new(None),
            error: RwSignal::new(None),
            held: RwSignal::new(false),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
        }
    }

    fn report(self, p: Progress) {
        let _ = self.live.try_set(Some(p));
        let trace = match p.phase {
            Phase::Download => self.down_trace,
            Phase::Upload => self.up_trace,
            _ => return,
        };
        if let Some(m) = p.mbps {
            let _ = trace.try_update(|t| t.push(m));
        }
    }

    /// Takes a finished run. One that measured nothing keeps the last result on screen;
    /// a server "wait" holds the button for as long as it asked.
    fn settle(self, got: SpeedRun) {
        let _ = self.error.try_set(got.error.clone());
        if let Some(s) = got.retry_after_s {
            self.hold(s);
        }
        let measured = got.down_mbps.is_some() || got.up_mbps.is_some();
        if measured || self.done.with_untracked(Option::is_none) {
            let _ = self.done.try_set(Some(got));
        }
        let _ = self.running.try_set(false);
    }

    fn hold(self, secs: u32) {
        let _ = self.held.try_set(true);
        set_timeout(
            move || {
                let _ = self.held.try_set(false);
            },
            std::time::Duration::from_secs(u64::from(secs)),
        );
    }

    /// Starts a test; ignored while one runs or while the server asked us to wait.
    pub fn run(self) {
        if self.running.get_untracked() || self.held.get_untracked() {
            return;
        }
        self.running.set(true);
        self.live.set(None);
        self.error.set(None);
        self.down_trace.set(Vec::new());
        self.up_trace.set(Vec::new());
        let alive = self.alive.get_value();
        spawn_local(async move {
            let (base, server) = pick_server().await;
            let _ = self.server.try_set(Some(server));
            let got = speed::run(&base, &alive, move |p| self.report(p)).await;
            self.settle(got);
        });
    }
}

impl Default for SpeedState {
    fn default() -> Self {
        Self::new()
    }
}

/// The IPv4-only host when it answers, else this site (IPv6-only visitors); with the host
/// name shown as "Tested Server".
async fn pick_server() -> (String, String) {
    let host = web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .unwrap_or_default();
    if let Some(origin) = ipv4_origin(&host)
        && rtt::ping(&format!("{origin}/api/health")).await.is_some()
    {
        let name = origin.trim_start_matches("https://").to_string();
        return (origin, name);
    }
    (String::new(), host)
}

/// The run as the results the rest of the site shows; `None` unless both directions and
/// the idle latency were measured.
fn as_result(r: &SpeedRun, down_trace: &[f64], server: Option<String>) -> Option<SpeedResult> {
    Some(SpeedResult {
        down_mbps: r.down_mbps?,
        up_mbps: r.up_mbps?,
        ping_ms: r.idle.median?,
        samples: scaled(down_trace),
        jitter_ms: r.idle.jitter,
        loss_pct: r.idle.loss_pct,
        bufferbloat: bufferbloat_of(&r.idle, &r.loaded).map(|g| g.label().to_string()),
        server,
    })
}

fn identity() -> impl IntoView {
    let (visitor, results) = (use_visitor(), use_results());
    let info = move || {
        visitor.info.with(|l| match l {
            Load::Ready(i) => Some(i.clone()),
            _ => None,
        })
    };
    let https = web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .as_deref()
        == Some("https:");
    let tag = move || {
        info().map(|i| {
            let f = labels::family(&i.ip);
            if https {
                format!("[{f}] [SECURE]")
            } else {
                format!("[{f}]")
            }
        })
    };
    let isp = move || {
        info()
            .map(|i| {
                let org = i.org.clone().unwrap_or_else(|| NA.to_string());
                i.asn_number
                    .map_or(org.clone(), |n| format!("{org} (AS{n})"))
            })
            .unwrap_or_else(|| NA.to_string())
    };
    let place = move || {
        info()
            .and_then(|i| {
                let parts: Vec<String> = [i.city.clone(), i.region.clone()]
                    .into_iter()
                    .flatten()
                    .collect();
                (!parts.is_empty()).then(|| mark_if_approximate(parts.join(", "), &i))
            })
            .unwrap_or_else(|| NA.to_string())
    };
    let stack = move || {
        results.connectivity.with(|c| {
            c.as_ref()
                .map(|c| title_case(stack_label(c.v4.is_some(), c.v6.is_some())))
        })
    };
    view! {
        <div class="sp-ident">
            <span class="sp-ip">{move || info().map(|i| i.ip).unwrap_or_else(|| NA.to_string())}</span>
            {move || tag().map(|t| view! { <span class="sp-tag">{t}</span> })}
            <span class="sp-dot">"·"</span><span>"ISP: "{isp}</span>
            <span class="sp-dot">"·"</span><span>"Location: "{place}</span>
            {move || stack().map(|s| view! { <span class="sp-dot">"·"</span><span>{s}</span> })}
        </div>
    }
}

/// `DUAL-STACK ACTIVE` → `Dual-Stack Active`, as the design writes it here.
fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let lower = w.to_lowercase().replace("ipv", "IPv");
            let mut c = lower.chars();
            c.next()
                .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
        .replace("-stack", "-Stack")
}

fn latency_label(lat: Latency) -> String {
    if lat.busy.get() {
        format!("TESTING… {}%", lat.progress())
    } else if lat.idle() {
        "RUN TEST".into()
    } else {
        "RETEST NOW".into()
    }
}

fn run_label(state: SpeedState) -> String {
    if state.running.get() {
        let pct = state.live.with(|p| p.map_or(0, |p| p.pct));
        format!("TESTING… {pct}%")
    } else if state.done.with(Option::is_some) {
        "RETEST NOW".into()
    } else {
        "RUN TEST".into()
    }
}

#[component]
pub fn SpeedPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let state = SpeedState::new();
    let alive = state.alive.get_value();
    on_cleanup(move || alive.store(false, Ordering::Relaxed));
    let results = use_results();
    Effect::new(move |_| {
        if let Some(r) = state.done.get() {
            let made = as_result(
                &r,
                &state.down_trace.get_untracked(),
                state.server.get_untracked(),
            );
            if made.is_some() {
                results.speed.set(made);
            }
        }
    });
    let lat = Latency::new();
    on_cleanup(move || lat.close());
    Effect::new(move |_| {
        if tool.get() == LATENCY && lat.idle() {
            lat.run(results);
        }
    });
    // Arcs go to the regions measured in this visit.
    let targets = Signal::derive(move || {
        results
            .latency
            .with(|l| l.iter().flatten().map(|e| (e.lat, e.lng)).collect())
    });
    let on_latency = move || tool.get() == LATENCY;
    let protocol = Signal::derive(move || parts::protocol(state));
    let active = move |t: &'static str| Signal::derive(move || tool.get() == t);
    view! {
        <div class="sp-page">
            <div class="sp-top">
                <span class="sp-crumb">"Tools "<span class="sp-slash">"/"</span>" "<span class="sp-crumb-here">"Speed Test & Global Latency Test"</span></span>
                <div class="sp-head">
                    <div class="sp-head-text">
                        <h1>"SPEED TEST & GLOBAL LATENCY"</h1>
                        {identity()}
                    </div>
                    <div class="sp-actions">
                        <button class="sp-proto" title="The protocol your browser used; it cannot be chosen.">"Protocol: "{protocol}</button>
                        <button class="sp-run" class:busy=move || if on_latency() { lat.busy.get() } else { state.running.get() } disabled=move || !on_latency() && state.held.get() on:click=move |_| if on_latency() { lat.run(results) } else { state.run() }>
                            <crate::components::icon::Icon id="i-refresh" size=16 />{move || if on_latency() { latency_label(lat) } else { run_label(state) }}
                        </button>
                    </div>
                </div>
            </div>
            <div class="sp-grid">
                {parts::throughput(state, active(SPEED))}
                {parts::globe_panel(targets)}
            </div>
            {latency::card(lat, active(LATENCY))}
        </div>
    }
}
