// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Leak Test's status tiles, candidate table and atlas panel (the DNS card is `dns`).

use super::dns::{self, DnsLeak};
use super::{Facts, LeakState, Verdict};
use crate::components::globe::{Globe, GlobeVariant};
use crate::components::icon::Icon;
use crate::pages::connectivity::whole_ms;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::privacy::network_type;
use shared::webrtc::{Status, net_label, status, type_label};

fn leak_text(v: Verdict) -> String {
    match v {
        Verdict::NotRun => "NOT RUN".into(),
        Verdict::Scanning => "SCANNING CANDIDATES…".into(),
        Verdict::Unsupported => NA.into(),
        Verdict::Secure => "SECURE · 0 LEAKS DETECTED".into(),
        Verdict::Unverified => "UNVERIFIED · NOTHING TO COMPARE".into(),
        Verdict::LocalExposed(1) => "EXPOSED · LOCAL IP VISIBLE".into(),
        Verdict::LocalExposed(n) => format!("EXPOSED · {n} LOCAL IPS VISIBLE"),
        Verdict::Leaking(1) => "LEAKING · 1 LEAK DETECTED".into(),
        Verdict::Leaking(n) => format!("LEAKING · {n} LEAKS DETECTED"),
    }
}

fn webrtc_text(v: Verdict) -> (&'static str, String) {
    match v {
        Verdict::NotRun => ("Not Run", "(Press Re-run test)".into()),
        Verdict::Scanning => ("Scanning…", "(Gathering candidates)".into()),
        Verdict::Unsupported => ("Not Supported", "(WebRTC unavailable)".into()),
        Verdict::Secure => ("No Leak Detected", "(Safe)".into()),
        Verdict::Unverified => ("Unverified", "(No HTTP address of the same family)".into()),
        Verdict::LocalExposed(1) => ("Local IP Exposed", "(1 local address visible)".into()),
        Verdict::LocalExposed(n) => ("Local IP Exposed", format!("({n} local addresses visible)")),
        Verdict::Leaking(1) => ("Leak Detected", "(1 public address exposed)".into()),
        Verdict::Leaking(n) => ("Leak Detected", format!("({n} public addresses exposed)")),
    }
}

fn tile(
    icon: AnyView,
    k: &'static str,
    v: impl Fn() -> String + Send + Sync + 'static,
    note: impl Fn() -> Option<String> + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="lk-tile">
            <span class="lk-tile-icon">{icon}</span>
            <div class="lk-tile-text">
                <span class="lk-tile-k">{k}</span>
                <span class="lk-tile-v">{v}</span>
                {move || note().map(|n| view! { <span class="lk-tile-note">{n}</span> })}
            </div>
        </div>
    }
}

pub(crate) fn tiles(f: Memo<Facts>, d: DnsLeak) -> impl IntoView {
    let v = move || f.with(|f| f.verdict);
    let vpn = move || {
        f.with(|f| {
            f.info
                .as_ref()
                .and_then(|i| network_type(i.privacy.as_ref()))
                .unwrap_or(NA)
                .to_string()
        })
    };
    view! {
        <div class="lk-tiles">
            <div class="lk-status" class:secure=move || v() == Verdict::Secure class:leak=move || matches!(v(), Verdict::Leaking(_))>
                <span class="lk-status-icon">
                    {move || if matches!(v(), Verdict::Leaking(_) | Verdict::LocalExposed(_)) { view! { <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"></path></svg> }.into_any() } else { view! { <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"></path></svg> }.into_any() }}
                </span>
                <div class="lk-tile-text"><span class="lk-status-k">"LEAK STATUS"</span><span class="lk-status-v">{move || leak_text(v())}</span></div>
            </div>
            {tile(view! { <span class="lk-chrome"></span> }.into_any(), "WebRTC Status", move || webrtc_text(v()).0.to_string(), move || Some(webrtc_text(v()).1))}
            {tile(view! { <Icon id="icon-globe" size=18 /> }.into_any(), "DNS Status", move || dns::status(d).0, move || Some(dns::status(d).1))}
            {tile(view! { <Icon id="icon-shield" size=18 /> }.into_any(), "VPN / Tunnel", vpn, || None)}
        </div>
    }
}

fn pill(s: Status) -> impl IntoView {
    let (class, word, note) = match s {
        Status::Secure(n) => ("lk-pill", "SECURE", n),
        Status::Exposed => ("lk-pill warn", "EXPOSED", "(Local IP)"),
        Status::Leak => ("lk-pill leak", "LEAK", "(Not seen over HTTP)"),
        Status::Unchecked => ("lk-pill warn", "UNVERIFIED", "(Nothing to compare)"),
    };
    view! { <span class=class>{word}{(!note.is_empty()).then(|| view! { <span class="lk-pill-note">{note}</span> })}</span> }
}

fn rows(f: Memo<Facts>) -> impl IntoView {
    move || {
        f.with(|f| {
            if f.cands.is_empty() {
                let msg = match f.verdict {
                    Verdict::NotRun => "Not run yet",
                    Verdict::Scanning => "Gathering candidates…",
                    _ => "No candidates gathered",
                };
                return view! { <div class="lk-empty">{msg}</div> }.into_any();
            }
            f.cands.iter().map(|c| {
                let s = status(c, &f.http);
                view! {
                    <div class="lk-tr">
                        <span>{type_label(c)}</span><span>{c.proto_label()}</span><span>{c.port}</span>
                        <span class="lk-addr">{c.addr.clone()}</span><span class="lk-net">{net_label(c, s)}</span>
                        {pill(s)}
                    </div>
                }
            }).collect_view().into_any()
        })
    }
}

pub(crate) fn candidates(
    f: Memo<Facts>,
    state: LeakState,
    d: DnsLeak,
    rerun: impl Fn() + Copy + Send + Sync + 'static,
    active: Signal<bool>,
) -> impl IntoView {
    let running = move || state.running.get() || d.busy.get();
    view! {
        <div class="lk-card" class:active=move || active.get() data-part="webrtc">
            <div class="lk-card-head">
                <span class="lk-card-title"><Icon id="i-window" size=16 />"STUN/TURN CANDIDATE IP TABLE (WebRTC Signaling)"</span>
                <button class="lk-rerun" disabled=running on:click=move |_| rerun()>
                    <Icon id="i-refresh" size=13 />{move || if running() { "Testing…" } else { "Re-run test" }}
                </button>
            </div>
            <div class="lk-scroll">
                <div class="lk-table">
                    <div class="lk-th"><span>"CANDIDATE TYPE"</span><span>"PROTOCOL"</span><span>"PORT"</span><span>"IP ADDRESS"</span><span>"NETWORK CLASSIFICATION"</span><span>"LEAK STATUS"</span></div>
                    {rows(f)}
                </div>
            </div>
        </div>
    }
}

fn step(icon: &'static str, label: &'static str, wide: bool) -> impl IntoView {
    view! { <span class="lk-step" class:wide=wide><Icon id=icon size=20 />{label}</span> }
}

pub(crate) fn atlas(f: Memo<Facts>, d: DnsLeak) -> impl IntoView {
    let origin = Signal::derive(move || f.with(|f| f.info.as_ref().and_then(|i| i.lat.zip(i.lng))));
    view! {
        <div class="lk-card lk-atlas">
            <span class="lk-card-title pad"><Icon id="icon-globe" size=16 />"3D NETWORK ROUTE ARC VISUALIZER"</span>
            <div class="lk-atlas-stage">
                <div class="lk-atlas-canvas">
                    <Globe variant=GlobeVariant::Atlas rotate=true satellite=false ping=true arcs=true origin=origin targets=Signal::derive(Vec::new) />
                </div>
                <span class="lk-atlas-tag">"3D ROUTE ARC VISUALIZER"</span>
                <div class="lk-legend">
                    <span>"STUN RTT: "{move || f.with(|f| whole_ms(f.stun_rtt_ms))}</span>
                    <span>"DNS Query RTT: "{move || d.outcome.with(|o| whole_ms(o.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.rtt_ms)))}</span>
                    <span>"Auto-Rotate: ON"</span>
                    <span>"Layer: Dot Matrix"</span>
                    <span>"Ping Trace: Active"</span>
                </div>
                <div class="lk-flow">
                    <span class="lk-flow-k">"STUN Server"</span>
                    <div class="lk-flow-row">
                        {step("i-monitor", "Client", false)}<span class="lk-arrow">"→"</span>
                        {step("i-window", "Browser WebRTC API", true)}<span class="lk-arrow teal">"⇉"</span>
                        {step("i-layers", "Anycast Resolvers", true)}<span class="lk-arrow">"→"</span>
                        {step("icon-globe", "Gateway", false)}
                    </div>
                </div>
            </div>
        </div>
    }
}
