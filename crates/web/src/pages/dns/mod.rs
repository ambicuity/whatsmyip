// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS Resolution and Censorship Check, one page as in the design. Records and the resolver
//! comparison come from our server; opening Censorship Check adds the visitor's own answers.

mod censor;
mod records;
mod resolvers;

use crate::net::get_json_cancellable;
use crate::pages::values::pending_for;
use crate::probe::sleep;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use serde::de::DeserializeOwned;
use shared::api::{BulkItem, DnsReport, ResolverRow};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const DNS: &str = "DNS Resolution";
pub const CENSORSHIP: &str = "Censorship Check";

const DEFAULT_DOMAIN: &str = "riteshrana.engineer";
/// Longer than the server's own limits (8 s DNS, 10 s checks), so its message arrives first.
const DEADLINE: Duration = Duration::from_secs(15);
/// How often "Last Checked" is refreshed, as in the design.
const CLOCK_MS: i32 = 15_000;

/// A fetched value: `None` until the first answer, then the data or the error text.
type Fetched<T> = RwSignal<Option<Result<T, String>>>;

#[derive(Clone, Copy)]
pub struct DnsState {
    pub domain: RwSignal<String>,
    pub report: Fetched<DnsReport>,
    /// Location of the first A and AAAA address (from `/api/bulk`).
    pub geo: RwSignal<Vec<BulkItem>>,
    pub resolvers: Fetched<Vec<ResolverRow>>,
    pub records_busy: RwSignal<bool>,
    pub resolvers_busy: RwSignal<bool>,
    pub checked_at: RwSignal<Option<f64>>,
    pub now: RwSignal<f64>,
    pub filter: RwSignal<&'static str>,
    pub censor: censor::CensorState,
    alive: StoredValue<Arc<AtomicBool>>,
    requests: StoredValue<Vec<web_sys::AbortController>, LocalStorage>,
}

/// Settings › DNS resolver as the API's `resolver` value and its label.
fn chosen_resolver() -> Signal<(&'static str, &'static str)> {
    let theme = use_context::<ThemeCtx>();
    Signal::derive(move || {
        let picked = theme
            .map(|t| t.settings.with(|s| s.resolver.clone()))
            .unwrap_or_default();
        match picked.split(' ').next().unwrap_or_default() {
            "Google" => ("google", "Google 8.8.8.8"),
            "Quad9" => ("quad9", "Quad9 9.9.9.9"),
            "Cloudflare" => ("cloudflare", "Cloudflare 1.1.1.1"),
            _ => ("cloudflare", "Cloudflare 1.1.1.1 (default)"),
        }
    })
}

impl DnsState {
    fn new() -> Self {
        Self {
            domain: RwSignal::new(DEFAULT_DOMAIN.into()),
            report: RwSignal::new(None),
            geo: RwSignal::new(Vec::new()),
            resolvers: RwSignal::new(None),
            records_busy: RwSignal::new(false),
            resolvers_busy: RwSignal::new(false),
            checked_at: RwSignal::new(None),
            now: RwSignal::new(js_sys::Date::now()),
            filter: RwSignal::new("ALL"),
            censor: censor::CensorState::new(),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
            requests: StoredValue::new_local(Vec::new()),
        }
    }

    /// The domain as typed, or the design's default when the box is empty.
    pub fn target(self) -> String {
        let d = self.domain.get_untracked();
        let d = d.trim().trim_end_matches('.').to_ascii_lowercase();
        if d.is_empty() {
            DEFAULT_DOMAIN.into()
        } else {
            d
        }
    }

    fn busy(self) -> bool {
        self.records_busy.get_untracked()
            || self.resolvers_busy.get_untracked()
            || self.censor.busy.get_untracked()
    }

    fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
        self.requests
            .with_value(|r| r.iter().for_each(web_sys::AbortController::abort));
    }

    fn tick_clock(self) {
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            while alive.load(Ordering::Relaxed) {
                sleep(CLOCK_MS).await;
                let _ = self.now.try_set(js_sys::Date::now());
            }
        });
    }

    /// Whether the page is still open.
    pub fn live(self) -> bool {
        self.alive.get_value().load(Ordering::Relaxed)
    }

    /// A controller aborted when the page closes; `None` once it is gone. Hand it back
    /// with [`Self::release`] when its request ends.
    pub fn track(self) -> Option<web_sys::AbortController> {
        if !self.live() {
            return None;
        }
        let controller = web_sys::AbortController::new().ok()?;
        self.requests.update_value(|r| r.push(controller.clone()));
        Some(controller)
    }

    pub fn release(self, controller: &web_sys::AbortController) {
        self.requests
            .update_value(|r| r.retain(|c| c != controller));
    }

    /// An input that is not a domain: say so and contact nobody.
    fn refuse(self, why: String) {
        self.report.set(Some(Err(why)));
        self.resolvers.set(None);
        self.geo.set(Vec::new());
        self.censor.forget();
    }

    /// GETs `path` (cancelled when the page closes); `None` once the page is gone.
    async fn fetch<T: DeserializeOwned>(self, path: String) -> Option<Result<T, String>> {
        let controller = self.track()?;
        let got = get_json_cancellable::<T>(&path, DEADLINE, &controller).await;
        self.release(&controller);
        self.live().then(|| got.map_err(|e| e.user_text()))
    }

    /// Records, then the location of the first A and AAAA address.
    fn run_records(self, domain: String, via: &'static str) {
        self.records_busy.set(true);
        leptos::task::spawn_local(async move {
            let path = format!(
                "/api/dns/{}?resolver={via}",
                js_sys::encode_uri_component(&domain)
            );
            let Some(got) = self.fetch::<DnsReport>(path).await else {
                return;
            };
            let firsts: Vec<String> = got
                .as_ref()
                .map(|r| {
                    r.a.iter()
                        .take(1)
                        .chain(r.aaaa.iter().take(1))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let _ = self.report.try_set(Some(got));
            let _ = self.checked_at.try_set(Some(js_sys::Date::now()));
            let _ = self.now.try_set(js_sys::Date::now());
            let _ = self.records_busy.try_set(false);
            if !firsts.is_empty() {
                let body = firsts.join("\n");
                let found = crate::net::post_json::<Vec<BulkItem>>("/api/bulk", &body).await;
                let _ = self.geo.try_set(found.unwrap_or_default());
            }
        });
    }

    fn run_resolvers(self, domain: String) {
        self.resolvers_busy.set(true);
        leptos::task::spawn_local(async move {
            let path = format!("/api/resolvers/{}", js_sys::encode_uri_component(&domain));
            let Some(got) = self.fetch::<Vec<ResolverRow>>(path).await else {
                return;
            };
            let _ = self.resolvers.try_set(Some(got));
            let _ = self.resolvers_busy.try_set(false);
        });
    }

    /// Runs every check for the target; ignored while one runs. `censorship`: also the
    /// censorship check (only when its tool is open: it contacts third parties).
    pub fn run(self, via: &'static str, censorship: bool) {
        if self.busy() {
            return;
        }
        let domain = match shared::validate::parse_domain(&self.target()) {
            Ok(d) => d,
            Err(e) => return self.refuse(e.to_string()),
        };
        let same = self
            .report
            .with_untracked(|r| matches!(r, Some(Ok(r)) if r.domain == domain));
        if !same {
            self.report.set(None);
            self.resolvers.set(None);
            self.geo.set(Vec::new());
            self.censor.forget();
        }
        self.run_records(domain.clone(), via);
        self.run_resolvers(domain.clone());
        if censorship {
            self.censor.run(self, domain);
        }
    }

    fn checked_text(self) -> String {
        match self.checked_at.get() {
            None if self.records_busy.get() => "Checking…".into(),
            None => "Not run".into(),
            Some(at) => {
                let mins = ((self.now.get() - at) / 60_000.0).floor();
                if mins < 1.0 {
                    "Just now".into()
                } else {
                    format!("{mins:.0} min ago")
                }
            }
        }
    }
}

fn dnssec_pill(state: DnsState) -> impl IntoView {
    let pill = move || {
        if state.records_busy.get() {
            return ("DNSSEC: CHECKING…", "dn-sec");
        }
        state.report.with(|r| match r {
            Some(Ok(r)) if r.dnssec == Some(true) => ("[✓] DNSSEC VALID", "dn-sec ok"),
            Some(Ok(r)) if r.dnssec == Some(false) => ("DNSSEC: UNSIGNED", "dn-sec"),
            _ => ("DNSSEC: NOT AVAILABLE", "dn-sec"),
        })
    };
    view! { <span class=move || pill().1>{move || pill().0}</span> }
}

fn bar(
    state: DnsState,
    via: Signal<(&'static str, &'static str)>,
    tool: Signal<String>,
) -> impl IntoView {
    let types = ["A", "AAAA", "CNAME", "MX", "TXT", "NS"];
    let run = move || state.run(via.get_untracked().0, tool.get_untracked() == CENSORSHIP);
    view! {
        <div class="dn-bar-line">
            <span class="dn-pair">"Target:"
                <input class="dn-target" prop:value=move || state.domain.get()
                    on:input=move |e| state.domain.set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { run() } />
            </span>
            <span class="dn-vsep"></span>
            <span class="dn-pair wrap">"Querying:"
                {types.map(|t| view! { <span class="dn-chip">{t}</span> }).to_vec()}
            </span>
            {dnssec_pill(state)}
            <span class="dn-right">
                <span class="dn-nowrap">"Server: "<b>{move || via.get().1}</b></span>
                <span class="dn-vsep"></span>
                <span class="dn-nowrap">"Last Checked: "<b>{move || state.checked_text()}</b></span>
            </span>
        </div>
    }
}

#[component]
pub fn DnsPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let state = DnsState::new();
    let via = chosen_resolver();
    on_cleanup(move || state.close());
    state.tick_clock();
    // Opening either tool runs the server checks once; a search hands over its domain.
    Effect::new(move |_| {
        let t = tool.get();
        let pending = pending_for(&t);
        if let Some(d) = &pending {
            state.domain.set(d.clone());
        }
        let first = state.report.with_untracked(Option::is_none) && !state.busy();
        let censor = t == CENSORSHIP;
        if pending.is_some() || first {
            state.run(via.get_untracked().0, censor);
        } else if censor && state.censor.idle() {
            state.censor.run(state, state.target());
        }
    });
    let active = move |t: &'static str| Signal::derive(move || tool.get() == t);
    view! {
        <div class="dn-page" data-screen="dns">
            <div class="dn-intro">
                <h1 class="dn-title">"DNS RESOLUTION & CENSORSHIP CHECK"</h1>
                <span class="dn-crumb">"Advanced Tools "<span class="dn-dim">"/"</span>" "<span class="dn-here">"DNS & Censorship Inspector"</span></span>
            </div>
            {bar(state, via, tool)}
            <div class="dn-grid">
                {records::card(state, active(DNS))}
                {resolvers::card(state)}
            </div>
            {censor::card(state, active(CENSORSHIP))}
        </div>
    }
}
