// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Root component: providers and the page switch.

use crate::{router, theme};
use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    router::provide_router();
    theme::provide_theme();
    let route = router::use_route();
    view! { <main data-route=move || format!("{:?}", route.get())></main> }
}
