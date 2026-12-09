// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DoH & DoT Resolver Comparison: timed queries made by our server (`/api/resolvers`).
//! The ten bars are the ten measured queries, in order.

use super::DnsState;
use crate::components::icon::Icon;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::ResolverRow;

/// Name, initial and logo colour, as the design lists the resolvers.
const LOGOS: [(&str, &str, &str); 5] = [
    ("Cloudflare", "C", "#F38020"),
    ("Google", "G", "#4285F4"),
    ("Quad9", "Q", "#D1365A"),
    ("NextDNS", "N", "#2563EB"),
    ("OpenDNS", "O", "#F97316"),
];
/// Tallest bar, in pixels.
const BAR_MAX: f64 = 24.0;
const BAR_MIN: f64 = 4.0;

fn bars(samples: &[Option<f64>]) -> Vec<(String, &'static str)> {
    let top = samples.iter().flatten().fold(0.0_f64, |a, b| a.max(*b));
    let last = samples.len().saturating_sub(1);
    samples
        .iter()
        .enumerate()
        .map(|(i, s)| match s {
            Some(ms) if top > 0.0 => {
                let h = BAR_MIN + (BAR_MAX - BAR_MIN) * ms / top;
                let c = if i == last {
                    "var(--green)"
                } else {
                    "var(--track)"
                };
                (format!("{h:.1}px"), c)
            }
            _ => (format!("{BAR_MIN}px"), "var(--red)"),
        })
        .collect()
}

fn status(row: Option<&ResolverRow>, busy: bool) -> (&'static str, &'static str) {
    match row {
        Some(r) if r.answered => ("[✓] ANSWERED", "dn-pill ok"),
        Some(_) => ("FAILED", "dn-pill bad"),
        None if busy => ("CHECKING…", "dn-pill"),
        None => ("NOT RUN", "dn-pill"),
    }
}

fn validates(row: Option<&ResolverRow>) -> AnyView {
    match row.and_then(|r| r.validates) {
        Some(true) => view! { <span title="Refuses a name with broken DNSSEC"><Icon id="i-check" size=18 /></span> }.into_any(),
        Some(false) => view! { <span class="dn-small bad">"No"</span> }.into_any(),
        None => view! { <span class="dn-small">{NA}</span> }.into_any(),
    }
}

fn row_view(
    name: &'static str,
    initial: &'static str,
    logo: &'static str,
    row: Option<ResolverRow>,
    busy: bool,
) -> impl IntoView {
    let r = row.as_ref();
    let ip = r.and_then(|r| r.ip.clone()).unwrap_or_default();
    let kind = r.map(|r| r.protocols.join(" / ")).unwrap_or_default();
    let ms = match r {
        Some(r) => r.ms.map_or(NA.to_string(), |ms| format!("{ms:.0}ms")),
        None => String::new(),
    };
    let samples = r.map(|r| bars(&r.samples_ms)).unwrap_or_default();
    let (pill, class) = status(r, busy);
    view! {
        <div class="dn-res-cols dn-res-row">
            <span class="dn-res-name">
                <span class="dn-logo" style:background=logo>{initial}</span>
                <span class="dn-stack"><span class="dn-strong">{name}</span><span class="dn-sub">{ip}</span></span>
            </span>
            <span class="dn-chip">{kind}</span>
            <span>{ms}</span>
            <span class="dn-bars">
                {samples.into_iter().map(|(h, c)| view! { <span class="dn-bar" style:height=h style:background=c></span> }).collect_view()}
            </span>
            <span class=class>{pill}</span>
            <span class="dn-center">{validates(r)}</span>
        </div>
    }
}

fn body(state: DnsState) -> impl IntoView {
    move || {
        let busy = state.resolvers_busy.get();
        let rows = state.resolvers.get();
        let error = rows.as_ref().and_then(|r| r.as_ref().err().cloned());
        let found = rows.and_then(Result::ok).unwrap_or_default();
        let list = LOGOS
            .iter()
            .map(|(name, i, c)| {
                let row = found.iter().find(|r| r.name == *name).cloned();
                row_view(name, i, c, row, busy)
            })
            .collect_view();
        view! { {error.map(|e| view! { <div class="dn-empty">{e}</div> })}{list} }
    }
}

pub fn card(state: DnsState) -> impl IntoView {
    view! {
        <div class="dn-card">
            <span class="dn-card-title">
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" style="color:var(--blue);" aria-hidden="true"><rect x="3" y="11" width="18" height="11" rx="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path></svg>
                "DoH & DoT RESOLVER COMPARISON"
            </span>
            <span class="dn-lead">"Comparing top privacy resolvers on DoH (DNS-over-HTTPS) & DoT (DNS-over-TLS), measured from our server."</span>
            <div class="dn-scroll">
                <div class="dn-table">
                    <div class="dn-res-cols dn-head"><span>"Resolver"</span><span>"Type"</span><span>"Latency"</span><span></span><span>"Status"</span><span class="dn-center">"DNSSEC"</span></div>
                    {body(state)}
                </div>
            </div>
        </div>
    }
}
