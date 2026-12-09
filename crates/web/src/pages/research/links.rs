// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Quick Links & Utility Status: the true data sources, the city database build date
//! from `/api/health` and this visit's own query timings.

use super::query::Timings;
use crate::components::charts::{Spark, SparkVariant};
use crate::components::icon::Icon;
use crate::net::get_json;
use crate::pages::values::NA;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;

#[derive(Deserialize)]
struct Health {
    geoip: Builds,
}

#[derive(Deserialize)]
struct Builds {
    city: Option<String>,
}

/// `Avg: 22ms`, or "not available" before any answered query.
pub fn average(samples: &[f64]) -> String {
    if samples.is_empty() {
        return format!("Avg: {NA}");
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    format!("Avg: {}ms", mean.round())
}

/// Timings scaled to 0..1 for the chart (the slowest query at the top).
pub fn scaled(samples: &[f64]) -> Vec<f64> {
    let max = samples.iter().copied().fold(0.0_f64, f64::max);
    if max <= 0.0 {
        return samples.iter().map(|_| 0.0).collect();
    }
    samples.iter().map(|v| v / max).collect()
}

fn row(icon: &'static str, k: &'static str, v: impl IntoView + 'static) -> impl IntoView {
    view! { <div class="rs-link"><span class="rs-link-k"><Icon id=icon size=15 />{k}</span><span class="rs-link-v">{v}</span></div> }
}

fn load_build(built: RwSignal<String>) {
    spawn_local(async move {
        let text = match get_json::<Health>("/api/health").await {
            Ok(Health {
                geoip: Builds { city: Some(d) },
            }) => format!("Updated {d}"),
            _ => NA.to_string(),
        };
        let _ = built.try_set(text);
    });
}

#[component]
pub fn LinksCard(timings: Timings) -> impl IntoView {
    let built = RwSignal::new(NA.to_string());
    load_build(built);
    let samples = Signal::derive(move || timings.0.with(|s| scaled(s)));
    view! {
        <div class="rs-card rs-body rs-links" data-part="links">
            <span class="rs-head"><Icon id="i-link" size=16 />"QUICK LINKS & UTILITY STATUS"</span>
            {row("i-layers", "Database Status", move || built.get())}
            {row("icon-globe", "WHOIS Source", "RDAP (IANA bootstrap)")}
            {row("i-user", "ASN Database", "MaxMind GeoLite2")}
            {row("i-cpu", "MAC OUI Database", "IEEE MA-L")}
            <div class="rs-latency">
                <span class="rs-latency-k"><Icon id="i-activity" size=14 />{move || format!("Query Latency ({})", timings.0.with(|s| average(s)))}</span>
                <div class="rs-spark"><Spark variant=SparkVariant::Mini samples=samples /></div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::{average, scaled};

    #[test]
    fn scaled_fits_the_chart() {
        assert_eq!(scaled(&[120.0, 240.0]), [0.5, 1.0]);
        assert_eq!(scaled(&[0.0]), [0.0]);
        assert!(scaled(&[]).is_empty());
    }

    #[test]
    fn average_rounds_or_reads_na() {
        assert_eq!(average(&[]), "Avg: not available");
        assert_eq!(average(&[20.0, 25.0]), "Avg: 23ms");
    }
}
