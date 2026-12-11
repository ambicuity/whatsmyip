// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! ASN profile card. Our own API (GeoLite2 ASN) only; what it cannot know reads "not available".

use super::query::{Query, Timings, timed};
use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::values::Latest;
use crate::pages::values::{NA, thousands};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::AsnProfile;
use shared::validate::parse_asn;

const TAG: &str = "GeoLite2 ASN";
const EMPTY: &str = "Enter an AS number and look up its profile.";
const BAD_ASN: &str = "Enter a public AS number, such as AS3333.";
const NOT_FOUND: u16 = 404;

#[derive(Clone, Copy)]
pub struct AsnState {
    pub input: RwSignal<String>,
    pub query: RwSignal<Query<AsnProfile>>,
    /// The number last asked for, for the title while busy or failed.
    asked: RwSignal<Option<u32>>,
    timings: Option<Timings>,
    latest: Latest,
}

impl Default for AsnState {
    fn default() -> Self {
        Self {
            input: RwSignal::new(String::new()),
            query: RwSignal::new(Query::Idle),
            asked: RwSignal::new(None),
            timings: use_context::<Timings>(),
            latest: Latest::new(),
        }
    }
}

impl AsnState {
    pub fn apply(&self, input: String) {
        self.input.set(input);
        self.run();
    }

    pub fn run(&self) {
        let id = self.latest.next();
        let Ok(n) = parse_asn(&self.input.get_untracked()) else {
            self.asked.set(None);
            self.query.set(Query::invalid(BAD_ASN));
            return;
        };
        let s = *self;
        s.asked.set(Some(n));
        s.query.set(Query::Busy);
        spawn_local(async move {
            let got = timed::<AsnProfile>(&format!("/api/asn/{n}"), s.timings).await;
            if !s.latest.is(id) {
                return;
            }
            // The page may be gone by now.
            let _ = s.query.try_set(match got {
                Ok(p) => Query::Done(p),
                Err(e) => Query::from_error(&e),
            });
        });
    }
}

/// `14_800_000` → `~14.8M IPv4 addresses`, as the design writes it.
pub fn ip_space(n: u64) -> String {
    let short = match n {
        1_000_000.. => format!("{:.1}M", n as f64 / 1e6),
        1_000.. => format!("{:.1}K", n as f64 / 1e3),
        _ => n.to_string(),
    };
    format!("~{short} IPv4 addresses")
}

/// (label, value) rows of a profile, in the design's order.
pub fn asn_rows(p: &AsnProfile) -> Vec<(&'static str, String)> {
    let na = || NA.to_string();
    vec![
        ("Registry:", na()),
        ("Headquartered:", na()),
        (
            "Announced Prefixes:",
            match (p.announced_v4, p.announced_v6) {
                (Some(v4), Some(v6)) => format!(
                    "IPv4: {} prefixes  |  IPv6: {} prefixes",
                    thousands(v4.into()),
                    thousands(v6.into())
                ),
                _ => na(),
            },
        ),
        ("Total IP Space:", ip_space(p.ipv4_addresses)),
        ("Peering Connections:", na()),
        ("Peering Policy:", na()),
        ("Upstreams:", na()),
    ]
}

fn title(q: &Query<AsnProfile>, asked: Option<u32>) -> String {
    let code = asked.map(|n| format!("AS{n}"));
    match (q, code) {
        (Query::Done(p), _) => format!("{} · {}", p.asn, p.name.to_uppercase()),
        (
            Query::Failed {
                status: Some(NOT_FOUND),
                ..
            },
            Some(c),
        ) => format!("{c} · NOT FOUND"),
        (_, Some(c)) => c,
        (_, None) => "ASN Profile".to_string(),
    }
}

fn rows(state: AsnState) -> impl IntoView {
    move || {
        match state.query.get() {
        Query::Done(p) => asn_rows(&p)
            .into_iter()
            .map(|(k, v)| view! { <span class="rs-kv"><span class="rs-k w150">{k}</span><span class="rs-v">{v}</span></span> })
            .collect_view()
            .into_any(),
        Query::Idle => view! { <span class="rs-note">{EMPTY}</span> }.into_any(),
        Query::Busy => view! { <span class="rs-note">"Looking up the AS number…"</span> }.into_any(),
        Query::Failed { message, .. } => view! {
            <span class="rs-note" role="alert">{message}
                <button class="rs-retry" data-action="retry" on:click=move |_| state.run()>"Retry"</button>
            </span>
        }
        .into_any(),
    }
    }
}

fn peers(code: Signal<String>) -> impl IntoView {
    view! {
        <div class="rs-peers">
            <span style="margin-right:6px">{format!("Peers ({NA})")}</span>
            <svg width="76" height="60" viewBox="0 0 76 60" fill="none"><circle cx="6" cy="22" r="4" stroke="currentColor" stroke-width="1.2" fill="var(--card)"></circle><circle cx="6" cy="44" r="4" stroke="currentColor" stroke-width="1.2" fill="var(--card)"></circle><path d="M10 22 C 34 22, 40 32, 76 32" stroke="currentColor" stroke-width="1.2"></path><path d="M10 44 C 34 44, 40 32, 76 32" stroke="currentColor" stroke-width="1.2"></path></svg>
            <span class="rs-peer-code">{code}</span>
            <svg width="66" height="72" viewBox="0 0 66 72" fill="none"><path d="M0 36 C 30 36, 30 8, 58 8" stroke="currentColor" stroke-width="1.2"></path><path d="M0 36 L 58 36" stroke="currentColor" stroke-width="1.2"></path><path d="M0 36 C 30 36, 30 64, 58 64" stroke="currentColor" stroke-width="1.2"></path><circle cx="61" cy="8" r="4" stroke="currentColor" stroke-width="1.2" fill="var(--card)"></circle><circle cx="61" cy="36" r="4" stroke="currentColor" stroke-width="1.2" fill="var(--card)"></circle><circle cx="61" cy="64" r="4" stroke="currentColor" stroke-width="1.2" fill="var(--card)"></circle></svg>
            <span class="rs-peer-list"><span>{format!("Upstream ({NA})")}</span><span>{format!("IXPs ({NA})")}</span><span>{format!("Customers ({NA})")}</span></span>
        </div>
    }
}

#[component]
pub fn AsnCard(state: AsnState, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    fit::refit_on(move || state.query.track());
    let busy = move || state.query.with(Query::is_busy);
    let head = move || state.query.with(|q| title(q, state.asked.get()));
    let code = Signal::derive(move || match state.query.get() {
        Query::Done(p) => p.asn,
        _ => state
            .asked
            .get()
            .map_or_else(|| NA.to_string(), |n| format!("AS{n}")),
    });
    view! {
        <div class="rs-card" class:active=active data-part="asn">
            <div class="rs-query">
                <span class="rs-head"><Icon id="i-link" size=16 />"ASN PEERING & PREFIX PROFILE"</span>
                <div class="rs-form">
                    <input class="rs-input" aria-label="AS number" prop:value=move || state.input.get() on:input=move |e| state.input.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                    <button class="rs-btn square" title="Look up ASN" data-action="lookup" on:click=move |_| state.run()><Icon id="i-search" size=16 /></button>
                </div>
            </div>
            <div class="rs-bar"><span class="rs-bar-title">{head}</span><span class="rs-badge">{TAG}</span></div>
            <div class="rs-body" class:busy=busy>{rows(state)}{peers(code)}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_space_follows_design_format() {
        assert_eq!(ip_space(14_800_000), "~14.8M IPv4 addresses");
        assert_eq!(ip_space(8_960), "~9.0K IPv4 addresses");
        assert_eq!(ip_space(256), "~256 IPv4 addresses");
    }

    #[test]
    fn title_reports_not_found() {
        let q = Query::Failed {
            status: Some(404),
            message: "x".into(),
        };
        assert_eq!(title(&q, Some(64500)), "AS64500 · NOT FOUND");
        assert_eq!(title(&Query::Idle, None), "ASN Profile");
    }
}
