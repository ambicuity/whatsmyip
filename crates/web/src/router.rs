// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Hash router: the current `Route` as a signal, kept in step with `location.hash`.

use leptos::prelude::*;
use shared::route::{APP_PATHS, Route, from_location, to_hash};

#[derive(Clone, Copy)]
struct RouteCtx(RwSignal<Route>);

fn current_route() -> Route {
    let location = web_sys::window().map(|w| w.location());
    let read = |f: fn(&web_sys::Location) -> Result<String, wasm_bindgen::JsValue>| {
        location
            .as_ref()
            .and_then(|l| f(l).ok())
            .unwrap_or_default()
    };
    from_location(
        &read(web_sys::Location::pathname),
        &read(web_sys::Location::hash),
    )
}

/// Creates the route signal from the current hash and follows `hashchange`.
pub fn provide_router() {
    let route = RwSignal::new(current_route());
    let handle = window_event_listener(leptos::ev::hashchange, move |_| {
        route.set(current_route());
        // A new page starts at the top; hash routes never match an element id to scroll to.
        if let Some(w) = web_sys::window() {
            w.scroll_to_with_x_and_y(0.0, 0.0);
        }
    });
    on_cleanup(move || handle.remove());
    provide_context(RouteCtx(route));
}

/// The current route. Must be called under `provide_router`.
pub fn use_route() -> ReadSignal<Route> {
    expect_context::<RouteCtx>().0.read_only()
}

/// The current route, or `None` outside `provide_router` (tests).
pub fn use_route_opt() -> Option<ReadSignal<Route>> {
    use_context::<RouteCtx>().map(|c| c.0.read_only())
}

/// Moves to `route` by setting `location.hash`; the `hashchange` listener updates the signal.
/// From a path served by `404.html` it loads the app root instead, so the path goes away.
pub fn navigate(route: &Route) {
    let Some(location) = web_sys::window().map(|w| w.location()) else {
        return;
    };
    let on_app_path = location
        .pathname()
        .is_ok_and(|p| APP_PATHS.contains(&p.as_str()));
    let hash = to_hash(route);
    let moved = if on_app_path {
        location.set_hash(&hash)
    } else {
        location.assign(&format!("/{hash}"))
    };
    if moved.is_err() {
        web_sys::console::warn_1(&"whatsmyip: could not change location".into());
    }
}
