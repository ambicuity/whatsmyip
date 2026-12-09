// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The hop-by-hop table and the CLI line.

use super::MtrState;
use crate::components::icon::Icon;
use crate::pages::values::{NA, copy_flash};
use leptos::prelude::*;
use shared::api::{MtrHop, MtrReport};
use shared::validate::is_public;
use std::net::IpAddr;

const COLUMNS: [&str; 13] = [
    "HOP",
    "IP ADDRESS",
    "HOSTNAME / REVERSE DNS",
    "ASN",
    "LOSS %",
    "SENT",
    "RECV",
    "BEST",
    "AVG",
    "WORST",
    "STDEV",
    "GEO",
    "STATUS",
];

fn private(h: &MtrHop) -> bool {
    h.ip.as_deref()
        .and_then(|s| s.parse::<IpAddr>().ok())
        .is_some_and(|ip| !is_public(ip))
}

/// The API's value; else "Private" for a non-public hop, else NA.
fn known_or_private(h: &MtrHop, v: Option<&String>) -> String {
    match v {
        Some(v) => v.clone(),
        None if private(h) => "Private".into(),
        None => NA.into(),
    }
}

fn ms(v: Option<f64>) -> String {
    v.map_or_else(|| NA.to_string(), |v| format!("{v:.1}ms"))
}

fn status(h: &MtrHop, r: &MtrReport) -> &'static str {
    let last = r.route.last().map(|l| l.n) == Some(h.n);
    if last && r.reached {
        "REACHED"
    } else if h.recv == 0 {
        "NO REPLY"
    } else {
        "OK"
    }
}

fn row(h: &MtrHop, r: &MtrReport) -> impl IntoView + use<> {
    let na = || NA.to_string();
    let asn = known_or_private(h, h.asn.as_ref());
    let note = h.org.as_ref().map(|o| format!("({o})")).unwrap_or_default();
    let geo = known_or_private(h, h.city.as_ref());
    let st = status(h, r);
    view! {
        <div class="mt-cols mt-row">
            <span>{h.n}</span>
            <span class="mt-cell-ip">{h.ip.clone().unwrap_or_else(na)}</span>
            <span class="mt-ellipsis">{h.host.clone().unwrap_or_else(na)}</span>
            <span class="mt-asn">{asn}<span class="mt-asn-note">{note}</span></span>
            <span>{format!("{:.1}%", h.loss_pct)}</span>
            <span>{h.sent}</span>
            <span>{h.recv}</span>
            <span>{ms(h.best_ms)}</span>
            <span>{ms(h.avg_ms)}</span>
            <span>{ms(h.worst_ms)}</span>
            <span>{h.stdev_ms.map_or_else(na, |v| format!("{v:.1}"))}</span>
            <span class="mt-ellipsis">{geo}</span>
            <span class="mt-status" class:quiet=st == "NO REPLY">{st}</span>
        </div>
    }
}

fn rows(state: MtrState) -> impl IntoView {
    move || {
        state.report.with(|r| match r {
            Some(r) => r.route.iter().map(|h| row(h, r)).collect_view().into_any(),
            None => {
                let msg = if state.running.get() {
                    "Tracing…"
                } else {
                    "Not run yet"
                };
                view! { <div class="mt-empty">{msg}</div> }.into_any()
            }
        })
    }
}

fn cli_line(state: MtrState) -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let cli = move || {
        format!(
            "curl whatsmyip.riteshrana.engineer/api/mtr/{}",
            state.shown_target()
        )
    };
    let done = move || copied.get() == Some("cli");
    view! {
        <div class="mt-cli">
            <Icon id="icon-terminal" size=14 /><span>"CLI Access:"</span>
            <span class="mt-cli-text">{cli}</span>
            <button class="mt-copy" title="Copy" aria-label="Copy"
                style:color=move || if done() { "var(--green-text)" } else { "var(--text-2)" }
                on:click=move |_| copy_flash(&cli(), "cli", copied)>
                {move || view! { <Icon id=if done() { "i-check" } else { "i-copy" } size=14 /> }}
            </button>
        </div>
    }
}

pub(super) fn hop_card(state: MtrState, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="mt-card mt-hops" class:active=move || active.get() data-part="mtr">
            <span class="mt-card-title">"MTR HOP-BY-HOP TRACEROUTE"</span>
            <div class="mt-scroll">
                <div class="mt-table">
                    <div class="mt-cols mt-colhead">{COLUMNS.map(|c| view! { <span>{c}</span> }).collect_view()}</div>
                    {rows(state)}
                </div>
            </div>
            {cli_line(state)}
        </div>
    }
}
