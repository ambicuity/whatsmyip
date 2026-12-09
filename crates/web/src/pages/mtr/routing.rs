// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Rule / Routing card, relabelled to what is measured: which exit addresses agree
//! (Cloudflare, the IPv4 host directly, STUN), the Cloudflare data centre and the AS path
//! of the last trace. Nothing here is a configured rule; the labels say what was compared.

use super::MtrState;
use crate::pages::values::NA;
use crate::probe::routing::{RoutingRun, check};
use leptos::prelude::*;
use shared::mtr::as_path;
use shared::routing::{Verdict, evaluate};
use std::sync::atomic::Ordering;

impl MtrState {
    /// Runs the routing check; ignored while one runs.
    pub fn check_routing(self) {
        if self.checking.get_untracked() {
            return;
        }
        self.checking.set(true);
        let alive = self.alive.get_value();
        leptos::task::spawn_local(async move {
            let got = check(&alive).await;
            if alive.load(Ordering::Relaxed) {
                let _ = self.routing.try_set(Some(got));
                let _ = self.checking.try_set(false);
            }
        });
    }
}

fn verdict(state: MtrState) -> Option<Verdict> {
    state
        .routing
        .with(|r| r.as_ref().map(|r| evaluate(&r.check)))
}

/// Pill text and class (`ok`, `warn`, or plain).
fn pill(state: MtrState) -> (String, &'static str) {
    if state.checking.get() {
        return ("CHECKING…".into(), "");
    }
    match verdict(state) {
        None | Some(Verdict::NotRun) => ("NOT RUN".into(), ""),
        Some(Verdict::Matched) => ("EVALUATION: PASS (MATCHED)".into(), "ok"),
        Some(Verdict::Split(_)) => ("EVALUATION: SPLIT ROUTE".into(), "warn"),
        Some(Verdict::Unverified) => ("EVALUATION: UNVERIFIED".into(), ""),
    }
}

fn matched_rule(state: MtrState) -> String {
    match verdict(state) {
        Some(Verdict::Matched) => "ALL PATHS SAME EXIT".into(),
        Some(Verdict::Split(names)) => {
            format!("SPLIT: {} DIFFERS", names.join(", ").to_uppercase())
        }
        _ => NA.into(),
    }
}

fn field(state: MtrState, f: impl Fn(&RoutingRun) -> Option<String>) -> String {
    state
        .routing
        .with(|r| r.as_ref().and_then(&f))
        .unwrap_or_else(|| NA.to_string())
}

fn path_length(state: MtrState) -> String {
    state.report.with(|r| {
        let path = r.as_ref().map(|r| as_path(&r.route)).unwrap_or_default();
        match path.len() {
            0 => NA.to_string(),
            1 => format!("1 AS Hop ({})", path[0]),
            n => format!("{n} AS Hops ({})", path.join(" → ")),
        }
    })
}

fn item(k: &'static str, v: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! { <span class="mt-field"><span class="mt-field-k">{k}</span><span class="mt-field-v">{v}</span></span> }
}

fn chip(main: &'static str, sub: impl Fn() -> String + Send + Sync + 'static) -> impl IntoView {
    view! { <span class="mt-node">{main}<span class="mt-node-sub">{sub}</span></span> }
}

fn link(label: &'static str) -> impl IntoView {
    view! { <span class="mt-link">{label}<span class="mt-link-line"></span></span> }
}

fn path_row(state: MtrState) -> impl IntoView {
    let client = move || field(state, |r| r.check.via_cf.map(|i| i.to_string()));
    let colo = move || field(state, |r| r.colo.clone());
    view! {
        <div class="mt-path">
            {chip("Client", client)}
            {link("HTTPS")}
            {chip("CF Edge", colo)}
            {link("MTR Path")}
            <span class="mt-node mt-node-end">{move || state.shown_target()}</span>
        </div>
    }
}

fn fields(state: MtrState) -> impl IntoView {
    let ip = |f: fn(&RoutingRun) -> Option<String>| move || field(state, f);
    let transport = move || {
        field(state, |r| {
            Some(shared::connectivity::protocol_name(r.protocol.as_deref()))
                .filter(|p| *p != NA)
                .map(|p| format!("HTTPS · {p}"))
        })
    };
    view! {
        <div class="mt-inset">
            <div class="mt-fields">
                {item("Exit via Cloudflare", ip(|r| r.check.via_cf.map(|i| i.to_string())))}
                {item("Path Length", move || path_length(state))}
                {item("Exit via IPv4 Host", ip(|r| r.check.direct_v4.map(|i| i.to_string())))}
                {item("Exit via STUN (UDP)", ip(|r| r.check.stun.first().map(|i| i.to_string())))}
                {item("Transport", transport)}
            </div>
            <div class="mt-diagram" aria-hidden="true">
                <span class="mt-d mt-d-top"></span>
                <div class="mt-d-row"><span class="mt-d mt-d-bar"></span><span class="mt-d mt-d-ok"></span></div>
                <div class="mt-d-row mt-d-low"><span class="mt-d mt-d-small"></span><span class="mt-d mt-d-small"></span></div>
            </div>
        </div>
    }
}

pub(super) fn card(state: MtrState, active: Signal<bool>) -> impl IntoView {
    let p = move || pill(state);
    view! {
        <div class="mt-card mt-rule" class:active=move || active.get() data-part="routing">
            <span class="mt-card-title plain">"ROUTING RULE POLICY EVALUATION INSPECTOR"</span>
            <div class="mt-rule-head">
                <span class="mt-rule-k">"RULE POLICY INSPECTOR"</span>
                <span class=move || format!("mt-pill {}", p().1)>{move || p().0}</span>
            </div>
            <div class="mt-matched">
                <span class="mt-field-k">"Matched Rule"</span>
                <span class="mt-mono">{move || matched_rule(state)}</span>
            </div>
            <span class="mt-field-k">"Policy Evaluation Path"</span>
            {path_row(state)}
            {fields(state)}
        </div>
    }
}
