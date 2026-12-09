// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! In-depth DNS Leak card. Runs its own lookup the same way as the Leak Test page: random
//! names on our DNS zone, then the resolvers that asked our server for them, each compared
//! with the network of the visitor's IP. "Server Queries Executed" counts the queries our server received.

use crate::components::icon::Icon;
use crate::pages::leak::dns::{DnsLeak, kind_label, who};
use crate::pages::values::NA;
use crate::probe::leak::LeakRun;
use leptos::prelude::*;
use shared::api::LeakResolver;

/// Badge class and text.
fn badge(d: DnsLeak) -> (&'static str, String) {
    if d.busy.get() {
        return ("sc-badge blue", "CHECKING…".into());
    }
    d.outcome.with(|o| match o {
        None => ("sc-badge", "NOT RUN".into()),
        Some(Err(_)) => ("sc-badge", NA.to_uppercase()),
        Some(Ok(run)) => match run.report.leaks {
            _ if run.report.resolvers.is_empty() => {
                ("sc-badge amber", "NO RESOLVER REACHED US".into())
            }
            None => ("sc-badge amber", "UNVERIFIED · NETWORKS UNKNOWN".into()),
            Some(0) => ("sc-badge green", "SECURE · ZERO LEAKS DETECTED".into()),
            Some(1) => (
                "sc-badge red",
                "LEAK · 1 RESOLVER IN ANOTHER NETWORK".into(),
            ),
            Some(n) => (
                "sc-badge red",
                format!("LEAK · {n} RESOLVERS IN OTHER NETWORKS"),
            ),
        },
    })
}

/// The sentence under the rows.
fn note(o: Option<&Result<LeakRun, String>>) -> String {
    match o {
        None => "Opens with this tool: looks up test names on our DNS server.".into(),
        Some(Err(e)) => e.clone(),
        Some(Ok(run)) => {
            let r = &run.report;
            match r.leaks {
                _ if r.resolvers.is_empty() => {
                    "No resolver reached our DNS server; the lookups may be blocked.".into()
                }
                None => "The resolvers' networks could not be identified.".into(),
                Some(0) => "No resolver outside your network or a known public resolver.".into(),
                Some(n) => format!(
                    "{n} of {} resolvers are in another network than your IP address.",
                    r.resolvers.len()
                ),
            }
        }
    }
}

fn row(r: &LeakResolver) -> impl IntoView {
    let label = match &r.country_code {
        Some(cc) => format!("{} ({cc})", who(r)),
        None => who(r),
    };
    let icon = if r.kind == "other" {
        "i-info"
    } else {
        "i-check"
    };
    view! {
        <div class="sc-dns-row" class:bad=r.kind == "other">
            <span class="sc-dns-name"><Icon id=icon size=14 />{label}</span>
            <span>{r.ip.clone()}</span>
            <span>{kind_label(r)}</span>
        </div>
    }
}

fn rows(d: DnsLeak) -> impl IntoView {
    move || {
        d.outcome.with(|o| match o {
            Some(Ok(run)) if !d.busy.get() => run
                .report
                .resolvers
                .iter()
                .map(row)
                .collect_view()
                .into_any(),
            _ => ().into_any(),
        })
    }
}

pub fn dns_card(d: DnsLeak, active: Signal<bool>) -> impl IntoView {
    let queries = move || {
        d.outcome.with(|o| match o {
            Some(Ok(run)) if !d.busy.get() => {
                Some(format!("{} Server Queries Executed", run.report.queries))
            }
            _ => None,
        })
    };
    view! {
        <div class="sc-card sc-pad g6" class:active=move || active.get() data-part="dns">
            <span class="sc-title"><Icon id="icon-globe" size=17 style="color:var(--blue);" />"IN-DEPTH DNS LEAK TEST"</span>
            <span class=move || badge(d).0><Icon id="icon-shield" size=13 />{move || badge(d).1}</span>
            {move || queries().map(|q| view! { <span class="sc-dns-count">{q}</span> })}
            <div class="sc-dns-rows">{rows(d)}</div>
            <span class="sc-note">{move || if d.busy.get() { "Looking up test names…".to_string() } else { d.outcome.with(|o| note(o.as_ref())) }}</span>
        </div>
    }
}
