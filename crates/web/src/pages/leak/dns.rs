// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The DNS half of the Leak Test page, and the run state the Security page's In-depth DNS
//! Leak card also uses (each page owns its own run). A run looks up random names on our
//! zone and lists the resolvers that asked our DNS server for them; each is compared with
//! the network of the visitor's IP.

use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::leak::{self, LeakRun};
use crate::visitor::ResultsCtx;
use leptos::prelude::*;
use shared::api::LeakResolver;
use shared::results::LeakResult;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy)]
pub struct DnsLeak {
    pub busy: RwSignal<bool>,
    pub outcome: RwSignal<Option<Result<LeakRun, String>>>,
    alive: StoredValue<Arc<AtomicBool>>,
}

impl DnsLeak {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
            outcome: RwSignal::new(None),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
        }
    }

    /// Not run on this page yet, and nothing running.
    pub fn idle(self) -> bool {
        !self.busy.get_untracked() && self.outcome.with_untracked(Option::is_none)
    }

    /// The page closed: nothing more is looked up or fetched.
    pub fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
    }

    /// Runs the test; ignored while one runs. Results also go to `results.leak`.
    pub fn run(self, results: ResultsCtx) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            let Some(got) = leak::run(alive).await else {
                return;
            };
            publish(results, got.as_ref().ok());
            let _ = self.outcome.try_set(Some(got));
            let _ = self.busy.try_set(false);
        });
    }
}

impl Default for DnsLeak {
    fn default() -> Self {
        Self::new()
    }
}

/// Feeds Home, IP Info and the report. A failed run, or one no resolver reached, measured
/// nothing: it clears an earlier run's result rather than leave it showing.
fn publish(results: ResultsCtx, run: Option<&LeakRun>) {
    let first = run.and_then(|r| r.report.resolvers.first().map(|f| (r, f)));
    let (servers, leaks) = match first {
        Some((run, f)) => (
            Some((run.report.resolvers.len(), who(f))),
            run.report
                .leaks
                .map(|n| usize::try_from(n).unwrap_or(usize::MAX)),
        ),
        None => (None, None),
    };
    if servers.is_none() && results.leak.with_untracked(Option::is_none) {
        return;
    }
    let _ = results.leak.try_update(|l| match l {
        Some(l) => {
            l.dns_servers = servers;
            l.dns_leaks = leaks;
        }
        None => {
            *l = Some(LeakResult {
                webrtc_leak: None,
                local_ip: None,
                dns_servers: servers,
                dns_leaks: leaks,
            });
        }
    });
}

/// The resolver's name: the public service, else its network's organisation, else its IP.
pub fn who(r: &LeakResolver) -> String {
    r.name
        .clone()
        .or_else(|| r.org.clone())
        .unwrap_or_else(|| r.ip.clone())
}

pub fn isp(r: &LeakResolver) -> String {
    match (&r.org, &r.asn) {
        (Some(o), Some(a)) => format!("{o} ({a})"),
        (Some(o), None) => o.clone(),
        (None, Some(a)) => a.clone(),
        (None, None) => NA.into(),
    }
}

pub fn place(r: &LeakResolver) -> String {
    match (&r.city, &r.country_code) {
        (Some(c), Some(cc)) => format!("{c}, {cc}"),
        (None, Some(cc)) => cc.clone(),
        (Some(c), None) => c.clone(),
        (None, None) => NA.into(),
    }
}

pub fn kind_label(r: &LeakResolver) -> &'static str {
    match r.kind.as_str() {
        "same_network" => "Same network",
        "public" => "Public",
        "other" => "Other network",
        _ => NA,
    }
}

/// DNS Status tile: value and note.
pub fn status(d: DnsLeak) -> (String, String) {
    if d.busy.get() {
        return ("Checking…".into(), "(Looking up test names)".into());
    }
    d.outcome.with(|o| match o {
        None => ("Not Run".into(), "(Open DNS Leak Test)".into()),
        Some(Err(e)) => (NA.into(), format!("({e})")),
        Some(Ok(run)) => match run.report.leaks {
            _ if run.report.resolvers.is_empty() => {
                (NA.into(), "(No resolver reached our server)".into())
            }
            None => (NA.into(), "(Resolver networks unknown)".into()),
            Some(0) => ("No Leak Detected".into(), "(0 Exposed Resolvers)".into()),
            Some(1) => ("Leak Detected".into(), "(1 Exposed Resolver)".into()),
            Some(n) => ("Leak Detected".into(), format!("({n} Exposed Resolvers)")),
        },
    })
}

/// Score line and the sentence after it; `None` before a finished run.
pub fn score(run: &LeakRun) -> (String, String, bool) {
    let r = &run.report;
    let n = r.resolvers.len();
    match (r.score, r.leaks) {
        _ if n == 0 => (
            format!("DNS Leak Score: {NA}"),
            ". No resolver reached our DNS server; the lookups may be blocked.".into(),
            false,
        ),
        (Some(s), Some(0)) => (
            format!("DNS Leak Score: {s}/100 (Safe)"),
            format!(
                ". {n} resolver(s) sent {} queries; none is outside your network or a public resolver.",
                r.queries
            ),
            true,
        ),
        (Some(s), Some(k)) => (
            format!("DNS Leak Score: {s}/100 (Leaking)"),
            format!(". {k} of {n} resolvers are in another network than your IP address."),
            false,
        ),
        _ => (
            format!("DNS Leak Score: {NA}"),
            ". The resolvers' networks could not be identified.".into(),
            false,
        ),
    }
}

fn pill(r: &LeakResolver) -> impl IntoView {
    let (class, word) = match r.kind.as_str() {
        "same_network" | "public" => ("lk-pill", "SECURE"),
        "other" => ("lk-pill leak", "LEAK"),
        _ => ("lk-pill warn", "UNVERIFIED"),
    };
    view! { <span class=class>{word}</span> }
}

fn rows(d: DnsLeak) -> impl IntoView {
    move || {
        let busy = d.busy.get();
        d.outcome.with(|o| {
            let empty = |msg: String| view! { <div class="lk-empty">{msg}</div> }.into_any();
            match o {
                _ if busy => empty("Looking up test names…".into()),
                None => empty("Not run yet".into()),
                Some(Err(e)) => empty(e.clone()),
                Some(Ok(run)) if run.report.resolvers.is_empty() => {
                    empty("No resolver reached our DNS server".into())
                }
                Some(Ok(run)) => run
                    .report
                    .resolvers
                    .iter()
                    .map(|r| {
                        view! {
                            <div class="lk-tr dns">
                                <span class="lk-addr">{r.ip.clone()}</span><span>{isp(r)}</span><span>{place(r)}</span>
                                <span>{kind_label(r)}</span><span class="lk-net">{NA}</span>{pill(r)}
                            </div>
                        }
                    })
                    .collect_view()
                    .into_any(),
            }
        })
    }
}

fn footer(d: DnsLeak) -> impl IntoView {
    move || {
        d.outcome.with(|o| match o {
            Some(Ok(run)) if !d.busy.get() => {
                let (line, rest, good) = score(run);
                let icon = if good { "i-check" } else { "i-info" };
                view! {
                    <div class="lk-score" class:bad=!good>
                        <Icon id=icon size=16 /><span><span class="lk-score-k">{line}</span>{rest}</span>
                    </div>
                }
                .into_any()
            }
            _ => ().into_any(),
        })
    }
}

pub fn card(d: DnsLeak, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="lk-card" class:active=move || active.get() data-part="dns">
            <span class="lk-card-title"><Icon id="i-layers" size=16 />"DNS RESOLVER LIST & LEAK SCORE"</span>
            <div class="lk-scroll">
                <div class="lk-table">
                    <div class="lk-th dns"><span>"RESOLVER IP"</span><span>"ISP / ASN"</span><span>"LOCATION"</span><span>"TYPE"</span><span>"ENCRYPTION"</span><span>"LEAK STATUS"</span></div>
                    {rows(d)}
                </div>
            </div>
            {footer(d)}
        </div>
    }
}
