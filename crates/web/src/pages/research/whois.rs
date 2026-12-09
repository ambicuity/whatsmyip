// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whois & RDAP card. Nothing is sent until the visitor queries (RDAP is a third party).

use super::query::{Query, Timings, timed};
use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::values::Latest;
use crate::pages::values::NA;
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::Whois;
use shared::validate::parse_domain;

const EMPTY: &str = "Enter a domain and query its registry record.";
const BAD_DOMAIN: &str = "Enter a domain such as example.com.";

#[derive(Clone, Copy)]
pub struct WhoisState {
    pub input: RwSignal<String>,
    pub query: RwSignal<Query<Whois>>,
    pub excerpt_open: RwSignal<bool>,
    timings: Option<Timings>,
    latest: Latest,
}

impl Default for WhoisState {
    fn default() -> Self {
        Self {
            input: RwSignal::new(String::new()),
            query: RwSignal::new(Query::Idle),
            excerpt_open: RwSignal::new(true),
            timings: use_context::<Timings>(),
            latest: Latest::new(),
        }
    }
}

impl WhoisState {
    pub fn apply(&self, input: String) {
        self.input.set(input);
        self.run();
    }

    pub fn run(&self) {
        let id = self.latest.next();
        let Ok(domain) = parse_domain(&self.input.get_untracked()) else {
            self.query.set(Query::invalid(BAD_DOMAIN));
            return;
        };
        let s = *self;
        s.query.set(Query::Busy);
        spawn_local(async move {
            let got = timed::<Whois>(&format!("/api/whois/{domain}"), s.timings).await;
            if !s.latest.is(id) {
                return;
            }
            s.query.set(match got {
                Ok(w) => Query::Done(w),
                Err(e) => Query::from_error(&e),
            });
        });
    }
}

/// Display strings for one record; anything the registry did not give reads "not available".
pub struct WhoisView {
    pub status: String,
    pub registrar: String,
    pub registered: String,
    pub expires: String,
    pub nameservers: String,
    pub registrant: String,
    pub dnssec: String,
    pub excerpt: String,
}

fn or_na(v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| NA.to_string())
}

fn joined(v: &[String], sep: &str) -> String {
    if v.is_empty() {
        NA.to_string()
    } else {
        v.join(sep)
    }
}

/// WHOIS-style lines built only from the record's own fields.
pub fn excerpt(w: &Whois) -> String {
    let mut lines = vec![format!("Domain Name: {}", w.domain.to_uppercase())];
    let mut add = |k: &str, v: &Option<String>| {
        if let Some(v) = v {
            lines.push(format!("{k}: {v}"));
        }
    };
    add("Registrar", &w.registrar);
    add("Creation Date", &w.created);
    add("Updated Date", &w.updated);
    add("Registry Expiry Date", &w.expires);
    lines.extend(w.status.iter().map(|s| format!("Domain Status: {s}")));
    lines.extend(w.nameservers.iter().map(|n| format!("Name Server: {n}")));
    if let Some(signed) = w.dnssec {
        lines.push(format!(
            "DNSSEC: {}",
            if signed {
                "signedDelegation"
            } else {
                "unsigned"
            }
        ));
    }
    lines.join("\n")
}

pub fn whois_view(w: &Whois) -> WhoisView {
    WhoisView {
        status: joined(&w.status, " / "),
        registrar: or_na(&w.registrar),
        registered: or_na(&w.created),
        expires: or_na(&w.expires),
        nameservers: joined(&w.nameservers, ", "),
        registrant: or_na(&w.registrant),
        dnssec: w
            .dnssec
            .map_or(NA, |s| if s { "Signed" } else { "Unsigned" })
            .to_string(),
        excerpt: excerpt(w),
    }
}

fn kv(k: &'static str, v: String, fixed: bool) -> impl IntoView {
    view! { <span class="rs-kv"><span class="rs-k w104" style:flex-shrink=if fixed { "0" } else { "1" }>{k}</span><span class="rs-v">{v}</span></span> }
}

fn record(w: Whois, open: RwSignal<bool>) -> impl IntoView {
    let v = whois_view(&w);
    view! {
        <div class="rs-pair">{kv("Domain:", w.domain.clone(), false)}<span class="rs-kv"><span class="rs-k">"Status:"</span><span class="rs-v">{v.status}</span></span></div>
        {kv("Registrar:", v.registrar, true)}
        <div class="rs-pair">{kv("Registered:", v.registered, false)}<span class="rs-kv"><span class="rs-k">"Expires:"</span><span class="rs-v">{v.expires}</span></span></div>
        {kv("Nameservers:", v.nameservers, true)}
        {kv("Registrant:", v.registrant, true)}
        {kv("DNSSEC:", v.dnssec, true)}
        <div class="rs-excerpt">
            <button class="rs-excerpt-toggle" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                "WHOIS excerpt"
                <span style="display:flex;transition:transform .15s" style:transform=move || if open.get() { "rotate(180deg)" } else { "none" }><Icon id="i-chev" size=14 /></span>
            </button>
            {move || open.get().then(|| view! { <div class="rs-excerpt-text">{v.excerpt.clone()}</div> })}
        </div>
    }
}

fn badge(q: &Query<Whois>) -> Option<(String, &'static str)> {
    match q {
        Query::Done(_) => Some(("200 OK · VERIFIED".into(), "green")),
        Query::Failed {
            status: Some(s), ..
        } => Some((format!("{s} · FAILED"), "red")),
        Query::Failed { status: None, .. } => Some(("FAILED".into(), "red")),
        _ => None,
    }
}

fn body(state: WhoisState) -> impl IntoView {
    move || {
        match state.query.get() {
        Query::Idle => view! { <span class="rs-note">{EMPTY}</span> }.into_any(),
        Query::Busy => view! { <span class="rs-note">"Querying the registry…"</span> }.into_any(),
        Query::Done(w) => record(w, state.excerpt_open).into_any(),
        Query::Failed { message, .. } => view! {
            <span class="rs-note" role="alert">{message}
                <button class="rs-retry" data-action="retry" on:click=move |_| state.run()>"Retry"</button>
            </span>
        }
        .into_any(),
    }
    }
}

fn bar(state: WhoisState) -> impl IntoView {
    let title = move || match state.query.get() {
        Query::Done(w) => format!("RDAP Registry Record · {}", w.domain),
        _ => "RDAP Registry Record".to_string(),
    };
    view! {
        <div class="rs-bar">
            <span class="rs-bar-title">{title}</span>
            {move || state.query.with(badge).map(|(text, tone)| view! { <span class=format!("rs-badge {tone}")>{text}</span> })}
        </div>
    }
}

#[component]
pub fn WhoisCard(state: WhoisState, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    fit::refit_on(move || state.query.track());
    let busy = move || state.query.with(Query::is_busy);
    view! {
        <div class="rs-card" class:active=active data-part="whois">
            <div class="rs-query">
                <span class="rs-head"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><path d="M12 16v-4"></path><path d="M12 8h.01"></path></svg>"WHOIS & RDAP REGISTRY SEARCH PANEL"</span>
                <div class="rs-form">
                    <input class="rs-input" aria-label="Domain" prop:value=move || state.input.get() on:input=move |e| state.input.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                    <button class="rs-btn" data-action="query" on:click=move |_| state.run()><Icon id="i-search" size=15 />{move || if busy() { "QUERYING…" } else { "QUERY WHOIS" }}</button>
                </div>
            </div>
            {bar(state)}
            <div class="rs-body" class:busy=busy>{body(state)}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_fills_unknowns_with_na() {
        let v = whois_view(&Whois::new("a.example".into()));
        assert_eq!(
            (v.status.as_str(), v.registrar.as_str(), v.dnssec.as_str()),
            (NA, NA, NA)
        );
        assert_eq!(v.excerpt, "Domain Name: A.EXAMPLE");
    }

    #[test]
    fn excerpt_lists_only_real_fields() {
        let w = Whois {
            registrar: Some("R".into()),
            nameservers: vec!["ns1.a.example".into()],
            dnssec: Some(false),
            ..Whois::new("a.example".into())
        };
        assert_eq!(
            excerpt(&w),
            "Domain Name: A.EXAMPLE\nRegistrar: R\nName Server: ns1.a.example\nDNSSEC: unsigned"
        );
    }
}
