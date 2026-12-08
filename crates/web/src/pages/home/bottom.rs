// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bottom row of Home: last speed test, leak checks and the CLI command.

use super::{NA, copy_flash};
use crate::components::charts::{Spark, SparkVariant};
use crate::components::icon::Icon;
use crate::visitor::{Load, use_results, use_visitor};
use leptos::prelude::*;
use shared::results::LeakResult;

/// The command shown in CLI QUICK ACCESS.
const CLI: &str = "curl whatsmyip.riteshrana.engineer";

/// Mbps with no decimals above 100, one below, as tools report it.
pub(crate) fn mbps(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0} Mbps")
    } else {
        format!("{v:.1} Mbps")
    }
}

pub(crate) fn dns_text(leak: Option<&LeakResult>) -> &'static str {
    match leak.and_then(|l| l.dns_leaks) {
        None => NA,
        Some(0) => "Safe",
        Some(_) => "Leaking",
    }
}

pub(crate) fn webrtc_text(leak: Option<&LeakResult>) -> &'static str {
    match leak.map(|l| l.webrtc_leak) {
        None => NA,
        Some(false) => "Secure",
        Some(true) => "Leaking",
    }
}

fn check_row(label: &'static str, value: Signal<&'static str>) -> impl IntoView {
    let good = move || matches!(value.get(), "Safe" | "Secure" | "Not detected");
    view! {
        <div class="home-check">
            {move || view! { <Icon id=if good() { "i-check" } else { "i-info" } size=14 /> }}
            {label}
            <span class="home-check-value">{move || value.get()}</span>
        </div>
    }
}

fn speed_card() -> impl IntoView {
    let speed = use_results().speed;
    let samples = Signal::derive(move || {
        speed.with(|s| s.as_ref().map(|r| r.samples.clone()).unwrap_or_default())
    });
    let value = move |f: fn(&shared::results::SpeedResult) -> String| {
        move || speed.with(|s| s.as_ref().map_or_else(|| NA.to_string(), f))
    };
    view! {
        <div class="home-mini" style="gap:9px;">
            <div class="home-mini-title"><Icon id="i-zap" size=15 style="color:var(--text-2);" />"CONNECTION SPEED"</div>
            <div class="home-spark"><Spark variant=SparkVariant::Line samples=samples /></div>
            <div class="home-speed">
                "Down: "<span class="v">{value(|r| mbps(r.down_mbps))}</span>
                <span class="sep">"|"</span>
                "Up: "<span class="v">{value(|r| mbps(r.up_mbps))}</span>
                <span class="sep">"|"</span>
                "Ping: "<span class="v">{value(|r| format!("{}ms", r.ping_ms.round()))}</span>
            </div>
        </div>
    }
}

fn leaks_card() -> impl IntoView {
    let leak = use_results().leak;
    let info = use_visitor().info;
    let proxy = Signal::derive(move || {
        info.with(|l| match l {
            Load::Ready(i) => match i.privacy.as_ref() {
                Some(p) if p.vpn || p.proxy => "Detected",
                Some(_) => "Not detected",
                None => NA,
            },
            _ => NA,
        })
    });
    view! {
        <div class="home-mini" style="gap:6px;">
            <div class="home-mini-title" style="margin-bottom:2px;"><Icon id="icon-shield" size=15 style="color:var(--text-2);" />"SECURITY & LEAKS"</div>
            {check_row("DNS Leak: ", Signal::derive(move || leak.with(|l| dns_text(l.as_ref()))))}
            {check_row("WebRTC: ", Signal::derive(move || leak.with(|l| webrtc_text(l.as_ref()))))}
            {check_row("Proxy/VPN: ", proxy)}
        </div>
    }
}

fn cli_card() -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let done = move || copied.get() == Some("cli");
    view! {
        <div class="home-mini" style="gap:10px;">
            <div class="home-mini-title"><Icon id="icon-terminal" size=15 style="color:var(--text-2);" />"CLI QUICK ACCESS"</div>
            <div class="home-cli">
                <span class="home-cli-cmd">{CLI}</span>
                <button
                    class="home-cli-copy"
                    title="Copy"
                    aria-label="Copy"
                    style:color=move || if done() { "var(--green-text)" } else { "var(--text-2)" }
                    on:click=move |_| copy_flash(CLI, "cli", copied)
                >
                    {move || view! { <Icon id=if done() { "i-check" } else { "i-copy" } size=14 /> }}
                </button>
            </div>
        </div>
    }
}

#[component]
pub fn BottomRow() -> impl IntoView {
    view! {
        <div class="home-bottom">
            {speed_card()}
            {leaks_card()}
            {cli_card()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(webrtc: bool, dns: Option<usize>) -> LeakResult {
        LeakResult {
            webrtc_leak: webrtc,
            local_ip: None,
            dns_servers: None,
            dns_leaks: dns,
        }
    }

    #[test]
    fn leak_texts_only_from_results() {
        assert_eq!(dns_text(None), NA);
        assert_eq!(webrtc_text(None), NA);
        assert_eq!(dns_text(Some(&leak(false, None))), NA);
        assert_eq!(dns_text(Some(&leak(false, Some(0)))), "Safe");
        assert_eq!(dns_text(Some(&leak(false, Some(2)))), "Leaking");
        assert_eq!(webrtc_text(Some(&leak(false, None))), "Secure");
        assert_eq!(webrtc_text(Some(&leak(true, None))), "Leaking");
    }

    #[test]
    fn mbps_rounds_like_tools() {
        assert_eq!(mbps(942.4), "942 Mbps");
        assert_eq!(mbps(48.26), "48.3 Mbps");
    }
}
