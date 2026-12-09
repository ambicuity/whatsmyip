// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The protocol this page was loaded over, from Navigation Timing.

use super::{invoke, prop};

/// `nextHopProtocol` of the page load (`h3`, `h2`, `http/1.1`); `None` when not reported.
pub fn next_hop() -> Option<String> {
    let perf = prop(web_sys::window()?.as_ref(), "performance")?;
    let entries = invoke(&perf, "getEntriesByType", &["navigation".into()])?;
    let first = js_sys::Array::from(&entries).get(0);
    prop(&first, "nextHopProtocol")?
        .as_string()
        .filter(|p| !p.is_empty())
}
