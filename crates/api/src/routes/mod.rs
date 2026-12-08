// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Route table.

mod health;

use crate::State;
use axum::{Router, routing::get};

pub fn router() -> Router<State> {
    Router::new().route("/api/health", get(health::health))
}
