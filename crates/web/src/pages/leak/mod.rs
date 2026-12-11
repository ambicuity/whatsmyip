// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.5 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Leak Test" for WebRTC Leak Test and DNS Leak Test. Opening it gathers ICE
//! candidates against Cloudflare STUN and compares the public ones with the addresses this
//! site saw over HTTP. DNS Leak Test looks up random names on our DNS zone and lists the
//! resolvers that asked our server for them (see `dns`).

pub mod dns;
mod parts;

use crate::net::get_json;
use crate::pages::values::NA;
use crate::probe::stun::{self, Gathered};
use crate::visitor::{Load, VisitorCtx, WebrtcRun, use_results, use_visitor};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::IpInfo;
use shared::connectivity::{addresses, ipv4_origin};
use shared::labels;
use shared::webrtc::{Candidate, Status, dedupe, leak_count, parse, public_ips, status, verdict};
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const WEBRTC: &str = "WebRTC Leak Test";
pub const DNS_LEAK: &str = "DNS Leak Test";
/// Longest STUN gathering.
const STUN_DEADLINE_MS: f64 = 4000.0;

/// The test's state; set by `run`, or directly by tests.
#[derive(Clone, Copy)]
pub struct LeakState {
    /// `None` until a gather finishes.
    pub gathered: RwSignal<Option<Gathered>>,
    pub running: RwSignal<bool>,
    /// The address the IPv4-only host saw, when it answered.
    pub v4_seen: RwSignal<Option<String>>,
    alive: StoredValue<Arc<AtomicBool>>,
}

impl LeakState {
    pub fn new() -> Self {
        Self {
            gathered: RwSignal::new(None),
            running: RwSignal::new(false),
            v4_seen: RwSignal::new(None),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
        }
    }

    /// Gathers again; ignored while a gather runs.
    pub fn run(self) {
        if self.running.get_untracked() {
            return;
        }
        self.running.set(true);
        self.gathered.set(None);
        let alive = self.alive.get_value();
        spawn_local(async move {
            let got = stun::gather(STUN_DEADLINE_MS, &alive).await;
            let _ = self.gathered.try_set(Some(got));
            let _ = self.running.try_set(false);
        });
    }

    /// The WebRTC tool's first run: also asks the IPv4-only host which address it sees.
    fn start(self) {
        let host = web_sys::window().and_then(|w| w.location().hostname().ok());
        if let Some(origin) = host.as_deref().and_then(ipv4_origin) {
            spawn_local(async move {
                if let Ok(i) = get_json::<IpInfo>(&format!("{origin}/api/ip")).await {
                    let _ = self.v4_seen.try_set(Some(i.ip));
                }
            });
        }
        self.run();
    }
}

impl Default for LeakState {
    fn default() -> Self {
        Self::new()
    }
}

/// The overall WebRTC outcome.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Verdict {
    /// Nothing gathered yet and nothing running (DNS Leak Test before "Re-run test").
    NotRun,
    Scanning,
    Unsupported,
    Secure,
    /// No leak found, but a public candidate had no HTTP address of its family to compare.
    Unverified,
    /// No public leak, but this many host candidates show the real local address.
    LocalExposed(usize),
    Leaking(usize),
}

/// What the page shows, derived from the state and the visitor.
#[derive(Clone, PartialEq)]
pub(crate) struct Facts {
    pub verdict: Verdict,
    pub cands: Vec<Candidate>,
    pub http: Vec<IpAddr>,
    pub stun_rtt_ms: Option<f64>,
    pub info: Option<IpInfo>,
    pub v6: Option<String>,
}

/// A public leak first, then an exposed local address, then what could not be compared.
fn judge(cands: &[Candidate], http: &[IpAddr]) -> Verdict {
    let count = |want: Status| cands.iter().filter(|c| status(c, http) == want).count();
    match (leak_count(cands, http), count(Status::Exposed)) {
        (0, 0) if count(Status::Unchecked) > 0 => Verdict::Unverified,
        (0, 0) => Verdict::Secure,
        (0, n) => Verdict::LocalExposed(n),
        (n, _) => Verdict::Leaking(n),
    }
}

/// Whether the verdict is settled enough to keep as this visit's result.
fn publishable(f: &Facts) -> bool {
    match f.verdict {
        Verdict::Secure | Verdict::Leaking(_) => true,
        Verdict::LocalExposed(_) => !f
            .cands
            .iter()
            .any(|c| status(c, &f.http) == Status::Unchecked),
        _ => false,
    }
}

fn facts(state: LeakState, visitor: VisitorCtx) -> Facts {
    let info = visitor.info.with(|l| match l {
        Load::Ready(i) => Some(i.clone()),
        _ => None,
    });
    let gathered = state.gathered.get();
    let cands = dedupe(
        gathered
            .iter()
            .flat_map(|g| g.candidates.iter().filter_map(|c| parse(c)))
            .collect(),
    );
    let v4_seen = state.v4_seen.get();
    let http: Vec<IpAddr> = info
        .iter()
        .map(|i| i.ip.as_str())
        .chain(v4_seen.as_deref())
        .filter_map(|s| s.parse().ok())
        .collect();
    let main = info.as_ref().map(|i| i.ip.as_str());
    let (_, v6) = addresses(main, v4_seen.as_deref(), &public_ips(&cands));
    let verdict = match (&gathered, state.running.get()) {
        (_, true) => Verdict::Scanning,
        (None, false) => Verdict::NotRun,
        (Some(g), _) if !g.supported => Verdict::Unsupported,
        _ => judge(&cands, &http),
    };
    let stun_rtt_ms = gathered.and_then(|g| g.stun_rtt_ms);
    Facts {
        verdict,
        cands,
        http,
        stun_rtt_ms,
        info,
        v6,
    }
}

fn header(f: Memo<Facts>) -> impl IntoView {
    let ip = move || f.with(|f| f.info.as_ref().map(|i| i.ip.clone()));
    let https = web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .as_deref()
        == Some("https:");
    let tag = move || {
        ip().map(|ip| {
            let fam = labels::family(&ip);
            if https {
                format!("[{fam}] [SECURE]")
            } else {
                format!("[{fam}]")
            }
        })
    };
    let about = move || {
        f.with(|f| {
            let i = f.info.as_ref();
            let org = i
                .and_then(|i| i.org.clone())
                .unwrap_or_else(|| NA.to_string());
            let asn = i
                .and_then(|i| i.asn_number)
                .map(|n| format!(" AS{n}"))
                .unwrap_or_default();
            let place = i
                .and_then(|i| {
                    let loc = i.location.as_deref()?;
                    Some(shared::format::mark_location(loc, i.city_source.as_deref()))
                })
                .unwrap_or_else(|| NA.to_string());
            format!(" | {org}{asn} · {place}")
        })
    };
    view! {
        <div class="lk-head">
            <div class="lk-head-text">
                <h1>"WEBRTC & DNS LEAK TEST"</h1>
                <p>"Real-time browser signaling, STUN/TURN candidate analysis, and DNS resolver exposure inspection."</p>
            </div>
            <div class="lk-id">
                <div class="lk-id-row">
                    <span class="lk-ip">{move || ip().unwrap_or_else(|| NA.to_string())}</span>
                    <span class="lk-id-tag"><span class="lk-id-k">"YOUR PUBLIC IDENTIFIER"</span><span class="lk-id-fam">{tag}</span></span>
                </div>
                <span class="lk-id-sub">
                    <span class="lk-v6">{move || f.with(|f| f.v6.clone()).unwrap_or_else(|| "not detected".into())}" [IPv6]"</span>
                    {about}
                </span>
            </div>
        </div>
    }
}

#[component]
pub fn LeakPage(
    #[prop(into)] tool: Signal<String>,
    /// Tests pass a state they fill themselves; the page then gathers nothing.
    #[prop(optional)]
    state: Option<LeakState>,
) -> impl IntoView {
    let given = state.is_some();
    let state = state.unwrap_or_default();
    let alive = state.alive.get_value();
    let dns_leak = dns::DnsLeak::new();
    on_cleanup(move || {
        alive.store(false, Ordering::Relaxed);
        dns_leak.close();
    });
    // STUN runs when the WebRTC tool is open (also after switching to it from DNS Leak
    // Test); DNS Leak Test alone gathers only when the visitor presses "Re-run test".
    Effect::new(move |_| {
        let idle = state.gathered.with_untracked(Option::is_none) && !state.running.get_untracked();
        if !given && tool.get() == WEBRTC && idle {
            state.start();
        }
    });
    let (visitor, results) = (use_visitor(), use_results());
    // The DNS test runs when DNS Leak Test is opened (its lookups go to our own zone).
    Effect::new(move |_| {
        if tool.get() == DNS_LEAK && dns_leak.idle() {
            dns_leak.run(results);
        }
    });
    let rerun = move || {
        state.run();
        if tool.get_untracked() == DNS_LEAK {
            dns_leak.run(results);
        }
    };
    let facts = Memo::new(move |_| facts(state, visitor));
    Effect::new(move |_| {
        facts.with(|f| {
            if publishable(f) {
                let mut found = verdict(&f.cands, &f.http);
                if let Some(old) = results.leak.get_untracked() {
                    (found.dns_servers, found.dns_leaks) = (old.dns_servers, old.dns_leaks);
                }
                results.leak.set(Some(found));
                results.webrtc.set(Some(WebrtcRun {
                    candidates: f.cands.clone(),
                    stun_rtt_ms: f.stun_rtt_ms,
                }));
            }
        })
    });
    let active = move |t: &'static str| Signal::derive(move || tool.get() == t);
    view! {
        <div class="lk-page">
            {header(facts)}
            {parts::tiles(facts, dns_leak)}
            <div class="lk-grid">
                <div class="lk-col">
                    {parts::candidates(facts, state, dns_leak, rerun, active(WEBRTC))}
                    {dns::card(dns_leak, active(DNS_LEAK))}
                </div>
                {parts::atlas(facts, dns_leak)}
            </div>
        </div>
    }
}
