// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Connectivity page's cards. Rows the design shows but a browser cannot measure are
//! relabelled to what is measured or read "not available" (UI-UX.md lists each).

use super::{Facts, whole_ms};
use crate::components::charts::{Spark, SparkVariant};
use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::pages::values::{NA, copy_flash};
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::connectivity::protocol_name;
use shared::format::mark_if_approximate;
use shared::netstats::{bars, scaled};

const CLI: &str = "curl whatsmyip.riteshrana.engineer";
/// Segments in the reachability meter.
const SEGMENTS: u8 = 10;

/// Successful round trips scaled for a sparkline.
pub(crate) fn rtt_series(rtts: &[Option<f64>]) -> Vec<f64> {
    scaled(&rtts.iter().flatten().copied().collect::<Vec<_>>())
}

/// Differences between consecutive round trips (the jitter), scaled.
pub(crate) fn jitter_series(rtts: &[Option<f64>]) -> Vec<f64> {
    let ok: Vec<f64> = rtts.iter().flatten().copied().collect();
    scaled(
        &ok.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .collect::<Vec<_>>(),
    )
}

fn copy_button(key: &'static str, text: Signal<Option<String>>, size: u32) -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let done = move || copied.get() == Some(key);
    view! {
        <button class="cn-copy" title="Copy" aria-label="Copy" disabled=move || text.get().is_none()
            style:color=move || if done() { "var(--green-text)" } else { "var(--text-2)" }
            on:click=move |_| if let Some(t) = text.get() { copy_flash(&t, key, copied) }>
            {move || view! { <Icon id=if done() { "i-check" } else { "i-copy" } size=size /> }}
        </button>
    }
}

/// Place and coordinates, marked once at the end when they came from DB-IP.
fn geo(i: &IpInfo) -> Option<String> {
    let place: Vec<&str> = [&i.city, &i.region, &i.country]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    let (lat, lng) = (i.lat?, i.lng?);
    let ns = if lat >= 0.0 { 'N' } else { 'S' };
    let ew = if lng >= 0.0 { 'E' } else { 'W' };
    let coords = format!("({:.4}° {ns}, {:.4}° {ew})", lat.abs(), lng.abs());
    let line = if place.is_empty() {
        coords
    } else {
        format!("{} {coords}", place.join(", "))
    };
    Some(mark_if_approximate(line, i))
}

fn org_asn(i: Option<&IpInfo>) -> (String, Option<String>) {
    let org = i
        .and_then(|i| i.org.clone())
        .unwrap_or_else(|| NA.to_string());
    (org, i.and_then(|i| i.asn_number).map(|n| format!("AS{n}")))
}

fn badge(class: &'static str, text: &'static str) -> impl IntoView {
    view! { <span class=class>{text}</span> }
}

pub(crate) fn identity(f: Memo<Facts>) -> impl IntoView {
    let v4 = Signal::derive(move || f.with(|f| f.v4.clone()));
    let v6 = Signal::derive(move || f.with(|f| f.v6.clone()));
    let https = web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .as_deref()
        == Some("https:");
    let isp = move || {
        f.with(|f| {
            let (org, asn) = org_asn(f.info.as_ref());
            let org = asn.map_or(org.clone(), |a| format!("{org} ({a})"));
            (org, whole_ms(f.stats.median))
        })
    };
    let asn_title = move || {
        f.with(|f| match org_asn(f.info.as_ref()) {
            (org, Some(a)) => format!("{a} · {org}"),
            _ => NA.to_string(),
        })
    };
    view! {
        <div class="cn-ids">
            <div class="cn-card cn-id">
                <div class="cn-id-top">
                    <span class="cn-ip">{move || v4.get().unwrap_or_else(|| NA.to_string())}</span>
                    {copy_button("4", v4, 15)}
                </div>
                <div class="cn-badges">{badge("cn-badge", "IPv4")}{https.then(|| badge("cn-badge", "SECURE"))}</div>
                <span class="cn-line">"ISP: "<span class="v">{move || isp().0}</span>" · Latency: "<span class="v">{move || isp().1}</span></span>
            </div>
            <div class="cn-card cn-id">
                <div class="cn-id-top">
                    <span class="cn-ip wrap">{move || v6.get().unwrap_or_else(|| "not detected".to_string())}</span>
                    {copy_button("6", v6, 15)}
                </div>
                <div class="cn-badges">{badge("cn-badge blue", "IPv6")}{move || v6.get().map(|_| badge("cn-badge blue", "ACTIVE"))}</div>
                <span class="cn-line">"Subnet: "<span class="v">{NA}</span>" · DNS: "<span class="v">{NA}</span></span>
            </div>
            <div class="cn-card cn-id">
                <span class="cn-asn">{asn_title}</span>
                <span class="cn-line">"Org: "<span class="v">{move || f.with(|f| org_asn(f.info.as_ref()).0)}</span>" · BGP Status: "<span class="v">{NA}</span></span>
                <span class="cn-line">"Geo: "<span class="v">{move || f.with(|f| f.info.as_ref().and_then(geo)).unwrap_or_else(|| NA.to_string())}</span></span>
            </div>
        </div>
    }
}

fn toggle(
    icon: &'static str,
    label: impl Fn() -> String + Send + Sync + 'static,
    on: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <button class="cn-chip" aria-pressed=move || on.get().to_string()
            style:color=move || if on.get() { "var(--text)" } else { "var(--text-2)" }
            style:border-color=move || if on.get() { "var(--border)" } else { "var(--border-soft)" }
            on:click=move |_| on.update(|v| *v = !*v)>
            <Icon id=icon size=14 />{label}
        </button>
    }
}

pub(crate) fn stage(f: Memo<Facts>) -> impl IntoView {
    let (rotate, sat, ping, arcs) = (
        RwSignal::new(true),
        RwSignal::new(false),
        RwSignal::new(true),
        RwSignal::new(true),
    );
    let origin = Signal::derive(move || f.with(|f| f.info.as_ref().and_then(|i| i.lat.zip(i.lng))));
    view! {
        <div class="cn-stage">
            <div class="cn-stage-canvas">
                <Globe variant=GlobeVariant::Stage rotate=rotate satellite=sat ping=ping arcs=arcs origin=origin targets=Signal::derive(Vec::new) />
            </div>
            <div class="cn-chips">
                <div class="cn-chip-group">
                    <button class="cn-chip" aria-pressed=move || rotate.get().to_string() on:click=move |_| rotate.update(|v| *v = !*v)>
                        <Icon id="i-refresh" size=14 />"ROTATION: AUTO"
                        <span class="cn-switch" class:on=move || rotate.get()><span class="cn-knob"></span></span>
                    </button>
                    <button class="cn-chip" on:click=move |_| sat.update(|v| *v = !*v)>
                        <Icon id="i-layers" size=14 />{move || format!("LAYERS: {}", if sat.get() { "SATELLITE" } else { "DOT MATRIX" })}
                    </button>
                </div>
                <div class="cn-chip-group">
                    {toggle("i-activity", || "PING TRACE".into(), ping)}
                    {toggle("i-spline", || "ARC VISUALIZER".into(), arcs)}
                </div>
            </div>
        </div>
    }
}

fn row(k: &'static str, v: impl Fn() -> (String, bool) + Send + Sync + 'static) -> impl IntoView {
    let v = Memo::new(move |_| v());
    view! {
        <span>{k}<span class="cn-v" class:good=move || v.get().1>{move || v.get().0}</span></span>
    }
}

fn spark(samples: Signal<Vec<f64>>) -> impl IntoView {
    view! { <div class="cn-spark"><Spark variant=SparkVariant::MiniTeal samples=samples /></div> }
}

fn tcp_status(f: &Facts) -> (String, &'static str) {
    match f.stats.loss_pct {
        None => ("CHECKING…".into(), "var(--text-2)"),
        Some(loss) if loss >= 100.0 => ("UNREACHABLE · 0%".into(), "var(--red)"),
        Some(loss) => (
            format!("CONNECTED · {:.0}%", 100.0 - loss),
            "var(--green-text)",
        ),
    }
}

fn page_port() -> String {
    let loc = web_sys::window().map(|w| w.location());
    let port = loc
        .as_ref()
        .and_then(|l| l.port().ok())
        .filter(|p| !p.is_empty());
    port.unwrap_or_else(|| match loc.and_then(|l| l.protocol().ok()).as_deref() {
        Some("http:") => "80".into(),
        _ => "443".into(),
    })
}

pub(crate) fn tcp(f: Memo<Facts>, samples: Signal<Vec<f64>>) -> impl IntoView {
    let port = format!("Port {}: ", page_port());
    view! {
        <div class="cn-card cn-tile">
            <span class="cn-tile-title">"TCP CONNECTIVITY"</span>
            <div class="cn-tile-body">
                <div class="cn-rows">
                    <span class="cn-status" style:color=move || f.with(|f| tcp_status(f).1)>{move || f.with(|f| tcp_status(f).0)}</span>
                    {row("Handshake: ", move || f.with(|f| f.timing.handshake_ms.map_or((NA.into(), false), |v| (format!("{v:.1}ms"), true))))}
                    {row("Protocol: ", move || f.with(|f| { let p = protocol_name(f.timing.protocol.as_deref()); (p.to_string(), p != NA) }))}
                    <span>{port}<span class="cn-v good">"Open"</span></span>
                </div>
                {spark(samples)}
            </div>
        </div>
    }
}

fn udp_text(f: &Facts) -> (String, bool) {
    match f.udp {
        None => ("Checking…".into(), false),
        Some(None) => (NA.into(), false),
        Some(Some(true)) => ("Active".into(), true),
        Some(Some(false)) => ("Blocked".into(), false),
    }
}

fn quic_text(f: &Facts) -> (String, bool) {
    match f.timing.protocol.as_deref() {
        None | Some("") => (NA.into(), false),
        Some(p) if p.starts_with("h3") => ("Enabled".into(), true),
        Some(_) => ("Not used".into(), false),
    }
}

pub(crate) fn udp(f: Memo<Facts>, samples: Signal<Vec<f64>>) -> impl IntoView {
    view! {
        <div class="cn-card cn-tile">
            <span class="cn-tile-title">"UDP & HTTP CONNECTIVITY"</span>
            <div class="cn-tile-body">
                <div class="cn-rows">
                    {row("UDP (STUN): ", move || f.with(udp_text))}
                    {row("QUIC Transport: ", move || f.with(quic_text))}
                    {row("Ping Jitter (HTTP): ", move || f.with(|f| f.stats.jitter.map_or((NA.into(), false), |j| (format!("{j:.1}ms"), true))))}
                    {row("Request Loss: ", move || f.with(|f| f.stats.loss_pct.map_or((NA.into(), false), |l| (format!("{l:.1}%"), l == 0.0))))}
                </div>
                {spark(samples)}
            </div>
        </div>
    }
}

fn signal_bars(lit: impl Fn() -> u8 + Send + Sync + 'static) -> impl IntoView {
    let lit = Memo::new(move |_| lit());
    view! {
        <span class="cn-bars">
            {[6, 9, 12, 16].into_iter().enumerate().map(|(i, h)| view! {
                <span style:height=format!("{h}px") class:on=move || (i as u8) < lit.get()></span>
            }).collect_view()}
        </span>
    }
}

fn beacon_text(f: &Facts) -> (String, bool) {
    match (f.stats.median, f.stats.loss_pct) {
        (Some(m), _) => (format!("Active ({m:.0}ms)"), true),
        (None, Some(_)) => ("No answer".into(), false),
        (None, None) => ("Checking…".into(), false),
    }
}

pub(crate) fn telemetry(f: Memo<Facts>) -> impl IntoView {
    let reach = move || f.with(|f| f.reachable);
    let lit = move || {
        let (ok, n) = reach();
        if n == 0 {
            0
        } else {
            ((u16::from(ok) * u16::from(SEGMENTS) + u16::from(n) / 2) / u16::from(n)) as u8
        }
    };
    view! {
        <div class="cn-card cn-tile cn-tele">
            <span class="cn-tile-title">"CONNECTIVITY STATUS TELEMETRY"</span>
            <div class="cn-tele-row">
                {row("Ping beacon: ", move || f.with(beacon_text))}
                {signal_bars(move || f.with(|f| f.stats.median.map_or(0, bars)))}
            </div>
            <div class="cn-tele-row">
                {row("DNS Resolution: ", move || f.with(|f| { let ms = f.timing.dns_ms; (whole_ms(ms), ms.is_some()) }))}
                {signal_bars(move || f.with(|f| f.timing.dns_ms.map_or(0, bars)))}
            </div>
            <div class="cn-tele-row">
                {row("Reachability: ", move || match reach() {
                    (_, 0) => ("Checking…".into(), false),
                    (ok, n) => (format!("{ok}/{n} endpoints"), ok == n),
                })}
                <span class="cn-meter">
                    {(0..SEGMENTS).map(|i| view! { <span class:on=move || i < lit()></span> }).collect_view()}
                </span>
            </div>
        </div>
    }
}

pub(crate) fn cli() -> impl IntoView {
    view! {
        <div class="cn-card cn-tile cn-cli">
            <span class="cn-tile-title with-icon"><Icon id="icon-terminal" size=16 />"CLI QUICK ACCESS"</span>
            <div class="cn-cli-box">
                <span class="cn-cli-cmd">{CLI}</span>
                {copy_button("cli", Signal::derive(|| Some(CLI.to_string())), 14)}
            </div>
        </div>
    }
}
