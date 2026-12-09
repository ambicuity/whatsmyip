// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS poisoning and HTTPS censorship check (filled in by the next task).

use super::DnsState;
use crate::components::icon::Icon;
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct CensorState {
    pub busy: RwSignal<bool>,
}

impl CensorState {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
        }
    }

    pub fn idle(self) -> bool {
        false
    }

    pub fn forget(self) {}

    pub fn run(self, _: DnsState, _: String) {}
}

pub fn card(_: DnsState, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="dn-card" class:active=move || active.get()>
            <span class="dn-card-title"><Icon id="icon-globe" size=16 style="color:var(--blue);" />"DNS POISONING & HTTPS CENSORSHIP CHECK MATRIX"</span>
        </div>
    }
}
