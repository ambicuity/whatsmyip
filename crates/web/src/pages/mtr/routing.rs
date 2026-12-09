// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Rule / Routing card: which exit addresses agree (filled in from measured paths).

use super::MtrState;
use leptos::prelude::*;

pub(super) fn card(_state: MtrState, active: Signal<bool>) -> impl IntoView {
    view! {
        <div class="mt-card mt-rule" class:active=move || active.get() data-part="routing">
            <span class="mt-card-title plain">"ROUTING RULE POLICY EVALUATION INSPECTOR"</span>
        </div>
    }
}
