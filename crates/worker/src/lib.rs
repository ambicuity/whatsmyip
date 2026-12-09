// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Cloudflare Worker in front of `whatsmyip.riteshrana.engineer`: API paths and
//! command-line clients on `/` go to the API with the visitor's address; browsers get the
//! site (GitHub Pages).

#[cfg(target_arch = "wasm32")]
mod edge;
pub mod route;
