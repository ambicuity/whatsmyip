// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The panel globe with its chips; the chips are the same settings as Home's controls.

use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::theme::use_theme;
use crate::visitor::{Load, use_results};
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::settings::Settings;

const SATELLITE: &str = "Satellite";
const DOT_MATRIX: &str = "Dot Matrix";

fn chip(
    icon: &'static str,
    label: impl Fn() -> String + Send + Sync + 'static,
    on: Signal<bool>,
    click: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="ii-chip"
            aria-pressed=move || on.get().to_string()
            style:color=move || if on.get() { "var(--text)" } else { "var(--text-2)" }
            style:border-color=move || if on.get() { "var(--border)" } else { "var(--border-soft)" }
            on:click=move |_| click()
        >
            <Icon id=icon size=14 />
            {label}
        </button>
    }
}

fn flag(settings: RwSignal<Settings>, get: fn(&Settings) -> bool) -> Signal<bool> {
    Signal::derive(move || settings.with(get))
}

pub fn globe_panel(info: RwSignal<Load<IpInfo>>) -> impl IntoView {
    let settings = use_theme().settings;
    let latency = use_results().latency;
    let (rotate, ping, arcs) = (
        flag(settings, |s| s.rotate),
        flag(settings, |s| s.ping),
        flag(settings, |s| s.arcs),
    );
    let sat = flag(settings, |s| s.layer == SATELLITE);
    let origin = Signal::derive(move || {
        info.with(|l| match l {
            Load::Ready(i) => i.lat.zip(i.lng),
            _ => None,
        })
    });
    let targets = Signal::derive(move || {
        latency.with(|l| {
            l.iter()
                .flatten()
                .map(|e| (e.lat, e.lng))
                .collect::<Vec<_>>()
        })
    });
    let toggle_layer = move || {
        settings.update(|s| {
            s.layer = if s.layer == SATELLITE {
                DOT_MATRIX
            } else {
                SATELLITE
            }
            .to_string();
        })
    };
    view! {
        <div class="ii-globe">
            <div class="ii-globe-canvas">
                <Globe variant=GlobeVariant::Panel rotate=rotate satellite=sat ping=ping arcs=arcs origin=origin targets=targets />
            </div>
            <div class="ii-chips">
                <div class="ii-chip-group">
                    {chip("i-refresh", move || format!("ROTATION: {}", if rotate.get() { "AUTO" } else { "PAUSED" }), rotate, move || settings.update(|s| s.rotate = !s.rotate))}
                    {chip("i-layers", move || format!("LAYERS: {}", if sat.get() { "SATELLITE" } else { "DOT MATRIX" }), Signal::from(true), toggle_layer)}
                </div>
                <div class="ii-chip-group">
                    {chip("i-activity", || "PING TRACE".to_string(), ping, move || settings.update(|s| s.ping = !s.ping))}
                    {chip("i-spline", || "ARC VISUALIZER".to_string(), arcs, move || settings.update(|s| s.arcs = !s.arcs))}
                </div>
            </div>
        </div>
    }
}
