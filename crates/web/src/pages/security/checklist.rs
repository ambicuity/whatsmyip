// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "SECURITY CHECKLIST": derived from the checks this browser ran, never ticked by hand.

use super::signals::Audit;
use crate::components::icon::Icon;
use leptos::prelude::*;
use shared::privacy::Check;

fn heading(percent: Option<u8>) -> String {
    match percent {
        Some(p) => format!("SECURITY CHECKLIST ({p}% SECURED)"),
        None => "SECURITY CHECKLIST (NOT TESTED)".to_string(),
    }
}

fn item(label: &'static str, check: Check) -> impl IntoView {
    let (class, mark) = match check {
        Check::Pass => ("sc-box pass", "✓"),
        Check::Fail => ("sc-box fail", "✕"),
        Check::NotTested => ("sc-box", ""),
    };
    let untested = check == Check::NotTested;
    view! {
        <div class="sc-check" class:na=untested data-check=format!("{check:?}")>
            <span class=class aria-hidden="true">{mark}</span>
            {label}
            {untested.then_some(" (not tested)")}
        </div>
    }
}

pub fn checklist_card(audit: Audit, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="sc-card sc-pad g5" class:active=move || active.get() data-part="checklist">
            <span class="sc-title"><Icon id="i-file" size=17 style="color:var(--text-2);" />{move || heading(audit.percent.get())}</span>
            {move || audit.checks.get().into_iter().map(|(l, c)| item(l, c)).collect_view()}
        </div>
    }
}
