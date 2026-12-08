// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SECURITY CHECKLIST & CYBER ARCHETYPE (empty until the checklist runs) and CLI ACCESS.

use crate::components::icon::Icon;
use crate::pages::values::{CLI, NA, copy_flash};
use crate::visitor::use_results;
use leptos::prelude::*;

/// The gauge arc, as in the design.
const ARC: &str = "M6 36 A28 28 0 0 1 62 36";

/// Gauge needle end for a score in 0..=100, swinging over the arc from left to right.
pub(crate) fn needle(percent: f64) -> (f64, f64) {
    let a = std::f64::consts::PI * (1.0 - percent.clamp(0.0, 100.0) / 100.0);
    (34.0 + 26.0 * a.cos(), 36.0 - 26.0 * a.sin())
}

fn gauge(percent: Signal<Option<f64>>) -> impl IntoView {
    view! {
        <svg width="68" height="40" viewBox="0 0 68 40" style="flex-shrink:0;" aria-hidden="true">
            <defs>
                <linearGradient id="gaugeG" x1="0" x2="1">
                    <stop offset="0" stop-color="#00B4D8"></stop>
                    <stop offset="1" stop-color="#2563EB"></stop>
                </linearGradient>
            </defs>
            <path d=ARC fill="none" stroke="var(--track)" stroke-width="7" stroke-linecap="round"></path>
            {move || percent.get().map(|p| {
                let (x, y) = needle(p);
                view! {
                    <path d=ARC fill="none" stroke="url(#gaugeG)" stroke-width="7" stroke-linecap="round" pathLength="100" stroke-dasharray=format!("{p} 100")></path>
                    <path d=format!("M34 36 L{x:.1} {y:.1}") stroke="var(--text-2)" stroke-width="3" stroke-linecap="round"></path>
                }
            })}
            <circle cx="34" cy="36" r="3.5" fill="var(--text-2)"></circle>
        </svg>
    }
}

fn item(
    label: &'static str,
    class: &'static str,
    value: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class=class>
            <span class="ii-stat-label">{label}</span>
            <span class="ii-sec-value">{value}</span>
        </div>
    }
}

pub fn security_card() -> impl IntoView {
    let sec = use_results().security;
    let percent = Signal::derive(move || sec.with(|s| s.as_ref().map(|s| f64::from(s.percent))));
    let text = move |f: fn(&shared::results::SecuritySummary) -> Option<String>| {
        move || sec.with(|s| s.as_ref().and_then(f).unwrap_or_else(|| NA.to_string()))
    };
    view! {
        <div class="ii-card" data-part="security" style="gap:12px;padding:16px 18px;">
            <div class="ii-card-head"><Icon id="icon-shield" size=16 style="color:var(--blue);" />"SECURITY CHECKLIST & CYBER ARCHETYPE"</div>
            <div class="ii-sec">
                <div class="ii-sec-gauge">
                    {gauge(percent)}
                    {item("Progress:", "ii-sec-col", text(|s| Some(format!("{}% Secured", s.percent))))}
                </div>
                {item("Archetype:", "ii-sec-col ruled", text(|s| Some(s.archetype.clone())))}
                {item("Blocklists:", "ii-sec-col ruled", text(|s| s.blocklists.map(|(c, t)| format!("{c}/{t} Cleared"))))}
            </div>
        </div>
    }
}

pub fn cli_card() -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let done = move || copied.get() == Some("cli");
    view! {
        <div class="ii-card" style="gap:12px;padding:16px 18px;">
            <div class="ii-card-head"><Icon id="icon-terminal" size=16 style="color:var(--text-2);" />"CLI ACCESS"</div>
            <div class="ii-cli">
                <span class="ii-cli-cmd">{CLI}</span>
                <button
                    class="ii-cli-copy"
                    title="Copy"
                    aria-label="Copy"
                    style:color=move || if done() { "var(--green-text)" } else { "var(--text-2)" }
                    on:click=move |_| copy_flash(CLI, "cli", copied)
                >
                    {move || view! { <Icon id=if done() { "i-check" } else { "i-copy" } size=15 /> }}
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::needle;

    #[test]
    fn needle_spans_the_arc() {
        let (x0, y0) = needle(0.0);
        let (x1, y1) = needle(100.0);
        assert!((x0 - 8.0).abs() < 1e-9 && (y0 - 36.0).abs() < 1e-9);
        assert!((x1 - 60.0).abs() < 1e-9 && (y1 - 36.0).abs() < 1e-9);
        let (xm, ym) = needle(50.0);
        assert!((xm - 34.0).abs() < 1e-9 && (ym - 10.0).abs() < 1e-9);
    }
}
