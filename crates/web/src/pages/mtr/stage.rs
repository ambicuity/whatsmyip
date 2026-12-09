// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The glass globe with the traced hops and the route overlay.

use super::MtrState;
use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::MtrReport;
use shared::mtr::as_path;

/// Located hops in route order.
fn points(r: &MtrReport) -> Vec<(f64, f64)> {
    r.route.iter().filter_map(|h| h.lat.zip(h.lng)).collect()
}

fn route_line(r: &MtrReport) -> String {
    let path = as_path(&r.route);
    if path.is_empty() {
        NA.to_string()
    } else {
        format!("{} → Target", path.join(" → "))
    }
}

fn overlay(r: &MtrReport) -> impl IntoView + use<> {
    let avg = r
        .avg_ms
        .map_or_else(|| NA.to_string(), |a| format!("{a:.1} ms"));
    view! {
        <div class="mt-overlay">
            <span class="mt-ov-title">{format!("Hop 1-{} Route", r.hops)}</span>
            <span class="mt-ov-chip">{route_line(r)}</span>
            <span class="mt-ov-chip">{format!("Avg Latency: {avg}")}</span>
        </div>
    }
}

pub(super) fn globe_stage(state: MtrState) -> impl IntoView {
    let (rotate, ping, arcs) = (
        RwSignal::new(true),
        RwSignal::new(true),
        RwSignal::new(true),
    );
    let pts = Signal::derive(move || {
        state
            .report
            .with(|r| r.as_ref().map(points).unwrap_or_default())
    });
    let origin = Signal::derive(move || pts.with(|p| p.first().copied()));
    let targets = Signal::derive(move || pts.with(|p| p.iter().skip(1).copied().collect()));
    let shade = |on: RwSignal<bool>| {
        move || {
            if on.get() {
                "var(--text)"
            } else {
                "var(--text-2)"
            }
        }
    };
    view! {
        <div class="mt-stage">
            <div class="mt-stage-canvas">
                <Globe variant=GlobeVariant::Panel glass=true rotate=rotate satellite=false ping=ping arcs=arcs origin=origin targets=targets />
            </div>
            <div class="mt-tools">
                <div class="mt-tools-side">
                    <button class="mt-chip" on:click=move |_| rotate.update(|v| *v = !*v)>
                        <Icon id="i-cpu" size=14 />{move || format!("3D VIEW: {}", if rotate.get() { "ON" } else { "OFF" })}
                    </button>
                    <span class="mt-chip"><Icon id="i-layers" size=14 />"TOPOLOGY LAYER"</span>
                </div>
                <div class="mt-tools-side">
                    <button class="mt-chip" style:color=shade(ping) on:click=move |_| ping.update(|v| *v = !*v)>
                        <Icon id="i-activity" size=14 />"PING TRACE"
                    </button>
                    <button class="mt-chip" style:color=shade(arcs) on:click=move |_| arcs.update(|v| *v = !*v)>
                        <Icon id="i-spline" size=14 />"ARC VISUALIZER"
                    </button>
                </div>
            </div>
            {move || state.report.with(|r| r.as_ref().map(overlay))}
        </div>
    }
}
