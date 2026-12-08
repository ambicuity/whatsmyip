// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Home (`WhatsMyIP.dc.html` lines 83–174): the hero globe with the visitor's own
//! address, network and place, the globe controls and the last results of this visit.

mod bottom;
mod controls;
mod identity;

use crate::components::fit;
use crate::components::globe::{Globe, GlobeVariant};
use crate::theme::use_theme;
use crate::visitor::{Load, use_results, use_visitor};
use leptos::prelude::*;

#[component]
pub fn Home() -> impl IntoView {
    let settings = use_theme().settings;
    let info = use_visitor().info;
    let latency = use_results().latency;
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
    let grid = NodeRef::<leptos::html::Div>::new();
    fit::install(grid, fit::fit_home, || ());
    view! {
        <main class="home-main">
            <div class="home-globe">
                <Globe
                    variant=GlobeVariant::Hero
                    rotate=Signal::derive(move || settings.with(|s| s.rotate))
                    satellite=Signal::derive(move || settings.with(|s| s.layer == "Satellite"))
                    ping=Signal::derive(move || settings.with(|s| s.ping))
                    arcs=Signal::derive(move || settings.with(|s| s.arcs))
                    origin=origin
                    targets=targets
                />
            </div>
            <div class="home-grid" node_ref=grid>
                <identity::IdentityCard />
                <controls::ControlsCard />
                <bottom::BottomRow />
            </div>
        </main>
    }
}
