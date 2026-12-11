// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS Record Inspector: one row per record type from `/api/dns`.

use super::DnsState;
use crate::components::icon::Icon;
use crate::pages::values::{LOOKING, NA};
use leptos::prelude::*;
use shared::api::{BulkItem, DnsReport};

const FILTERS: [&str; 8] = ["ALL", "A", "AAAA", "CNAME", "MX", "TXT", "NS", "DNSSEC"];

#[derive(Clone, PartialEq)]
struct Row {
    kind: &'static str,
    value: String,
    empty: bool,
    ttl: String,
    geo: String,
    status: &'static str,
}

fn records(r: &DnsReport, kind: &str) -> Vec<String> {
    match kind {
        "A" => r.a.clone(),
        "AAAA" => r.aaaa.clone(),
        "CNAME" => r.cname.clone(),
        "MX" => r.mx.clone(),
        "TXT" => r.txt.clone(),
        _ => r.ns.clone(),
    }
}

/// Where the type's first address is, from `/api/bulk`; blank for non-address types.
fn geo(kind: &str, list: &[String], geo: &[BulkItem]) -> String {
    let Some(first) = list.first().filter(|_| kind == "A" || kind == "AAAA") else {
        return String::new();
    };
    geo.iter()
        .find(|g| &g.ip == first)
        .and_then(|g| {
            let source = g.city_source.as_deref();
            g.location
                .as_deref()
                .map(|l| shared::format::mark_location(l, source))
                .or_else(|| g.country.clone())
        })
        .unwrap_or_else(|| NA.into())
}

fn rows(r: &DnsReport, located: &[BulkItem], filter: &str) -> Vec<Row> {
    let status = match r.dnssec {
        Some(true) => "Signed",
        Some(false) => "Unsigned",
        None => NA,
    };
    ["A", "AAAA", "CNAME", "MX", "TXT", "NS"]
        .into_iter()
        .filter(|k| matches!(filter, "ALL" | "DNSSEC") || filter == *k)
        .map(|kind| {
            let list = records(r, kind);
            Row {
                kind,
                empty: list.is_empty(),
                value: if list.is_empty() {
                    "No records".into()
                } else {
                    list.join("\n")
                },
                ttl: r
                    .ttl
                    .get(kind)
                    .copied()
                    .flatten()
                    .map(|t| t.to_string())
                    .unwrap_or_default(),
                geo: geo(kind, &list, located),
                status: if list.is_empty() { "" } else { status },
            }
        })
        .collect()
}

fn row_view(r: Row) -> impl IntoView {
    let class = match r.status {
        "Signed" => "dn-rec-status ok",
        _ => "dn-rec-status",
    };
    view! {
        <div class="dn-rec-cols dn-rec-row">
            <span class="dn-rec-type">{r.kind}</span>
            <span class="dn-rec-val" class:dim=r.empty>{r.value}</span>
            <span>{r.ttl}</span>
            <span>{r.geo}</span>
            <span class="dn-rec-end">
                {(r.status == "Signed").then(|| view! { <Icon id="i-check" size=18 /> })}
                <span class=class>{r.status}</span>
            </span>
        </div>
    }
}

fn body(state: DnsState) -> impl IntoView {
    move || {
        let filter = state.filter.get();
        state.report.with(|r| match r {
            Some(Ok(r)) => state
                .geo
                .with(|g| rows(r, g, filter))
                .into_iter()
                .map(row_view)
                .collect_view()
                .into_any(),
            Some(Err(e)) => view! { <div class="dn-empty">{e.clone()}</div> }.into_any(),
            None if state.records_busy.get() => {
                view! { <div class="dn-empty">{LOOKING}</div> }.into_any()
            }
            None => view! { <div class="dn-empty">"Not run"</div> }.into_any(),
        })
    }
}

pub fn card(state: DnsState, active: Signal<bool>) -> impl IntoView {
    let filters = FILTERS.map(|f| {
        let on = move || state.filter.get() == f;
        view! {
            <button class="dn-filter" class:on=on on:click=move |_| state.filter.set(f)>{f}</button>
        }
    });
    view! {
        <div class="dn-card" class:active=move || active.get()>
            <span class="dn-card-title"><Icon id="icon-globe" size=16 style="color:var(--blue);" />"DNS RECORD INSPECTOR"</span>
            <div class="dn-filters">{filters.to_vec()}</div>
            <div class="dn-scroll">
                <div class="dn-table">
                    <div class="dn-rec-cols dn-head"><span>"#"</span><span>"Record"</span><span>"TTL"</span><span>"Geo"</span><span class="dn-right-text">"Status"</span></div>
                    {body(state)}
                </div>
            </div>
        </div>
    }
}
