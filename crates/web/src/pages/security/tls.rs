// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! SSL / TLS Checker: our server's handshake with a host (`/api/tls`) on "Run" or Enter,
//! never on open. Built from the Research card, the calculator's table and the MTR pills.
//! Certificate text comes from the remote server: it is only ever set as text.

use crate::components::icon::Icon;
use crate::net::get_json_cancellable;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::{TlsCert, TlsReport};
use shared::ports::TLS_PORTS;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use shared::catalogue::TLS_CHECK;

/// Longer than the server's 8 s limit, so its own timeout message arrives first.
const DEADLINE: Duration = Duration::from_secs(12);
/// Days left at or under which a valid certificate is shown as a warning (spec D3).
const SOON_DAYS: i64 = 14;
const DEFAULT_HOST: &str = "riteshrana.engineer";
const EMPTY: &str = "Enter a host name and run the check.";
/// The chain table's four columns.
const COLUMNS: &str = "1.4fr 1.4fr .7fr .7fr";

fn days(n: i64) -> String {
    if n == 1 {
        "1 day".into()
    } else {
        format!("{n} days")
    }
}

/// Verdict when the leaf certificate could not be read.
pub const UNREADABLE: &str = "not available: the certificate could not be read";

/// The verdict line and its badge colour class (spec D3 wording). An unreadable leaf has no
/// day count and is never called a mismatch.
pub fn verdict(r: &TlsReport) -> (String, &'static str) {
    let Some(left) = r.days_left else {
        return (UNREADABLE.into(), "");
    };
    if left < 0 {
        return (format!("EXPIRED {} ago", days(-left)), "red");
    }
    if !r.name_matches {
        return ("NAME MISMATCH".into(), "red");
    }
    if !r.trusted {
        let why = r.trust_error.as_deref().unwrap_or(NA);
        return (format!("NOT TRUSTED: {why}"), "red");
    }
    if left <= SOON_DAYS {
        return (format!("EXPIRES SOON · {}", days(left)), "amber");
    }
    (format!("VALID · {} left", days(left)), "green")
}

/// Lower-case key for the per-check results.
fn key(host: &str, port: u16) -> String {
    format!("{}:{port}", host.trim().to_ascii_lowercase())
}

#[derive(Clone, Copy)]
struct TlsState {
    input: RwSignal<String>,
    port: RwSignal<u16>,
    running: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    reports: RwSignal<HashMap<String, TlsReport>>,
    alive: StoredValue<Arc<AtomicBool>>,
    request: StoredValue<Option<web_sys::AbortController>, LocalStorage>,
}

impl TlsState {
    fn new() -> Self {
        Self {
            input: RwSignal::new(DEFAULT_HOST.into()),
            port: RwSignal::new(TLS_PORTS[0]),
            running: RwSignal::new(false),
            error: RwSignal::new(None),
            reports: RwSignal::new(HashMap::new()),
            alive: StoredValue::new(Arc::new(AtomicBool::new(true))),
            request: StoredValue::new_local(None),
        }
    }

    fn host(self) -> String {
        let t = self.input.get_untracked();
        let t = t.trim();
        if t.is_empty() {
            DEFAULT_HOST.into()
        } else {
            t.to_string()
        }
    }

    /// The kept result for the host and port chosen.
    fn shown(self) -> Option<TlsReport> {
        let k = key(&self.input.get(), self.port.get());
        self.reports.with(|m| m.get(&k).cloned())
    }

    fn close(self) {
        self.alive.get_value().store(false, Ordering::Relaxed);
        self.request
            .with_value(|r| r.as_ref().map(web_sys::AbortController::abort));
    }

    /// Starts a check; ignored while one runs.
    fn run(self) {
        if self.running.get_untracked() {
            return;
        }
        let Ok(controller) = web_sys::AbortController::new() else {
            self.error.set(Some(NA.into()));
            return;
        };
        let (host, port) = (self.host(), self.port.get_untracked());
        self.running.set(true);
        self.error.set(None);
        self.request.set_value(Some(controller.clone()));
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            let path = format!(
                "/api/tls/{}?port={port}",
                js_sys::encode_uri_component(&host)
            );
            let got = get_json_cancellable::<TlsReport>(&path, DEADLINE, &controller).await;
            if !alive.load(Ordering::Relaxed) {
                return;
            }
            match got {
                Ok(r) => {
                    let _ = self.reports.try_update(|m| m.insert(key(&host, port), r));
                }
                Err(e) => {
                    let _ = self.error.try_set(Some(e.user_text()));
                }
            }
            let _ = self.running.try_set(false);
        });
    }
}

fn chain_row(c: TlsCert) -> impl IntoView {
    view! {
        <div class="cb-tr" style:grid-template-columns=COLUMNS>
            <span class="cb-wrap">{c.subject}</span>
            <span class="cb-wrap">{c.issuer}</span>
            <span>{c.not_before}</span>
            <span>{c.not_after}</span>
        </div>
    }
}

fn chain_table(chain: Vec<TlsCert>) -> impl IntoView {
    view! {
        <div class="cb-table" data-part="chain">
            <div class="cb-table-inner">
                <div class="cb-th" style:grid-template-columns=COLUMNS>
                    <span>"Subject"</span><span>"Issuer"</span><span>"Valid from"</span><span>"Valid to"</span>
                </div>
                {chain.into_iter().map(chain_row).collect_view()}
            </div>
        </div>
    }
}

fn pills(r: &TlsReport) -> impl IntoView + use<> {
    let alpn = r.alpn.clone().unwrap_or_else(|| NA.to_string());
    [r.protocol.clone(), r.cipher.clone(), format!("ALPN {alpn}")]
        .into_iter()
        .map(|p| view! { <span class="mt-pill">{p}</span> })
        .collect_view()
}

fn result_view(r: TlsReport) -> impl IntoView {
    let (word, tone) = verdict(&r);
    let sans = r
        .chain
        .first()
        .map(|leaf| leaf.sans.join(", "))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| NA.to_string());
    let title = format!("TLS from our server · {}:{} ", r.host, r.port);
    view! {
        <div class="rs-bar">
            <span class="rs-bar-title">{title}"["<span class="mt-ip">{r.ip.clone()}</span>"]"</span>
            <span class=format!("rs-badge {tone}") data-part="verdict">{word}</span>
        </div>
        <div class="rs-mac-body">
            <div class="rs-pair">{pills(&r)}</div>
            <div class="rs-kv" data-part="sans"><span class="rs-k">"Names (leaf)"</span><span class="rs-v cb-wrap">{sans}</span></div>
            {chain_table(r.chain)}
        </div>
    }
}

fn body(state: TlsState) -> impl IntoView {
    move || {
        let note = match (state.running.get(), state.error.get()) {
            (true, _) => Some(
                view! { <span class="rs-note">"Connecting from our server…"</span> }.into_any(),
            ),
            (false, Some(e)) => {
                Some(view! { <span class="rs-note" style:color="var(--red)">{e}</span> }.into_any())
            }
            (false, None) => None,
        };
        match state.shown() {
            Some(r) => view! { {result_view(r)}{note.map(|n| view! { <div class="rs-mac-body">{n}</div> })} }.into_any(),
            None => view! {
                <div class="rs-bar"><span class="rs-bar-title">"TLS from our server"</span></div>
                <div class="rs-mac-body">{note.unwrap_or_else(|| view! { <span class="rs-note">{EMPTY}</span> }.into_any())}</div>
            }
            .into_any(),
        }
    }
}

fn intro() -> impl IntoView {
    view! {
        <div class="rs-intro">
            <span class="rs-crumb">"Security & Audit "<span class="rs-sep">"/"</span>" "<span class="rs-here">{TLS_CHECK}</span></span>
            <h1 class="rs-title">"SSL / TLS CHECKER"</h1>
            <p class="rs-lead">"Our server connects to a host's TLS port and describes the certificate chain, protocol and cipher."</p>
        </div>
    }
}

fn port_select(state: TlsState) -> impl IntoView {
    let options = TLS_PORTS
        .iter()
        .map(|p| view! { <option value=p.to_string()>{p.to_string()}</option> })
        .collect_view();
    view! {
        <div class="cb-select-wrap" style:flex="0 0 110px">
            <select class="cb-select" aria-label="Port" prop:value=move || state.port.get().to_string()
                on:change=move |e| {
                    if let Ok(p) = event_target_value(&e).parse::<u16>() {
                        state.port.set(p);
                    }
                }>
                {options}
            </select>
            <svg class="cb-chev" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"></path></svg>
        </div>
    }
}

#[component]
pub fn TlsPage() -> impl IntoView {
    let state = TlsState::new();
    on_cleanup(move || state.close());
    view! {
        <div class="rs" data-screen="tls">
            {intro()}
            <div class="rs-card active" data-part="tls">
                <div class="rs-query">
                    <span class="rs-head"><Icon id="icon-shield" size=16 />"CHECK A CERTIFICATE"</span>
                    <div class="rs-form">
                        <input class="rs-input" aria-label="Host name" prop:value=move || state.input.get()
                            on:input=move |e| state.input.set(event_target_value(&e))
                            on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                        {port_select(state)}
                        <button class="rs-btn" data-action="tls" on:click=move |_| state.run()>
                            <Icon id="i-refresh" size=15 />{move || if state.running.get() { "CHECKING…" } else { "RUN CHECK" }}
                        </button>
                    </div>
                </div>
                {body(state)}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(trusted: bool, matches: bool, days_left: i64) -> TlsReport {
        TlsReport {
            trusted,
            name_matches: matches,
            days_left: Some(days_left),
            trust_error: (!trusted).then(|| "issuer is not trusted".into()),
            ..TlsReport::default()
        }
    }

    #[test]
    fn verdicts_follow_the_spec_wording() {
        assert_eq!(verdict(&r(true, true, 80)).0, "VALID · 80 days left");
        assert_eq!(verdict(&r(true, true, 15)).1, "green");
        assert_eq!(
            verdict(&r(true, true, 14)),
            ("EXPIRES SOON · 14 days".into(), "amber")
        );
        assert_eq!(verdict(&r(true, true, 1)).0, "EXPIRES SOON · 1 day");
        assert_eq!(verdict(&r(false, true, -1)).0, "EXPIRED 1 day ago");
        assert_eq!(verdict(&r(false, false, 30)).0, "NAME MISMATCH");
        assert_eq!(
            verdict(&r(false, true, 30)),
            ("NOT TRUSTED: issuer is not trusted".into(), "red")
        );
        assert_eq!(key(" Site.Example ", 993), "site.example:993");
    }

    #[test]
    fn an_unreadable_certificate_is_never_a_mismatch_or_a_day_count() {
        for trusted in [true, false] {
            let unread = TlsReport {
                days_left: None,
                ..r(trusted, false, 0)
            };
            assert_eq!(
                verdict(&unread),
                (
                    "not available: the certificate could not be read".into(),
                    ""
                )
            );
        }
    }
}
