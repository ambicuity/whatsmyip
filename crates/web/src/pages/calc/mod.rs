// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page IP Calc Bulk": the IP Calculator and Bulk IP Lookup share one page; the card of
//! the open tool is outlined in blue, as in the design.

mod bulk;
mod subnet_card;

pub use bulk::{BulkCard, BulkState, rows};
pub use subnet_card::{CalcCard, CalcState};

use crate::components::search::PendingInput;
use crate::pages::values::pending_for;
use leptos::prelude::*;

pub const CALC: &str = "IP Calculator";
pub const BULK: &str = "Bulk IP Lookup";

#[component]
pub fn CalcPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let (calc, bulk) = (CalcState::default(), BulkState::default());
    // A search made while this tool is already open changes no route; watch the input too.
    let pending = use_context::<PendingInput>().map(|p| p.0);
    Effect::new(move |_| {
        if let Some(p) = pending {
            p.track();
        }
        let t = tool.get();
        match pending_for(&t) {
            Some(input) if t == CALC => calc.apply(&input),
            Some(input) if t == BULK => bulk.apply(input),
            _ => {}
        }
    });
    view! {
        <div class="cb" data-screen="calc">
            <h1 class="cb-title">"IP Calculator & Bulk IP Lookup"</h1>
            <div class="cb-grid">
                <CalcCard state=calc active=Signal::derive(move || tool.get() == CALC) />
                <BulkCard state=bulk active=Signal::derive(move || tool.get() == BULK) />
            </div>
        </div>
    }
}
