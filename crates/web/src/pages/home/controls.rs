// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The "GLOBE CONTROLS" card. Its switches are the same settings as Settings › Globe.

use crate::components::charts::ArcViz;
use crate::components::icon::Icon;
use crate::theme::use_theme;
use crate::visitor::{Load, use_results, use_visitor};
use leptos::prelude::*;
use shared::settings::Settings;

const SATELLITE: &str = "Satellite";
const DOT_MATRIX: &str = "Dot Matrix";

/// Hint under ARC VISUALIZER: the design's wording with the real number of edges.
pub(crate) fn arc_hint(on: bool, edges: usize) -> String {
    match (on, edges) {
        (false, _) => "Hidden".into(),
        (true, 0) => "No routes measured yet".into(),
        (true, 1) => "Showing routes to 1 edge".into(),
        (true, n) => format!("Showing routes to {n} edges"),
    }
}

struct Row {
    control: &'static str,
    icon: &'static str,
    label: &'static str,
    last: bool,
}

fn switch_row(
    row: Row,
    on: Signal<bool>,
    hint: Signal<String>,
    toggle: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="home-switch-row"
            class:last=row.last
            role="switch"
            data-control=row.control
            aria-checked=move || on.get().to_string()
            on:click=move |_| toggle()
        >
            <span class="home-switch-icon"><Icon id=row.icon size=14 /></span>
            <span class="home-switch-text">
                <span class="home-switch-label">{row.label}</span>
                <span class="home-switch-hint">{move || hint.get()}</span>
            </span>
            <span class="home-track" style:background=move || if on.get() { "var(--blue)" } else { "var(--track)" }>
                <span class="home-knob" style:left=move || if on.get() { "14px" } else { "2px" }></span>
            </span>
        </button>
    }
}

fn segment(
    control: &'static str,
    label: &'static str,
    active: Signal<bool>,
    pick: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="home-seg"
            data-control=control
            aria-pressed=move || active.get().to_string()
            style:background=move || if active.get() { "var(--card)" } else { "transparent" }
            style:box-shadow=move || if active.get() { "var(--shadow-sm)" } else { "none" }
            style:color=move || if active.get() { "var(--text)" } else { "var(--text-2)" }
            on:click=move |_| pick()
        >
            {label}
        </button>
    }
}

fn flag(settings: RwSignal<Settings>, get: fn(&Settings) -> bool) -> Signal<bool> {
    Signal::derive(move || settings.with(get))
}

#[component]
pub fn ControlsCard() -> impl IntoView {
    let settings = use_theme().settings;
    let latency = use_results().latency;
    let info = use_visitor().info;
    let (rotate, ping, arcs) = (
        flag(settings, |s| s.rotate),
        flag(settings, |s| s.ping),
        flag(settings, |s| s.arcs),
    );
    let sat = Signal::derive(move || settings.with(|s| s.layer == SATELLITE));
    let edges = Signal::derive(move || {
        latency.with(|l| {
            l.iter()
                .flatten()
                .map(|e| (e.code.clone(), e.ms))
                .collect::<Vec<_>>()
        })
    });
    let origin_label = Signal::derive(move || {
        info.with(|l| match l {
            Load::Ready(i) => i
                .city
                .clone()
                .or_else(|| i.country_code.clone())
                .unwrap_or_default()
                .to_uppercase(),
            _ => String::new(),
        })
    });
    let hint = |f: fn(bool) -> &'static str, s: Signal<bool>| {
        Signal::derive(move || f(s.get()).to_string())
    };
    let set_layer = move |layer: &'static str| settings.update(|s| s.layer = layer.to_string());
    view! {
        <div class="home-card home-controls">
            <div class="home-controls-head">
                <span>"GLOBE CONTROLS"</span>
                <span class="home-live">"LIVE"</span>
            </div>
            {switch_row(Row { control: "rotate", icon: "i-refresh", label: "ROTATION", last: false }, rotate,
                hint(|on| if on { "Auto-spinning" } else { "Paused. Drag to rotate" }, rotate),
                move || settings.update(|s| s.rotate = !s.rotate))}
            {switch_row(Row { control: "ping", icon: "i-activity", label: "PING TRACE", last: false }, ping,
                hint(|on| if on { "Pulsing from your edge" } else { "Off" }, ping),
                move || settings.update(|s| s.ping = !s.ping))}
            {switch_row(Row { control: "arcs", icon: "i-spline", label: "ARC VISUALIZER", last: true }, arcs,
                Signal::derive(move || arc_hint(arcs.get(), edges.with(Vec::len))),
                move || settings.update(|s| s.arcs = !s.arcs))}
            <div class="home-layer">
                <span class="home-layer-label"><Icon id="i-layers" size=13 />"MAP LAYER"</span>
                <div class="home-segs">
                    {segment("dots", "DOT MATRIX", Signal::derive(move || !sat.get()), move || set_layer(DOT_MATRIX))}
                    {segment("satellite", "SATELLITE", sat, move || set_layer(SATELLITE))}
                </div>
            </div>
            <div class="home-arcs" style:opacity=move || if arcs.get() { "1" } else { "0.4" }>
                <ArcViz edges=edges origin_label=origin_label />
                <span class="home-arcs-label">
                    {move || format!("ROUTE ARCS · {} EDGES", edges.with(Vec::len))}
                </span>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::arc_hint;

    #[test]
    fn arc_hint_counts_real_edges() {
        assert_eq!(arc_hint(false, 4), "Hidden");
        assert_eq!(arc_hint(true, 0), "No routes measured yet");
        assert_eq!(arc_hint(true, 1), "Showing routes to 1 edge");
        assert_eq!(arc_hint(true, 4), "Showing routes to 4 edges");
    }
}
