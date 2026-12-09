// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "CYBER ARCHETYPE ATLAS (3D VIEW)": the atlas globe with the audit's readings over it.

use super::signals::Audit;
use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::theme::ThemeCtx;
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;
use shared::privacy;

fn toggle(
    icon: &'static str,
    action: &'static str,
    label: impl Fn() -> String + Send + Sync + 'static,
    on: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <button class="sc-tog" data-action=action on:click=move |_| on.update(|v| *v = !*v)>
            <Icon id=icon size=13 />{label}
        </button>
    }
}

fn overlay(
    class: &'static str,
    k: &'static str,
    v: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    view! { <span class=class>{k}<br /><span class="sc-ov-v">{v}</span></span> }
}

fn overlays(audit: Audit) -> impl IntoView {
    let persona = move || {
        audit.persona().map_or_else(
            || NA.to_string(),
            |(p, c)| format!("{} / {p}", c.split(" // ").next().unwrap_or(c)),
        )
    };
    let score = move || {
        audit
            .score
            .get()
            .map_or_else(|| NA.to_string(), |s| format!("{s}%"))
    };
    let radius = move || {
        audit
            .score
            .get()
            .map_or_else(|| NA.to_string(), |s| privacy::footprint(s).to_string())
    };
    let measured = move || format!("{} / 6", audit.signals.get().measured());
    view! {
        {overlay("sc-ov tr1", "Persona:", persona)}
        {overlay("sc-ov tr2", "Anonymity Index:", score)}
        {overlay("sc-ov bl", "Footprint Radius", radius)}
        {overlay("sc-ov br", "Signals Measured:", measured)}
    }
}

pub fn atlas_card(audit: Audit, active: Signal<bool>) -> impl IntoView {
    let start = use_context::<ThemeCtx>().is_none_or(|t| t.settings.with_untracked(|s| s.rotate));
    let (rotate, flow) = (RwSignal::new(start), RwSignal::new(true));
    let visitor = use_context::<VisitorCtx>();
    let origin = Signal::derive(move || {
        visitor.and_then(|v| {
            v.info.with(|l| match l {
                Load::Ready(i) => i.lat.zip(i.lng),
                _ => None,
            })
        })
    });
    let off = Signal::derive(|| false);
    view! {
        <div class="sc-card sc-atlas" class:active=move || active.get() data-part="atlas">
            <div class="sc-atlas-head">
                <span class="sc-title"><Icon id="icon-globe" size=17 style="color:var(--blue);" />"CYBER ARCHETYPE ATLAS (3D VIEW)"</span>
                <div class="sc-togs">
                    {toggle("i-refresh", "rotate", move || format!("3D ROTATION: {}", if rotate.get() { "AUTO" } else { "PAUSED" }), rotate)}
                    <span class="sc-tog"><Icon id="i-eye" size=13 />"VIEW: ATLAS PARTICLES"</span>
                    {toggle("i-activity", "flow", move || format!("DATA FLOW: {}", if flow.get() { "ACTIVE" } else { "PAUSED" }), flow)}
                </div>
            </div>
            <div class="sc-stage">
                <div class="sc-stage-globe">
                    <Globe variant=GlobeVariant::Atlas rotate=rotate satellite=off ping=flow arcs=off origin=origin targets=Signal::derive(Vec::new) />
                </div>
                {overlays(audit)}
            </div>
        </div>
    }
}
