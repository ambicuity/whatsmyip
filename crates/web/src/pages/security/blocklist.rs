// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! IP Blocklist Check: DNS blocklist lookups made by our server for the visitor's address.
//! Runs only when this tool is opened or "Re-check" is pressed; lists that did not answer
//! their test entry are left out of every count. Network-wide lists (whole providers or
//! countries) are shown under their own heading and never change the verdict.

use crate::components::icon::Icon;
use crate::net::get_json_cancellable;
use crate::pages::values::NA;
use crate::visitor::ResultsCtx;
use leptos::prelude::*;
use shared::api::{BlocklistReport, ListResult};
use std::time::Duration;

/// Longer than the server's own 10 s limit, so its message arrives first.
const DEADLINE: Duration = Duration::from_secs(15);

#[derive(Clone, Copy)]
pub struct BlocklistState {
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    report: RwSignal<Option<BlocklistReport>>,
    request: StoredValue<Option<web_sys::AbortController>, LocalStorage>,
}

impl BlocklistState {
    pub fn new(results: ResultsCtx) -> Self {
        Self {
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            report: results.blocklist,
            request: StoredValue::new_local(None),
        }
    }

    /// Not run in this visit and nothing running.
    pub fn idle(self) -> bool {
        !self.busy.get_untracked() && self.report.with_untracked(Option::is_none)
    }

    pub fn close(self) {
        self.request
            .with_value(|r| r.as_ref().map(web_sys::AbortController::abort));
    }

    /// Checks `ip`; ignored while a check runs.
    pub fn run(self, ip: String) {
        if self.busy.get_untracked() {
            return;
        }
        let Ok(controller) = web_sys::AbortController::new() else {
            self.error.set(Some(NA.into()));
            return;
        };
        self.busy.set(true);
        self.error.set(None);
        // A failed re-check must not leave the last result on screen as if current.
        self.report.set(None);
        self.request.set_value(Some(controller.clone()));
        leptos::task::spawn_local(async move {
            let path = format!("/api/blocklist/{}", js_sys::encode_uri_component(&ip));
            let got = get_json_cancellable::<BlocklistReport>(&path, DEADLINE, &controller).await;
            match got {
                Ok(r) => {
                    let _ = self.report.try_set(Some(r));
                }
                Err(e) => {
                    let _ = self.error.try_set(Some(e.user_text()));
                }
            }
            let _ = self.busy.try_set(false);
        });
    }

    /// "Blocklist Status" in the summary bar.
    pub fn status(self) -> String {
        self.report.with(|r| match r {
            Some(r) if r.answered > 0 => {
                let clean = f64::from(r.answered - r.listed.min(r.answered)) * 100.0
                    / f64::from(r.answered);
                format!("{}/{} Listed ({clean:.0}% Clean)", r.listed, r.answered)
            }
            _ => NA.to_string(),
        })
    }
}

fn verdict(state: BlocklistState) -> (String, &'static str) {
    if state.busy.get() {
        return ("CHECKING LISTS…".into(), "var(--text-2)");
    }
    if let Some(e) = state.error.get() {
        return (e, "var(--red)");
    }
    state.report.with(|r| match r {
        Some(r) if r.answered == 0 => ("NO LIST ANSWERED".into(), "var(--text-2)"),
        Some(r) if r.listed == 0 => (
            format!("CLEAR ON {} LISTS", r.answered),
            "var(--green-text)",
        ),
        Some(r) => (
            format!("LISTED ON {} OF {}", r.listed, r.answered),
            "var(--red)",
        ),
        None => ("NOT RUN".into(), "var(--text-2)"),
    })
}

/// The gauge's green share (clean lists) out of 100, and the "listed / answered" text.
fn gauge(state: BlocklistState) -> (String, String) {
    if state.busy.get() {
        return ("30 100".into(), "… / …".into());
    }
    state.report.with(|r| match r {
        Some(r) if r.answered > 0 => {
            let clean = (r.answered - r.listed.min(r.answered)) * 100 / r.answered;
            (
                format!("{clean} 100"),
                format!("{} / {}", r.listed, r.answered),
            )
        }
        _ => ("0 100".into(), "— / —".into()),
    })
}

const NETWORK: &str = "network";

/// "n lists answered of m asked.": counted lists only.
fn answered_line(state: BlocklistState) -> Option<String> {
    state.report.with(|r| {
        r.as_ref().map(|r| {
            let asked = r.lists.iter().filter(|l| l.tier != NETWORK).count();
            format!("{} lists answered of {asked} asked.", r.answered)
        })
    })
}

/// Lists of one tier (`network` or not) that answered, listed ones first.
fn answered(state: BlocklistState, network: bool) -> Vec<ListResult> {
    let mut lists = state
        .report
        .with(|r| r.as_ref().map(|r| r.lists.clone()).unwrap_or_default());
    lists.retain(|l| l.state != "no_answer" && (l.tier == NETWORK) == network);
    lists.sort_by_key(|l| l.state != "listed");
    lists
}

/// Shown under the lists when Spamhaus answered with its policy list (spec D7 review).
const POLICY_NOTE: &str = "Policy listing: this address range is not expected to send mail directly. Normal for home connections.";

fn row(l: ListResult) -> impl IntoView {
    let (icon, tag, color) = match l.state.as_str() {
        "listed" => ("i-ban", "[LISTED]", "var(--red)"),
        "policy" => ("i-info", "[POLICY]", "var(--text-2)"),
        _ => ("i-check", "[CLEAN]", "var(--green-text)"),
    };
    view! {
        <div class="sc-bl-row">
            <span class="sc-bl-name"><Icon id=icon size=14 />{l.name}</span>
            <span style:color=color>{tag}</span>
        </div>
    }
}

fn rows(state: BlocklistState) -> impl IntoView {
    move || answered(state, false).into_iter().map(row).collect_view()
}

/// Network-wide lists, under their own heading; nothing when none answered.
fn network_rows(state: BlocklistState) -> impl IntoView {
    move || {
        let lists = answered(state, true);
        (!lists.is_empty()).then(|| {
            view! {
                <div class="sc-irows" data-part="blocklist-network">
                    <span class="sc-k">"Network-wide lists (do not affect the result)"</span>
                    <div class="sc-bl-grid">{lists.into_iter().map(row).collect_view()}</div>
                </div>
            }
        })
    }
}

pub fn card(
    state: BlocklistState,
    ip: Signal<Option<String>>,
    active: Signal<bool>,
) -> impl IntoView {
    let recheck = move |_| {
        if let Some(ip) = ip.get_untracked() {
            state.run(ip);
        }
    };
    let (dash, value) = (move || gauge(state).0, move || gauge(state).1);
    let not_run = move || {
        state.report.with(Option::is_none) && !state.busy.get() && state.error.with(Option::is_none)
    };
    view! {
        <div class="sc-card sc-pad" class:active=move || active.get() data-part="blocklist">
            <div class="sc-spread">
                <span class="sc-title"><Icon id="i-ban" size=17 style="color:var(--red);" />"IP BLOCKLIST CHECK"</span>
                <button class="sc-recheck live" title="Re-check all lists" disabled=move || ip.get().is_none() on:click=recheck>
                    <Icon id="i-refresh" size=12 />{move || if state.busy.get() { "Checking…" } else { "Re-check" }}
                </button>
            </div>
            <div class="sc-gauge-row">
                <div class="sc-gauge">
                    <svg width="100" height="56" viewBox="0 0 120 66" aria-hidden="true">
                        <path d="M10 60 A50 50 0 0 1 110 60" fill="none" stroke="var(--track)" stroke-width="7" stroke-linecap="round"></path>
                        <path d="M10 60 A50 50 0 0 1 110 60" fill="none" stroke="#10B981" stroke-width="7" stroke-linecap="round" pathLength="100" stroke-dasharray=dash></path>
                    </svg>
                    <span class="sc-gauge-v live">{value}</span>
                </div>
                <div class="sc-gauge-text">
                    <span class="sc-k">"Flagged Blocklists"</span>
                    {move || if not_run() {
                        view! { <span class="sc-badge"><Icon id="icon-shield" size=13 />"NOT RUN"</span> }.into_any()
                    } else {
                        let (t, c) = verdict(state);
                        view! { <span class="sc-bl-verdict" style:color=c>{t}</span> }.into_any()
                    }}
                </div>
            </div>
            {move || answered_line(state).map(|t| view! { <span class="sc-note">{t}</span> })}
            <div class="sc-bl-grid" data-part="blocklist-listings">{rows(state)}</div>
            {move || {
                let any = answered(state, false).iter().any(|l| l.state == "policy");
                any.then(|| view! { <span class="sc-note">{POLICY_NOTE}</span> })
            }}
            {network_rows(state)}
        </div>
    }
}
