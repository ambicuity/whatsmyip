// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The three cards under the globe: speed, WebRTC & DNS leaks, edge latency.

use crate::components::charts::{FlatMap, Spark, SparkVariant};
use crate::components::icon::Icon;
use crate::pages::values::{NA, field, mbps};
use crate::visitor::{Load, use_results};
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::results::{LeakResult, SpeedResult};
use shared::webrtc::{Exposure, exposure};

/// Latency colour bands for the edge list, in ms.
const FAST_MS: f64 = 30.0;
const SLOW_MS: f64 = 70.0;

/// Colour of a result value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tone {
    Plain,
    Good,
    Bad,
}

impl Tone {
    fn css(self) -> &'static str {
        match self {
            Tone::Plain => "var(--text)",
            Tone::Good => "var(--green-text)",
            Tone::Bad => "var(--red)",
        }
    }
}

pub(crate) fn latency_tone(ms: f64) -> &'static str {
    if ms < FAST_MS {
        "var(--green-text)"
    } else if ms < SLOW_MS {
        "var(--text-label)"
    } else {
        "var(--red)"
    }
}

fn head(icon: &'static str, colour: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <div class="ii-card-head">
            <Icon id=icon size=16 style=colour />
            {label}
        </div>
    }
}

fn stat(
    label: &'static str,
    class: &'static str,
    value: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class=class>
            <span class="ii-stat-label">{label}</span>
            <span class="ii-stat-value">{value}</span>
        </div>
    }
}

pub fn speed_card() -> impl IntoView {
    let speed = use_results().speed;
    let samples = Signal::derive(move || {
        speed.with(|s| s.as_ref().map(|r| r.samples.clone()).unwrap_or_default())
    });
    let value = move |f: fn(&SpeedResult) -> String| {
        move || speed.with(|s| s.as_ref().map_or_else(|| NA.to_string(), f))
    };
    view! {
        <div class="ii-card" data-part="speed" style="gap:10px;padding:16px 18px 14px;">
            {head("i-link", "color:var(--text-2);", "CONNECTIVITY & SPEED")}
            <div class="ii-spark"><Spark variant=SparkVariant::Area samples=samples /></div>
            <div class="ii-stats">
                {stat("Download:", "ii-stat first", value(|r| mbps(r.down_mbps)))}
                {stat("Upload:", "ii-stat", value(|r| mbps(r.up_mbps)))}
                {stat("Ping:", "ii-stat last", value(|r| format!("{}ms", r.ping_ms.round())))}
            </div>
        </div>
    }
}

/// The leak card's rows: (label, value, tone), all from this visit's results.
pub(crate) fn leak_rows(
    leak: Option<&LeakResult>,
    public_ip: String,
) -> [(&'static str, String, Tone); 5] {
    let na = || NA.to_string();
    let webrtc = match leak.and_then(exposure) {
        None => (na(), Tone::Plain),
        Some(Exposure::Hidden) => ("SECURE".into(), Tone::Good),
        Some(Exposure::LocalIp) => ("LOCAL IP EXPOSED".into(), Tone::Bad),
        Some(Exposure::PublicIp) => ("LEAKING".into(), Tone::Bad),
    };
    let leaks = match leak.and_then(|l| l.dns_leaks) {
        None => (na(), Tone::Plain),
        Some(0) => ("ZERO DETECTED".into(), Tone::Good),
        Some(n) => (format!("{n} DETECTED"), Tone::Bad),
    };
    let local = leak
        .filter(|l| l.webrtc_leak.is_some())
        .map_or_else(na, |l| {
            l.local_ip.clone().unwrap_or_else(|| "Hidden".into())
        });
    let servers = leak
        .and_then(|l| l.dns_servers.as_ref())
        .map_or_else(na, |(n, what)| format!("{n} found ({what})"));
    [
        ("Local IP:", local, Tone::Plain),
        ("Public IP:", public_ip, Tone::Plain),
        ("WebRTC:", webrtc.0, webrtc.1),
        ("DNS Servers:", servers, Tone::Plain),
        ("Leaks:", leaks.0, leaks.1),
    ]
}

pub fn leak_card(info: RwSignal<Load<IpInfo>>) -> impl IntoView {
    let leak = use_results().leak;
    let rows = move || {
        let ip = info.with(|l| field(l, |i| Some(i.ip.clone())));
        leak.with(|l| leak_rows(l.as_ref(), ip))
            .into_iter()
            .enumerate()
            .map(|(n, (label, value, tone))| view! {
                <div class="ii-leak-row" class:last=n == 4>
                    <span class="ii-leak-label">{label}</span>
                    <span class="ii-leak-value" class:ip=n == 1 class:strong=tone != Tone::Plain style:color=tone.css()>{value}</span>
                </div>
            })
            .collect_view()
    };
    view! {
        <div class="ii-card" data-part="leak" style="gap:8px;padding:16px 18px 12px;">
            {head("i-monitor", "color:var(--text-2);", "WEBRTC & DNS LEAK TEST")}
            <div class="ii-leak">{rows}</div>
        </div>
    }
}

pub fn latency_card() -> impl IntoView {
    let latency = use_results().latency;
    let edges = move || {
        latency.with(|l| match l.as_deref() {
        None | Some([]) => view! { <span>"Edge latency: " {NA}</span> }.into_any(),
        Some(edges) => edges
            .iter()
            .map(|e| view! { <span>{format!("{}: ", e.code)}<span style:color=latency_tone(e.ms)>{format!("{}ms", e.ms.round())}</span></span> })
            .collect_view()
            .into_any(),
    })
    };
    view! {
        <div class="ii-card" data-part="latency" style="gap:8px;padding:16px 18px 14px;">
            {head("icon-globe", "color:var(--blue);", "GLOBAL LATENCY & MTR")}
            <div class="ii-map"><FlatMap route={Vec::<(f64, f64)>::new()} /></div>
            <div class="ii-edges">{edges}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leak_rows_wait_for_results() {
        let rows = leak_rows(None, "198.51.100.7".into());
        assert_eq!(rows[1].1, "198.51.100.7");
        assert!(rows.iter().enumerate().all(|(n, r)| n == 1 || r.1 == NA));
    }

    #[test]
    fn leak_rows_read_a_clean_result() {
        let leak = LeakResult {
            webrtc_leak: Some(false),
            local_ip: None,
            dns_servers: Some((2, "Example DNS".into())),
            dns_leaks: Some(0),
        };
        let rows = leak_rows(Some(&leak), "x".into());
        assert_eq!(
            (rows[0].1.as_str(), rows[2].1.as_str()),
            ("Hidden", "SECURE")
        );
        assert_eq!(rows[3].1, "2 found (Example DNS)");
        assert_eq!(
            (rows[4].1.as_str(), rows[4].2),
            ("ZERO DETECTED", Tone::Good)
        );
    }

    #[test]
    fn leak_rows_never_call_an_exposed_local_address_secure() {
        let leak = LeakResult {
            webrtc_leak: Some(false),
            local_ip: Some("192.168.254.56".into()),
            dns_servers: None,
            dns_leaks: None,
        };
        let rows = leak_rows(Some(&leak), "x".into());
        assert_eq!(rows[0].1, "192.168.254.56");
        assert_eq!(
            (rows[2].1.as_str(), rows[2].2),
            ("LOCAL IP EXPOSED", Tone::Bad)
        );
    }

    #[test]
    fn latency_bands() {
        assert_eq!(latency_tone(2.0), "var(--green-text)");
        assert_eq!(latency_tone(38.0), "var(--text-label)");
        assert_eq!(latency_tone(112.0), "var(--red)");
    }
}
