// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! whatsmyip website (Leptos, client-side rendered).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod app;
pub mod components;
pub mod content;
pub mod download;
pub mod net;
pub mod pages;
pub mod probe;
pub mod router;
pub mod shortcuts;
pub mod snapshots;
pub mod storage;
pub mod theme;
pub mod visitor;

/// Mounts the app on `<body>`. Called once from `main`.
pub fn mount() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
