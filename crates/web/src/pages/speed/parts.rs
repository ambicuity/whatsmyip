// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Speed page's throughput card, glass globe and the Global Latency card (Phase 4).

use super::SpeedState;
use crate::components::charts::{Spark, SparkVariant};
use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::speed::{Phase, SpeedRun};
use crate::probe::timing;
use crate::visitor::{Load, use_visitor};
use leptos::prelude::*;
use shared::connectivity::protocol_name;
use shared::netstats::{bufferbloat, scaled};

const LATER: &str = "Runs with the server-side tools (coming soon).";
const NOT_RUN: &str = "Not run yet";

/// The protocol of the last run, else of the page load.
pub(crate) fn protocol(state: SpeedState) -> String {
    let p = state
        .done
        .with(|d| d.as_ref().and_then(|r| r.protocol.clone()))
        .or_else(|| timing::page_load().protocol);
    protocol_name(p.as_deref()).to_string()
}

fn ms(v: Option<f64>, digits: usize) -> String {
    v.map_or_else(|| NA.to_string(), |v| format!("{v:.digits$} ms"))
}

/// Mbps for one direction: live while it runs, then the run's result.
fn mbps(state: SpeedState, upload: bool) -> String {
    let phase = if upload {
        Phase::Upload
    } else {
        Phase::Download
    };
    if state.running.get() {
        return state.live.with(|p| match p {
            Some(p) if p.phase == phase => p
                .mbps
                .map_or_else(|| "…".into(), |m| format!("{m:.1} Mbps")),
            _ => "…".into(),
        });
    }
    state.done.with(|d| match d {
        None => NOT_RUN.into(),
        Some(r) => (if upload { r.up_mbps } else { r.down_mbps })
            .map_or_else(|| NA.into(), |m| format!("{m:.1} Mbps")),
    })
}

fn progress(state: SpeedState, upload: bool) -> f64 {
    let pct = state.live.with(|p| p.map_or(0.0, |p| f64::from(p.pct)));
    let done = state.done.with(Option::is_some) && !state.running.get();
    match (done, upload) {
        (true, _) => 1.0,
        (false, false) => (pct / 50.0).min(1.0),
        (false, true) => ((pct - 50.0) / 50.0).clamp(0.0, 1.0),
    }
}

fn finished<T>(state: SpeedState, f: impl Fn(&SpeedRun) -> T) -> Option<T> {
    state
        .done
        .with(|d| d.as_ref().filter(|_| !state.running.get()).map(f))
}

fn grade(r: &SpeedRun) -> Option<&'static str> {
    bufferbloat(r.idle.median, r.loaded.median).map(|g| g.label())
}

fn stat(
    k: &'static str,
    v: impl Fn() -> String + Send + Sync + 'static,
    first: bool,
) -> impl IntoView {
    view! { <div class="sp-stat" class:first=first><span class="sp-stat-k">{k}</span><span class="sp-stat-v">{v}</span></div> }
}

fn meter(state: SpeedState, upload: bool) -> impl IntoView {
    let trace = if upload {
        state.up_trace
    } else {
        state.down_trace
    };
    let samples = Signal::derive(move || trace.with(|t| scaled(t)));
    let at = Signal::derive(move || progress(state, upload));
    let variant = if upload {
        SparkVariant::Upload
    } else {
        SparkVariant::Download
    };
    view! { <div class="sp-meter"><Spark variant=variant samples=samples progress=at /></div> }
}

pub(crate) fn throughput(state: SpeedState, active: Signal<bool>) -> impl IntoView {
    let ping = move || ms(finished(state, |r| r.idle.median).flatten(), 1);
    let jitter = move || ms(finished(state, |r| r.idle.jitter).flatten(), 1);
    let loss = move || {
        finished(state, |r| r.idle.loss_pct)
            .flatten()
            .map_or_else(|| NA.to_string(), |l| format!("{l:.2}%"))
    };
    let bloat = move || finished(state, grade).flatten().unwrap_or(NA).to_string();
    let bloat_line = move || {
        finished(state, grade)
            .flatten()
            .map_or_else(|| NA.to_string(), |g| format!("Grade {g}"))
    };
    let error = move || finished(state, |r| r.error.clone()).flatten();
    view! {
        <div class="sp-card" class:active=move || active.get() data-part="speed">
            <span class="sp-card-title"><Icon id="icon-speed" size=16 />"SPEED TEST THROUGHPUT"</span>
            <div class="sp-body">
                <span class="sp-k">"DOWNLOAD"</span>
                <span class="sp-big">{move || mbps(state, false)}</span>
                <span class="sp-sub">"Ping: "{ping}" "<span class="sp-bar">"|"</span>" Jitter: "{jitter}</span>
                {meter(state, false)}
                <div class="sp-rule"></div>
                <span class="sp-k">"UPLOAD"</span>
                <span class="sp-big">{move || mbps(state, true)}</span>
                <span class="sp-sub">"Request Loss: "{loss}" "<span class="sp-bar">"|"</span>" Bufferbloat: "{bloat_line}</span>
                {meter(state, true)}
                {move || error().map(|e| view! { <span class="sp-error">{e}</span> })}
                <div class="sp-stats">
                    {stat("Ping", ping, true)}
                    {stat("Jitter", jitter, false)}
                    {stat("Request Loss", loss, false)}
                    {stat("Bufferbloat", bloat, false)}
                    {stat("Tested Server", move || state.server.get().unwrap_or_else(|| NA.to_string()), false)}
                </div>
            </div>
        </div>
    }
}

fn on_off(on: RwSignal<bool>) -> &'static str {
    if on.get() { "ON" } else { "OFF" }
}

pub(crate) fn globe_panel() -> impl IntoView {
    let visitor = use_visitor();
    let (rotate, ping, arcs) = (
        RwSignal::new(true),
        RwSignal::new(true),
        RwSignal::new(true),
    );
    let origin = Signal::derive(move || {
        visitor.info.with(|l| match l {
            Load::Ready(i) => i.lat.zip(i.lng),
            _ => None,
        })
    });
    view! {
        <div class="sp-card sp-globe">
            <span class="sp-card-title"><Icon id="icon-globe" size=16 />"3D GLOBE LATENCY ARCS & VISUALIZER"</span>
            <div class="sp-globe-stage">
                <div class="sp-globe-canvas">
                    <Globe variant=GlobeVariant::Panel glass=true rotate=rotate satellite=false ping=ping arcs=arcs origin=origin targets=Signal::derive(Vec::new) />
                </div>
                <div class="sp-globe-left">
                    <button class="sp-chip" on:click=move |_| rotate.update(|v| *v = !*v)>{move || format!("Rotation: Auto [Toggle {}]", on_off(rotate))}</button>
                    <span class="sp-chip">"Layer: Dot Matrix"</span>
                </div>
                <div class="sp-globe-right">
                    <button class="sp-chip" on:click=move |_| ping.update(|v| *v = !*v)><Icon id="i-activity" size=14 />{move || format!("Ping Trace [{}]", on_off(ping))}</button>
                    <button class="sp-chip" on:click=move |_| arcs.update(|v| *v = !*v)><Icon id="i-spline" size=14 />{move || format!("Arc Visualizer [{}]", on_off(arcs))}</button>
                </div>
            </div>
        </div>
    }
}

pub(crate) fn edges(active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="sp-card sp-edges" class:active=move || active.get() data-part="latency">
            <span class="sp-card-title plain"><Icon id="i-clock" size=16 />"GLOBAL EDGE LATENCY MATRIX (CF ANYCAST)"</span>
            <span class="sp-notrun"><Icon id="icon-shield" size=13 />"NOT RUN"</span>
            <span class="sp-note">{LATER}</span>
        </div>
    }
}
