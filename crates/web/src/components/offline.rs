// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whether the browser is online, from `navigator.onLine` and the `online` / `offline` events.

use leptos::prelude::*;

/// `true` while the browser reports a network connection. Provided by `App`.
#[derive(Clone, Copy)]
pub struct Online(pub RwSignal<bool>);

/// Starts tracking the connection for the life of the current owner.
pub fn provide_network() -> Online {
    let start = web_sys::window().is_none_or(|w| w.navigator().on_line());
    let online = Online(RwSignal::new(start));
    let up = window_event_listener(leptos::ev::online, move |_| online.0.set(true));
    let down = window_event_listener(leptos::ev::offline, move |_| online.0.set(false));
    on_cleanup(move || {
        up.remove();
        down.remove();
    });
    provide_context(online);
    online
}
