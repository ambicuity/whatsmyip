// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS poisoning and HTTPS censorship check. Our server's answers (`/api/censorship`) and
//! the visitor's own DoH answers are compared by network (ASN); each tile says where it
//! was measured from.

use super::DnsState;
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::probe::doh;
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;
use shared::api::{BulkItem, CensorshipReport, Vantage};
use shared::censorship::{Verdict, consensus, private_consensus, risk, verdict};

/// Tiles before results arrive, in the order the server and browser report them.
const NAMES: [&str; 8] = [
    "Cloudflare DoH",
    "Google DoH",
    "Quad9 DoH",
    "NextDNS DoH",
    "OpenDNS DoH",
    "Cloudflare UDP",
    "Cloudflare DoH (your browser)",
    "Google DoH (your browser)",
];

#[derive(Clone, Copy)]
pub struct CensorState {
    pub busy: RwSignal<bool>,
    pub server: RwSignal<Option<Result<CensorshipReport, String>>>,
    pub browser: RwSignal<Vec<Vantage>>,
    /// HTTPS reach from the browser: reached, and how long it took.
    pub reach: RwSignal<Option<(bool, Option<f64>)>>,
    ran: RwSignal<bool>,
    pending: RwSignal<u8>,
}

impl CensorState {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
            server: RwSignal::new(None),
            browser: RwSignal::new(Vec::new()),
            reach: RwSignal::new(None),
            ran: RwSignal::new(false),
            pending: RwSignal::new(0),
        }
    }

    /// Not run yet for this domain, and nothing running.
    pub fn idle(self) -> bool {
        !self.ran.get_untracked() && !self.busy.get_untracked()
    }

    pub fn forget(self) {
        self.server.set(None);
        self.browser.set(Vec::new());
        self.reach.set(None);
        self.ran.set(false);
    }

    fn done(self) {
        let left = self.pending.try_update(|n| {
            *n = n.saturating_sub(1);
            *n
        });
        if left == Some(0) {
            let _ = self.busy.try_set(false);
        }
    }

    pub fn run(self, page: DnsState, domain: String) {
        if self.busy.get_untracked() {
            return;
        }
        self.ran.set(true);
        self.busy.set(true);
        self.pending.set(3);
        let path = format!("/api/censorship/{}", js_sys::encode_uri_component(&domain));
        leptos::task::spawn_local(async move {
            if let Some(got) = page.fetch::<CensorshipReport>(path).await {
                let _ = self.server.try_set(Some(got));
            }
            self.done();
        });
        let name = domain.clone();
        leptos::task::spawn_local(async move {
            if let Some(found) = browser_vantages(page, &name).await {
                let _ = self.browser.try_set(found);
            }
            self.done();
        });
        leptos::task::spawn_local(async move {
            if let Some(controller) = page.track() {
                let got = doh::reach(&domain, &controller).await;
                page.release(&controller);
                if page.live() {
                    let _ = self.reach.try_set(Some(got));
                }
            }
            self.done();
        });
    }
}

/// Both browser queries, each answer tagged with its network via `/api/bulk`; `None`
/// once the page has closed (nothing more is sent). When the networks cannot be looked
/// up, answers are marked unchecked rather than judged.
async fn browser_vantages(page: DnsState, name: &str) -> Option<Vec<Vantage>> {
    let mut found = Vec::new();
    for (label, endpoint) in doh::RESOLVERS {
        let controller = page.track()?;
        found.push(doh::query(label, endpoint, name, &controller).await);
        page.release(&controller);
    }
    let ips: Vec<String> = found.iter().flat_map(|v| v.answers.clone()).collect();
    if ips.is_empty() || !page.live() {
        return page.live().then_some(found);
    }
    let known = crate::net::post_json::<Vec<BulkItem>>("/api/bulk", &ips.join("\n")).await;
    if !page.live() {
        return None;
    }
    let Ok(known) = known else {
        return Some(found.into_iter().map(unchecked).collect());
    };
    let tagged = found
        .into_iter()
        .map(|mut v| {
            let mut asns: Vec<String> = v
                .answers
                .iter()
                .filter_map(|a| known.iter().find(|k| &k.ip == a))
                .filter_map(|k| k.asn.as_deref()?.split(' ').next().map(str::to_string))
                .collect();
            asns.sort();
            asns.dedup();
            v.asns = asns;
            v
        })
        .collect();
    Some(tagged)
}

fn server_vantages(state: CensorState) -> Option<Vec<Vantage>> {
    state.server.with(|s| {
        s.as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(|r| r.server.clone())
    })
}

/// Every vantage point with its verdict, server first.
fn judged(state: CensorState) -> Option<Vec<(Vantage, Verdict)>> {
    let server = server_vantages(state)?;
    let all: Vec<Vantage> = server.iter().cloned().chain(state.browser.get()).collect();
    let agreed = consensus(&server);
    let private = private_consensus(&server);
    let any = all
        .iter()
        .any(|v| v.outcome == "answers" && !v.answers.is_empty());
    Some(
        all.into_iter()
            .map(|v| {
                let verdict = verdict(&v, &agreed, &private, any);
                (v, verdict)
            })
            .collect(),
    )
}

/// Answers whose networks could not be looked up: shown, but not judged.
fn unchecked(v: Vantage) -> Vantage {
    if v.outcome == "answers" && !v.answers.is_empty() {
        Vantage {
            outcome: "unchecked".into(),
            ..v
        }
    } else {
        v
    }
}

fn label(v: Verdict) -> &'static str {
    match v {
        Verdict::Match => "Match",
        Verdict::Differs => "Differs",
        Verdict::Bogus => "Bogus answer",
        Verdict::InjectedNx => "Injected NXDOMAIN",
        Verdict::NoAnswer => "No answer",
    }
}

fn answer_line(v: &Vantage) -> String {
    match (v.outcome.as_str(), v.answers.first()) {
        ("nxdomain", _) => "NXDOMAIN".into(),
        ("answers", Some(ip)) if v.asns.is_empty() => ip.clone(),
        ("answers", Some(ip)) => format!("{ip} · {}", v.asns.join(", ")),
        ("answers", None) => "No records".into(),
        ("unchecked", Some(ip)) => format!("{ip} · {NA}"),
        _ => "No reply".into(),
    }
}

fn tile(
    name: String,
    code: String,
    found: Option<(Vantage, Verdict)>,
    busy: bool,
) -> impl IntoView {
    let (line1, line2, color) = match &found {
        Some((v, verdict)) => {
            let ms = v.ms.map_or(NA.to_string(), |ms| format!("{ms:.0}ms"));
            let color = match verdict {
                Verdict::Match => "var(--green)",
                Verdict::NoAnswer => "var(--track)",
                _ => "var(--red)",
            };
            let word = if v.outcome == "unchecked" {
                NA
            } else {
                label(*verdict)
            };
            (format!("{word} · {ms}"), answer_line(v), color)
        }
        None if busy => ("Checking…".to_string(), String::new(), "var(--track)"),
        None => ("Not run".to_string(), String::new(), "var(--track)"),
    };
    view! {
        <div class="dn-node">
            <div class="dn-node-head">
                <span class="dn-node-name"><span class="dn-code">{code}</span>{name}</span>
                <span class="dn-signal" aria-hidden="true">
                    {[5, 8, 11].map(|h| view! { <span style:height=format!("{h}px") style:background=color></span> }).to_vec()}
                    <span style="height:13px;background:var(--track);"></span>
                </span>
            </div>
            <span class="dn-node-line">{line1}</span>
            <span class="dn-node-line">{line2}</span>
        </div>
    }
}

fn tiles(state: CensorState) -> impl IntoView {
    let visitor = use_context::<VisitorCtx>();
    move || {
        let cc = visitor
            .and_then(|v| {
                v.info.with(|i| match i {
                    Load::Ready(i) => i.country_code.clone(),
                    _ => None,
                })
            })
            .unwrap_or_else(|| "YOU".into());
        let busy = state.busy.get();
        let judged = judged(state).filter(|_| !busy);
        NAMES
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let code = if i < 6 { "SV".to_string() } else { cc.clone() };
                let found = judged
                    .as_ref()
                    .and_then(|j| j.iter().find(|(v, _)| v.name == *name).cloned());
                tile(name.to_string(), code, found, busy)
            })
            .collect_view()
    }
}

/// The six rows beside the matrix: key, bold value, note.
fn rows(state: CensorState) -> Vec<(&'static str, String, String)> {
    let busy = state.busy.get();
    let wait = || (if busy { "Checking…" } else { NA }).to_string();
    let browser = match state.reach.get() {
        Some((true, ms)) => (
            "REACHED".into(),
            ms.map_or(String::new(), |ms| format!("({ms:.0} ms)")),
        ),
        Some((false, _)) => ("NOT REACHED".into(), "(request failed)".into()),
        None => (wait(), String::new()),
    };
    let server = state.server.with(|s| match s {
        Some(Ok(r)) if r.reach.ok => (
            "REACHED".into(),
            format!(
                "({}{})",
                r.reach.detail,
                r.reach
                    .ms
                    .map_or(String::new(), |ms| format!(", {ms:.0} ms"))
            ),
        ),
        Some(Ok(r)) => ("NOT REACHED".into(), format!("({})", r.reach.detail)),
        Some(Err(e)) => (NA.into(), format!("({e})")),
        None => (wait(), String::new()),
    });
    let mut out = vec![
        ("HTTPS reach from your browser", browser.0, browser.1),
        ("HTTPS reach from our server", server.0, server.1),
    ];
    let Some(j) = judged(state).filter(|_| !busy) else {
        for k in [
            "DNS answers tampered",
            "Private or bogus answers",
            "Injected NXDOMAIN",
            "Censorship Risk Index",
        ] {
            out.push((k, wait(), String::new()));
        }
        return out;
    };
    out.extend(tampering_rows(state, &j));
    out
}

/// The four tampering rows from every vantage point's verdict.
fn tampering_rows(
    state: CensorState,
    j: &[(Vantage, Verdict)],
) -> Vec<(&'static str, String, String)> {
    let verdicts: Vec<Verdict> = j.iter().map(|(_, v)| *v).collect();
    let (flagged, answered, pct) = risk(&verdicts);
    let count = |want: Verdict| verdicts.iter().filter(|v| **v == want).count().to_string();
    // A private address the vantage points agree on is what the name is, not tampering.
    let private = server_vantages(state)
        .map(|s| private_consensus(&s))
        .unwrap_or_default();
    let note = if private.is_empty() {
        "Vantage Points".to_string()
    } else {
        format!(
            "Vantage Points · the name resolves to a private address ({})",
            private.join(", ")
        )
    };
    vec![
        (
            "DNS answers tampered",
            format!("{flagged}/{answered}"),
            "Vantage Points".into(),
        ),
        ("Private or bogus answers", count(Verdict::Bogus), note),
        (
            "Injected NXDOMAIN",
            count(Verdict::InjectedNx),
            "Vantage Points".into(),
        ),
        (
            "Censorship Risk Index",
            format!("{pct:.1}%"),
            format!("({flagged} of {answered} vantage points)"),
        ),
    ]
}

pub fn card(page: DnsState, active: Signal<bool>) -> impl IntoView {
    let state = page.censor;
    let list = move || {
        rows(state)
            .into_iter()
            .map(|(k, b, v)| view! {
                <div class="dn-dpi-row"><span class="dn-dpi-k">{k}</span><span class="dn-dpi-v"><b>{b}</b>" "{v}</span></div>
            })
            .collect_view()
    };
    view! {
        <div class="dn-card dn-censor" class:active=move || active.get()>
            <span class="dn-card-title"><Icon id="icon-globe" size=16 style="color:var(--blue);" />"DNS POISONING & HTTPS CENSORSHIP CHECK MATRIX"</span>
            <div class="dn-censor-grid">
                <div class="dn-col">
                    <span class="dn-sub-title">"Vantage Point Verification Matrix (server and your browser)"</span>
                    <div class="dn-nodes">{tiles(state)}</div>
                </div>
                <div class="dn-col dn-dpi">
                    <span class="dn-sub-title gap">"HTTPS Reachability & DNS Tampering Tests"</span>
                    {list}
                </div>
            </div>
        </div>
    }
}
