// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hash router: the current `Route` as a signal, kept in step with `location.hash`.

use leptos::prelude::*;
use shared::route::{Route, parse, to_hash};

#[derive(Clone, Copy)]
struct RouteCtx(RwSignal<Route>);

fn current_hash() -> String {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

/// Creates the route signal from the current hash and follows `hashchange`.
pub fn provide_router() {
    let route = RwSignal::new(parse(&current_hash()));
    let handle = window_event_listener(leptos::ev::hashchange, move |_| {
        route.set(parse(&current_hash()))
    });
    on_cleanup(move || handle.remove());
    provide_context(RouteCtx(route));
}

/// The current route. Must be called under `provide_router`.
pub fn use_route() -> ReadSignal<Route> {
    expect_context::<RouteCtx>().0.read_only()
}

/// Moves to `route` by setting `location.hash`; the `hashchange` listener updates the signal.
pub fn navigate(route: &Route) {
    if let Some(w) = web_sys::window()
        && w.location().set_hash(&to_hash(route)).is_err()
    {
        web_sys::console::warn_1(&"whatsmyip: could not change location.hash".into());
    }
}
