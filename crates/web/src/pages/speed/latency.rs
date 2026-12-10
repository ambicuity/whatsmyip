// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Global Latency Matrix: one tile per AWS region, measured from the visitor's browser.
//! A region whose requests all failed reads "not available"; one never measured reads
//! "Not run yet". Finished runs go to `results.latency` (failed regions left out).

use crate::components::charts::{Spark, SparkVariant};
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::latency;
use crate::visitor::ResultsCtx;
use leptos::prelude::*;
use shared::latency::{EdgeStats, REGIONS, Region, badge, stats};
use shared::results::EdgeLatency;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One region's timings (`None` = lost request).
type Samples = Vec<Option<f64>>;

#[derive(Clone, Copy)]
pub struct Latency {
    pub busy: RwSignal<bool>,
    /// Per region, in `REGIONS` order; `None` until measured in this run.
    pub samples: RwSignal<Vec<Option<Samples>>>,
    alive: StoredValue<Arc<AtomicBool>>,
}

impl Latency {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
            samples: RwSignal::new(vec![None; REGIONS.len()]),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
        }
    }

    /// Not run on this page yet, and nothing running.
    pub fn idle(self) -> bool {
        !self.busy.get_untracked()
            && self
                .samples
                .with_untracked(|s| s.iter().all(Option::is_none))
    }

    /// The page closed: no more requests.
    pub fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
    }

    /// Regions measured so far in this run, in percent.
    pub fn progress(self) -> usize {
        let done = self
            .samples
            .with(|s| s.iter().filter(|s| s.is_some()).count());
        done * 100 / REGIONS.len()
    }

    /// Measures every region in turn; ignored while a run is going.
    pub fn run(self, results: ResultsCtx) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.samples.set(vec![None; REGIONS.len()]);
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            for (i, r) in REGIONS.iter().enumerate() {
                let Some(got) = latency::region(r, &alive).await else {
                    return;
                };
                let _ = self.samples.try_update(|s| s[i] = Some(got));
            }
            if let Some(all) = self.samples.try_get_untracked() {
                let _ = results.latency.try_set(Some(edges(&all)));
            }
            let _ = self.busy.try_set(false);
        });
    }
}

impl Default for Latency {
    fn default() -> Self {
        Self::new()
    }
}

/// Results for the regions that answered at least once.
pub fn edges(all: &[Option<Samples>]) -> Vec<EdgeLatency> {
    REGIONS
        .iter()
        .zip(all)
        .filter_map(|(r, s)| {
            let st = stats(s.as_deref()?)?;
            Some(EdgeLatency {
                code: r.code.into(),
                ms: st.ms,
                lat: r.lat,
                lng: r.lng,
                jitter_ms: Some(st.jitter_ms),
                loss_pct: Some(st.loss_pct),
                city: Some(r.city.into()),
            })
        })
        .collect()
}

/// Badge background and text colours, as the design pairs them.
fn tone(label: &str) -> (&'static str, &'static str) {
    match label {
        "Excellent" => ("var(--green-bg)", "var(--green-text)"),
        "Good" => ("rgba(37,99,235,.1)", "var(--blue)"),
        _ => ("rgba(20,184,166,.1)", "#0D9488"),
    }
}

fn measured(st: EdgeStats, samples: Vec<f64>) -> AnyView {
    let variant = if badge(st.ms) == "Good" {
        SparkVariant::Mini
    } else {
        SparkVariant::MiniTeal
    };
    view! {
        <span class="sp-edge-ms">{format!("{} ms", st.ms.round())}</span>
        <div class="sp-edge-foot">
            <span class="sp-edge-stats">
                <span>{format!("Jitter: {:.1}ms", st.jitter_ms)}</span>
                <span>{format!("Loss: {:.0}%", st.loss_pct)}</span>
            </span>
            <div class="sp-edge-spark"><Spark variant=variant samples=Signal::derive(move || samples.clone()) /></div>
        </div>
    }
    .into_any()
}

fn tile(r: &'static Region, i: usize, state: Latency) -> impl IntoView {
    let got = Memo::new(move |_| state.samples.with(|s| s.get(i).cloned().flatten()));
    let label = move || {
        let st = got.with(|g| g.as_deref().and_then(stats))?;
        let label = badge(st.ms);
        let (bg, fg) = tone(label);
        Some(
            view! { <span class="sp-edge-badge" style:background=bg style:color=fg>{label}</span> },
        )
    };
    let body = move || match got.get() {
        None if state.busy.get() => {
            view! { <span class="sp-edge-ms wait">"Measuring…"</span> }.into_any()
        }
        None => view! { <span class="sp-edge-ms wait">"Not run yet"</span> }.into_any(),
        Some(s) => match stats(&s) {
            None => view! { <span class="sp-edge-ms wait">{NA}</span> }.into_any(),
            Some(st) => measured(st, s.into_iter().flatten().collect()),
        },
    };
    view! {
        <div class="sp-edge">
            <div class="sp-edge-head"><span class="sp-edge-code">{r.code}</span>{label}</div>
            <span class="sp-edge-city">{format!("{}, {}", r.city, r.country)}</span>
            {body}
        </div>
    }
}

pub(crate) fn card(state: Latency, active: Signal<bool>) -> impl IntoView {
    let tiles: Vec<_> = REGIONS
        .iter()
        .enumerate()
        .map(|(i, r)| tile(r, i, state))
        .collect();
    view! {
        <div class="sp-card sp-edges" class:active=move || active.get() data-part="latency">
            <span class="sp-card-title plain"><Icon id="i-clock" size=16 />"GLOBAL LATENCY MATRIX (AWS REGIONS, FROM YOUR BROWSER)"</span>
            <div class="sp-edge-grid">{tiles}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_regions_are_left_out_of_the_results() {
        let mut all = vec![None; REGIONS.len()];
        all[0] = Some(vec![Some(10.0), Some(12.0), None]);
        all[1] = Some(vec![None, None, None]);
        let e = edges(&all);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].code, "IAD");
        assert_eq!(e[0].city.as_deref(), Some("N. Virginia"));
        assert!(e[0].loss_pct.is_some_and(|l| (l - 33.3).abs() < 0.1));
    }
}
