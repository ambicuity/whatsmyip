// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "CYBER ARCHETYPE & PERSONA CHECK": radar of the six signals and the facts behind them.

use super::signals::Audit;
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::navigator::NavFacts;
use leptos::prelude::*;
use shared::browser;
use shared::privacy;

/// Outer ring radius of the hexagon, as drawn in the design.
const RADIUS: f64 = 48.0;
const RINGS: [&str; 3] = [
    "0,-48 41.6,-24 41.6,24 0,48 -41.6,24 -41.6,-24",
    "0,-32 27.7,-16 27.7,16 0,32 -27.7,16 -27.7,-16",
    "0,-16 13.9,-8 13.9,8 0,16 -13.9,8 -13.9,-8",
];
const DOTS: [(i32, i32); 6] = [
    (0, -56),
    (48, -28),
    (48, 28),
    (0, 56),
    (-48, 28),
    (-48, -28),
];

/// SVG points for the six radar values (0..1), clockwise from the top.
pub fn radar_points(values: [f64; 6]) -> String {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let a = (-90.0 + 60.0 * i as f64).to_radians();
            let r = RADIUS * v.clamp(0.0, 1.0);
            format!("{:.1},{:.1}", r * a.cos(), r * a.sin())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Verified / Mismatch from UA-CH, "not available" without it.
fn ua_match(nav: &NavFacts) -> String {
    match &nav.ua_ch {
        None => NA.to_string(),
        Some((platform, brands)) => {
            let names: Vec<String> = brands.iter().map(|(b, _)| b.clone()).collect();
            let ok = browser::ua_match(&nav.ua, platform, &names);
            if ok { "Verified" } else { "Mismatch" }.to_string()
        }
    }
}

fn radar(audit: Audit) -> impl IntoView {
    view! {
        <svg width="104" height="100" viewBox="-65 -62 130 124" class="sc-radar" aria-hidden="true">
            {RINGS.map(|p| view! { <polygon points=p fill="none" stroke="var(--border)" stroke-width="1"></polygon> })}
            <polygon points=move || radar_points(privacy::radar(&audit.signals.get())) fill="rgba(0,180,216,.25)" stroke="#00B4D8" stroke-width="1.6"></polygon>
            {DOTS.map(|(x, y)| view! { <circle cx=x cy=y r="3" fill="var(--text-2)"></circle> })}
        </svg>
    }
}

fn fact(k: &'static str, v: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! { <div class="sc-pfact"><span class="sc-label">{k}</span><span class="sc-text">{v}</span></div> }
}

pub fn persona_card(audit: Audit, nav: &NavFacts, active: Signal<bool>) -> impl IntoView + use<> {
    let name = move || {
        audit
            .persona()
            .map_or_else(|| NA.to_string(), |(p, _)| p.to_string())
    };
    let class = move || {
        audit
            .persona()
            .map_or_else(|| NA.to_string(), |(_, c)| c.to_string())
    };
    let score = move || {
        audit
            .score
            .get()
            .map_or_else(|| NA.to_string(), |s| format!("{s}%"))
    };
    let width = move || format!("{}%", audit.score.get().unwrap_or(0));
    let fp = audit.fingerprint;
    let label = move |pick: fn(&crate::probe::fingerprint::FingerprintProbe) -> &'static str| {
        move || {
            fp.get()
                .map_or_else(|| NA.to_string(), |f| pick(&f).to_string())
        }
    };
    let ua = ua_match(nav);
    view! {
        <div class="sc-card sc-pad" class:active=move || active.get() data-part="persona">
            <span class="sc-title"><Icon id="i-users" size=17 style="color:var(--blue);" />"CYBER ARCHETYPE & PERSONA CHECK"</span>
            <div class="sc-persona">
                {radar(audit)}
                <div class="sc-persona-text">
                    <span class="sc-k">"Persona:"</span>
                    <span class="sc-big">{name}</span>
                    <span class="sc-k mt">"Digital Footprint Classification:"</span>
                    <span class="sc-big">{class}</span>
                    <span class="sc-k mt spread">"Anonymity Score:"<span class="sc-text">{score}</span></span>
                    <div class="sc-track"><div class="sc-fill" style:width=width></div></div>
                </div>
            </div>
            <div class="sc-pfacts">
                {fact("Signals Measured", move || format!("{} of 6", audit.signals.get().measured()))}
                {fact("Canvas Readback", label(|f| f.canvas.1))}
                {fact("Audio Context", label(|f| f.audio.1))}
                {fact("User-Agent Match", move || ua.clone())}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::radar_points;

    #[test]
    fn radar_points_scale_to_radius() {
        let p = radar_points([1.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(p.starts_with("0.0,-48.0 "), "{p}");
        assert_eq!(p.split(' ').count(), 6);
    }
}
