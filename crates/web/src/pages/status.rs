// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Status pages from `Status Page.dc.html`: Not Found, Offline and Service Fault.
//! The design's sample values (client IP, edge region, response time, gateway, stack trace)
//! are not shown: only what the browser actually knows.

use crate::components::icon::Icon;
use crate::router::navigate;
use leptos::prelude::*;
use shared::route::Route;

const HOST: &str = "whatsmyip.riteshrana.engineer";

/// Which status page to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusKind {
    /// The unknown path or route.
    NotFound(String),
    Offline,
    /// A server error, with the message the API returned, if any. Used from Phase 2.
    Fault(Option<String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Amber,
    Red,
}

#[derive(Clone, Copy)]
enum Act {
    Go(&'static str),
    Reload,
    Copy,
}

/// `(text, icon, action, primary)`.
type Action = (&'static str, &'static str, Act, bool);

struct View {
    key: &'static str,
    chip: &'static str,
    chip_icon: &'static str,
    tag: &'static str,
    tone: Tone,
    code: &'static str,
    title: &'static str,
    body: &'static str,
    /// `(text, left, top)`.
    labels: &'static [(&'static str, &'static str, &'static str)],
    actions: &'static [Action],
}

const NOT_FOUND: View = View {
    key: "notfound",
    chip: "HTTP STATUS 404 // ROUTE NOT FOUND",
    chip_icon: "i-info",
    tag: "[404 UNRESOLVED]",
    tone: Tone::Amber,
    code: "404",
    title: "ADDRESS UNRESOLVED / ROUTE NOT FOUND",
    body: "The requested endpoint or page does not exist on this site. The router has no page for this address.",
    labels: &[
        ("NODE_NOT_FOUND", "6%", "30px"),
        ("URI_UNRESOLVED_404", "66%", "200px"),
        ("0 PEERING HOPS", "62%", "244px"),
        ("Lat: ??? | Lng: ???", "70%", "60px"),
    ],
    actions: &[
        ("RETURN TO DASHBOARD", "i-home", Act::Go(""), true),
        (
            "RUN NETWORK DIAGNOSTIC",
            "i-activity",
            Act::Go("Connectivity Test"),
            false,
        ),
        ("VIEW DOCUMENTATION", "i-file", Act::Go("#docs"), false),
    ],
};

const OFFLINE: View = View {
    key: "offline",
    chip: "NETWORK STATUS // OFFLINE",
    chip_icon: "i-radio",
    tag: "[DISCONNECTED FROM ANYCAST]",
    tone: Tone::Amber,
    code: "OFFLINE",
    title: "CONNECTION LOST / NETWORK UNREACHABLE",
    body: "You are disconnected from the internet, so whatsmyip.riteshrana.engineer cannot be reached from this device. Check your Wi-Fi, Ethernet or router.",
    labels: &[
        ("NO CARRIER", "4%", "130px"),
        ("PING TIMEOUT", "78%", "130px"),
        ("GATEWAY UNREACHABLE", "64%", "12px"),
        ("NAVIGATOR.ONLINE = FALSE", "8%", "240px"),
    ],
    actions: &[
        ("RECONNECT / RETRY", "i-refresh", Act::Reload, true),
        (
            "OPEN SNAPSHOTS",
            "i-camera",
            Act::Go("Snapshot History"),
            false,
        ),
    ],
};

const FAULT: View = View {
    key: "fault",
    chip: "HTTP STATUS 500 // INTERNAL TELEMETRY FAULT",
    chip_icon: "i-ban",
    tag: "[SERVICE_FAULT]",
    tone: Tone::Red,
    code: "500",
    title: "INTERNAL SERVER ERROR / TELEMETRY FAULT",
    body: "The server could not finish this request. This is usually temporary.",
    labels: &[
        ("ANOMALY DETECTED // SERVICE FAULT", "60%", "24px"),
        ("NO RESPONSE DISPATCHED", "66%", "252px"),
    ],
    actions: &[
        ("RETRY CONNECTION", "i-refresh", Act::Reload, true),
        (
            "CHECK SERVICE STATUS",
            "i-activity",
            Act::Go("Service Status"),
            false,
        ),
        ("COPY ERROR LOGS", "i-copy", Act::Copy, false),
    ],
};

/// `(label, value, note)` while offline: only what the browser can tell.
const NET_STATS: [(&str, &str, &str); 3] = [
    ("Browser network", "Offline", "navigator.onLine is false"),
    (
        "Gateway",
        "Not available",
        "Browsers cannot see your router",
    ),
    (
        "DNS Resolution",
        "Not available",
        "Cannot be tested while offline",
    ),
];

const OFFLINE_TERM: &str = "$ ping -c 3 whatsmyip.riteshrana.engineer\nping: sendto: Network is unreachable\n$ curl -I whatsmyip.riteshrana.engineer\ncurl: (6) Could not resolve host: whatsmyip.riteshrana.engineer";

fn view_of(kind: &StatusKind) -> &'static View {
    match kind {
        StatusKind::NotFound(_) => &NOT_FOUND,
        StatusKind::Offline => &OFFLINE,
        StatusKind::Fault(_) => &FAULT,
    }
}

fn term_of(kind: &StatusKind) -> Option<String> {
    match kind {
        StatusKind::NotFound(path) => Some(format!(
            "$ curl -I https://{HOST}{path}\nHTTP/2 404\ncontent-type: text/html; charset=utf-8"
        )),
        StatusKind::Offline => Some(OFFLINE_TERM.to_string()),
        StatusKind::Fault(_) => None,
    }
}

fn meta_of(kind: &StatusKind) -> String {
    match kind {
        StatusKind::NotFound(path) => format!("Host: {HOST}  ·  Route: {path}"),
        StatusKind::Offline => {
            "This page returns to your tool when the connection comes back".into()
        }
        StatusKind::Fault(_) => format!("Host: {HOST}"),
    }
}

fn copy_text(text: &str) {
    if let Some(w) = web_sys::window() {
        // Not awaited: nothing on this page depends on the result.
        let _pending = w.navigator().clipboard().write_text(text);
    }
}

fn run(act: Act, log: &str) {
    match act {
        Act::Go("") => navigate(&Route::Dashboard),
        Act::Go("#docs") => navigate(&Route::Docs("About".into())),
        Act::Go(tool) => navigate(&Route::Tool(tool.into())),
        Act::Reload => {
            if let Some(w) = web_sys::window()
                && w.location().reload().is_err()
            {
                web_sys::console::warn_1(&"whatsmyip: reload failed".into());
            }
        }
        Act::Copy => copy_text(log),
    }
}

#[component]
fn Globe(kind: StatusKind) -> impl IntoView {
    let (filter, opacity) = match kind {
        StatusKind::Fault(_) => ("hue-rotate(160deg) saturate(2.2) brightness(.9)", "1"),
        StatusKind::Offline => ("grayscale(1)", ".75"),
        StatusKind::NotFound(_) => ("grayscale(1)", ".85"),
    };
    let ping = if matches!(kind, StatusKind::Fault(_)) {
        "on"
    } else {
        "off"
    };
    let red = view_of(&kind).tone == Tone::Red;
    view! {
        <div class="st-stage">
            <div class="st-globe" style:filter=filter style:opacity=opacity>
                <ip-globe data-variant="status" data-skin="glass" data-rotate="on" data-ping=ping data-arcs="off" style="display:block;width:100%;height:100%;"></ip-globe>
            </div>
            {matches!(kind, StatusKind::Fault(_)).then(|| view! {
                <svg class="st-wave" viewBox="0 0 640 120" preserveAspectRatio="none" aria-hidden="true">
                    <path d="M0 60 H150 C165 60 170 20 180 20 S195 100 205 100 S220 10 232 10 S248 90 258 60 H382 C392 30 402 110 414 100 S430 20 442 25 S458 80 470 60 H640" fill="none" stroke="#EF4444" stroke-width="2" opacity=".75"></path>
                </svg>
            })}
            {matches!(kind, StatusKind::Offline).then(|| view! {
                <svg class="st-arcs" viewBox="0 0 640 300" fill="none" stroke-linecap="round" aria-hidden="true">
                    <path d="M176 110 Q156 150 176 190" stroke="var(--text-2)" stroke-width="5" opacity=".5"></path>
                    <path d="M196 120 Q180 150 196 180" stroke="#F59E0B" stroke-width="5" opacity=".7"></path>
                    <path d="M464 110 Q484 150 464 190" stroke="var(--text-2)" stroke-width="5" opacity=".5"></path>
                    <path d="M444 120 Q460 150 444 180" stroke="#F59E0B" stroke-width="5" opacity=".7"></path>
                </svg>
            })}
            {view_of(&kind)
                .labels
                .iter()
                .map(|(t, x, y)| view! { <span class="st-label" class:red=red style:left=*x style:top=*y>{*t}</span> })
                .collect_view()}
        </div>
    }
}

/// One status page, filling the main area.
#[component]
pub fn StatusPage(kind: StatusKind) -> impl IntoView {
    let v = view_of(&kind);
    let red = v.tone == Tone::Red;
    let detail = match &kind {
        StatusKind::Fault(d) => d.clone(),
        _ => None,
    };
    let log = detail
        .clone()
        .map(|d| format!("[CRITICAL] {d}"))
        .unwrap_or_default();
    let term = term_of(&kind);
    view! {
        <section class="st" data-status=v.key class:red=red>
            <div class="st-chip" class:left=matches!(kind, StatusKind::Offline)>
                <span class="st-chip-icon"><Icon id=v.chip_icon size=15 /></span>
                <span style="white-space:nowrap;">{v.chip}</span>
                <span class="st-tag">{v.tag}</span>
            </div>
            <Globe kind=kind.clone() />
            <span class="st-code">{v.code}</span>
            <h1 class="st-title">{v.title}</h1>
            <p class="st-body">{v.body}</p>
            {matches!(kind, StatusKind::Offline).then(|| view! {
                <div class="st-stats">
                    {NET_STATS.iter().map(|(k, val, s)| view! {
                        <div class="st-stat"><span class="st-k">{*k}</span><span class="st-v">{*val}</span><span class="st-s">{*s}</span></div>
                    }).collect_view()}
                </div>
            })}
            {detail.map(|d| view! { <div class="st-trace"><span style="color:#F87171;">"[CRITICAL]"</span>" "{d}</div> })}
            <div class="st-actions">
                {v.actions
                    .iter()
                    .map(|(t, icon, act, primary)| {
                        let act = *act;
                        let log = log.clone();
                        view! {
                            <button class="st-btn" class:primary=*primary on:click=move |_| run(act, &log)>
                                <Icon id=*icon size=16 />{*t}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            {term.map(|t| {
                let copy = t.clone();
                view! {
                    <div class="st-term">
                        <div class="st-term-text">{t}</div>
                        <button class="dc-copy" style="top:10px;right:10px;width:30px;height:30px;color:var(--text-2);" title="Copy" aria-label="Copy" on:click=move |_| copy_text(&copy)>
                            <Icon id="i-copy" size=14 />
                        </button>
                    </div>
                }
            })}
            <span class="st-meta">{meta_of(&kind)}</span>
        </section>
    }
}
