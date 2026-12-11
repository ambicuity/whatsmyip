// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Email Header Analyzer: pasted headers are read by `shared::mailhdr` in this browser and
//! never sent anywhere. Everything taken from the paste is shown as text, never as HTML. The
//! only request is "Look up" on the originating address (`/api/ip/{ip}`), on click. Built
//! from the Research card, the Bulk Lookup text box, the calculator's tiles and table.

use super::query::Query;
use crate::components::icon::Icon;
use crate::net::get_json;
use crate::pages::values::NA;
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::format::mark_if_approximate;
use shared::mailhdr::{MailError, MailHop, MailTrace, format_utc, parse};
use std::net::IpAddr;

pub use shared::catalogue::EMAIL_HEADERS;

const STAYS: &str = "Your headers stay in this browser.";
const EMPTY: &str = "Paste the full header of a message, then press Analyze.";
/// The hop table's six columns.
const COLUMNS: &str = ".3fr 1.4fr 1.4fr .8fr 1.1fr .6fr";

fn or_na(v: Option<&str>) -> String {
    v.map_or_else(|| NA.to_string(), str::to_string)
}

/// Seconds as the table shows them.
pub fn delay_text(s: Option<i64>) -> String {
    match s {
        None => NA.to_string(),
        Some(s) if s < 0 => "clock skew".to_string(),
        Some(s) if s < 60 => format!("{s} s"),
        Some(s) if s < 3600 => format!("{} min {} s", s / 60, s % 60),
        Some(s) => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// The newest hop's time minus the oldest hop's; not available when either is unknown,
/// when there is only one hop, or when the result is negative (the clocks disagree).
fn total_delay(t: &MailTrace) -> String {
    let (Some(oldest), Some(newest)) = (t.hops.first(), t.hops.last()) else {
        return NA.to_string();
    };
    match (t.hops.len() > 1, oldest.time, newest.time) {
        (true, Some(a), Some(b)) if b >= a => delay_text(Some(b - a)),
        _ => NA.to_string(),
    }
}

/// The five summary tiles: `(label, value)`.
pub fn summary_tiles(t: &MailTrace) -> [(&'static str, String); 5] {
    [
        ("Hops", t.hops.len().to_string()),
        ("Total delay", total_delay(t)),
        ("SPF", or_na(t.auth.spf.as_deref())),
        ("DKIM", or_na(t.auth.dkim.as_deref())),
        ("DMARC", or_na(t.auth.dmarc.as_deref())),
    ]
}

/// Whether a `from` name is just the address itself (`[10.0.0.5]`, `[IPv6:…]`).
fn names_address(from: &str, ip: IpAddr) -> bool {
    let inner = from.trim_start_matches('[').trim_end_matches(']');
    let inner = match inner.get(..5) {
        Some(p) if p.eq_ignore_ascii_case("ipv6:") => inner.get(5..).unwrap_or_default(),
        _ => inner,
    };
    inner.parse::<IpAddr>() == Ok(ip)
}

/// One table row: #, From, By, Protocol, Time UTC, Delay.
pub fn hop_cells(n: usize, h: &MailHop) -> [String; 6] {
    let from = match (&h.from, h.ip) {
        (Some(f), Some(ip)) if names_address(f, ip) => f.clone(),
        (Some(f), Some(ip)) => format!("{f} [{ip}]"),
        (Some(f), None) => f.clone(),
        (None, Some(ip)) => format!("[{ip}]"),
        (None, None) => NA.to_string(),
    };
    [
        n.to_string(),
        from,
        or_na(h.by.as_deref()),
        or_na(h.with.as_deref()),
        h.time.map_or_else(|| NA.to_string(), format_utc),
        delay_text(h.delay_s),
    ]
}

/// The looked-up network, as one line.
pub fn place(i: &IpInfo) -> String {
    let parts: Vec<String> = [i.asn.clone(), i.city.clone(), i.country.clone()]
        .into_iter()
        .flatten()
        .collect();
    if parts.is_empty() {
        NA.to_string()
    } else {
        mark_if_approximate(parts.join(" · "), i)
    }
}

#[derive(Clone, Copy)]
struct MailState {
    input: RwSignal<String>,
    outcome: RwSignal<Option<Result<MailTrace, MailError>>>,
    lookup: RwSignal<Query<IpInfo>>,
}

impl MailState {
    fn new() -> Self {
        Self {
            input: RwSignal::new(String::new()),
            outcome: RwSignal::new(None),
            lookup: RwSignal::new(Query::Idle),
        }
    }

    /// Parses here; nothing is sent.
    fn analyze(self) {
        let got = self.input.with_untracked(|t| parse(t));
        self.lookup.set(Query::Idle);
        self.outcome.set(Some(got));
    }

    /// Asks our API about the originating address, on click only.
    fn look_up(self, ip: IpAddr) {
        if self.lookup.with_untracked(Query::is_busy) {
            return;
        }
        self.lookup.set(Query::Busy);
        leptos::task::spawn_local(async move {
            let got = get_json::<IpInfo>(&format!("/api/ip/{ip}")).await;
            let q = match got {
                Ok(i) => Query::Done(i),
                Err(e) => Query::from_error(&e),
            };
            let _ = self.lookup.try_set(q);
        });
    }
}

fn hop_row(n: usize, h: &MailHop) -> impl IntoView + use<> {
    let cells = hop_cells(n, h)
        .into_iter()
        .map(|c| view! { <span style:overflow-wrap="anywhere">{c}</span> })
        .collect_view();
    view! { <div class="cb-tr" style:grid-template-columns=COLUMNS>{cells}</div> }
}

fn hop_table(hops: &[MailHop]) -> impl IntoView + use<> {
    let rows = hops
        .iter()
        .enumerate()
        .map(|(i, h)| hop_row(i + 1, h))
        .collect_view();
    view! {
        <div class="cb-table" data-part="mail-hops">
            <div class="cb-table-inner">
                <div class="cb-th" style:grid-template-columns=COLUMNS>
                    <span>"#"</span><span>"From"</span><span>"By"</span><span>"Protocol"</span><span>"Time UTC"</span><span>"Delay"</span>
                </div>
                {rows}
            </div>
        </div>
    }
}

fn lookup_text(q: &Query<IpInfo>) -> Option<(String, bool)> {
    match q {
        Query::Idle => None,
        Query::Busy => Some(("Looking up…".into(), false)),
        Query::Done(i) => Some((place(i), false)),
        Query::Failed { message, .. } => Some((message.clone(), true)),
    }
}

/// What the address is, not a claim about who sent the message.
const ORIGIN_LABEL: &str = "First public address in the oldest Received line";
const ORIGIN_CAVEAT: &str = "The sender's servers write this line; it can be forged.";

fn origin(state: MailState, ip: Option<IpAddr>) -> impl IntoView {
    let Some(ip) = ip else {
        return view! { <span class="rs-k">{ORIGIN_LABEL}": "<span class="rs-v">{NA}</span></span> }
            .into_any();
    };
    let found = move || {
        state.lookup.with(lookup_text).map(|(t, bad)| {
            view! { <span class="rs-note" data-part="mail-lookup" style:color=bad.then_some("var(--red)")>{t}</span> }
        })
    };
    view! {
        <div class="rs-pair" style:align-items="center">
            <span class="rs-k">{ORIGIN_LABEL}": "<span class="rs-v mt-ip">{ip.to_string()}</span></span>
            <button class="mt-chip" data-action="mail-lookup" on:click=move |_| state.look_up(ip)><Icon id="i-search" size=14 />"Look up"</button>
            {found}
        </div>
        <span class="rs-note">{ORIGIN_CAVEAT}</span>
    }
    .into_any()
}

fn trace_view(state: MailState, t: MailTrace) -> impl IntoView {
    let tiles = summary_tiles(&t)
        .into_iter()
        .map(|(k, v)| view! { <div class="cb-tile"><span class="cb-tile-k">{k}</span><span class="cb-tile-v">{v}</span></div> })
        .collect_view();
    let item = |k: &'static str, v: Option<String>| view! { <span class="rs-k">{k}<span class="rs-v" style:overflow-wrap="anywhere">{or_na(v.as_deref())}</span></span> };
    view! {
        <div class="rs-bar"><span class="rs-bar-title">"Message path · oldest hop first"</span></div>
        <div class="rs-mac-body" data-part="mail-result">
            <div class="cb-tiles">{tiles}</div>
            <div class="rs-mac-grid">
                {item("From: ", t.from.clone())}
                {item("To: ", t.to.clone())}
                {item("Subject: ", t.subject.clone())}
                {item("Date: ", t.date.clone())}
                {item("Message-ID: ", t.message_id.clone())}
            </div>
            {origin(state, t.origin_ip)}
            {hop_table(&t.hops)}
        </div>
    }
}

fn body(state: MailState) -> impl IntoView {
    move || {
        match state.outcome.get() {
        Some(Ok(t)) => trace_view(state, t).into_any(),
        Some(Err(e)) => view! {
            <div class="rs-bar"><span class="rs-bar-title">"Message path"</span></div>
            <div class="rs-mac-body"><span class="rs-note" style:color="var(--red)">{e.to_string()}</span></div>
        }
        .into_any(),
        None => view! {
            <div class="rs-bar"><span class="rs-bar-title">"Message path"</span></div>
            <div class="rs-mac-body"><span class="rs-note">{EMPTY}</span></div>
        }
        .into_any(),
    }
    }
}

fn intro() -> impl IntoView {
    view! {
        <div class="rs-intro">
            <span class="rs-crumb">"Utilities & Research "<span class="rs-sep">"/"</span>" "<span class="rs-here">{EMAIL_HEADERS}</span></span>
            <h1 class="rs-title">"EMAIL HEADER ANALYZER"</h1>
            <p class="rs-lead">"The path a message took, the delay at each hop and its SPF, DKIM and DMARC results, read from its header."</p>
        </div>
    }
}

#[component]
pub fn MailPage() -> impl IntoView {
    let state = MailState::new();
    view! {
        <div class="rs" data-screen="mail">
            {intro()}
            <div class="rs-card active" data-part="mail">
                <div class="rs-query">
                    <span class="rs-head"><Icon id="i-file" size=16 />"PASTE EMAIL HEADERS"</span>
                    <textarea class="cb-batch" rows="9" aria-label="Email headers" spellcheck="false"
                        prop:value=move || state.input.get()
                        on:input=move |e| state.input.set(event_target_value(&e))></textarea>
                    <div class="rs-pair" style:align-items="center">
                        <button class="rs-btn" data-action="analyze" on:click=move |_| state.analyze()><Icon id="i-search" size=15 />"ANALYZE"</button>
                        <span class="rs-note">{STAYS}</span>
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

    #[test]
    fn delays_read_in_seconds_minutes_or_hours() {
        assert_eq!(delay_text(None), NA);
        assert_eq!(delay_text(Some(0)), "0 s");
        assert_eq!(delay_text(Some(75)), "1 min 15 s");
        assert_eq!(delay_text(Some(7_260)), "2 h 1 min");
        assert_eq!(delay_text(Some(-2)), "clock skew");
    }

    fn hop_at(time: Option<i64>) -> MailHop {
        MailHop {
            time,
            ..MailHop::default()
        }
    }

    #[test]
    fn total_delay_is_newest_minus_oldest_hop_time() {
        let t = |times: &[Option<i64>]| MailTrace {
            hops: times.iter().copied().map(hop_at).collect(),
            ..MailTrace::default()
        };
        assert_eq!(summary_tiles(&t(&[Some(0), Some(3), Some(7)]))[1].1, "7 s");
        // A middle hop's clock 2 s behind changes nothing at the ends.
        assert_eq!(
            summary_tiles(&t(&[Some(0), Some(3), Some(1), Some(5)]))[1].1,
            "5 s"
        );
        assert_eq!(
            summary_tiles(&t(&[Some(0), None, Some(7)]))[1].1,
            "7 s",
            "a middle hop without a time"
        );
        assert_eq!(
            summary_tiles(&t(&[None, Some(3)]))[1].1,
            NA,
            "oldest unknown"
        );
        assert_eq!(
            summary_tiles(&t(&[Some(3), None]))[1].1,
            NA,
            "newest unknown"
        );
        assert_eq!(summary_tiles(&t(&[Some(9), Some(2)]))[1].1, NA, "negative");
        assert_eq!(
            summary_tiles(&t(&[Some(3)]))[1].1,
            NA,
            "one hop has no delay"
        );
    }

    #[test]
    fn from_cell_shows_an_address_once() {
        let h = |from: &str, ip: &str| MailHop {
            from: Some(from.into()),
            ip: ip.parse().ok(),
            ..MailHop::default()
        };
        assert_eq!(hop_cells(1, &h("[10.0.0.5]", "10.0.0.5"))[1], "[10.0.0.5]");
        assert_eq!(
            hop_cells(1, &h("[IPv6:2a01:4f8::2]", "2a01:4f8::2"))[1],
            "[IPv6:2a01:4f8::2]"
        );
        assert_eq!(
            hop_cells(1, &h("laptop.local", "10.0.0.5"))[1],
            "laptop.local [10.0.0.5]"
        );
    }

    #[test]
    fn tiles_and_cells_say_not_available_for_what_is_missing() {
        let hop = MailHop {
            by: Some("mx.example".into()),
            ip: Some("81.2.69.142".parse().unwrap()),
            time: Some(0),
            delay_s: Some(3),
            ..MailHop::default()
        };
        let t = MailTrace {
            hops: vec![hop_at(Some(-3)), hop.clone()],
            ..MailTrace::default()
        };
        let tiles = summary_tiles(&t);
        assert_eq!(tiles[0].1, "2");
        assert_eq!(tiles[1].1, "3 s");
        assert!(tiles[2..].iter().all(|(_, v)| v == NA));
        assert_eq!(
            hop_cells(2, &hop),
            [
                "2",
                "[81.2.69.142]",
                "mx.example",
                NA,
                "1970-01-01 00:00:00",
                "3 s"
            ]
        );
        assert_eq!(summary_tiles(&MailTrace::default())[1].1, NA);
        assert_eq!(place(&IpInfo::new("81.2.69.142".into())), NA);
    }
}
