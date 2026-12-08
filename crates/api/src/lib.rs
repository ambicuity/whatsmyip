// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! whatsmyip API: the router and everything it serves.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod error;
pub mod format;
mod routes;

use axum::Router;
use std::time::Instant;
use tower_http::cors::CorsLayer;

pub use error::ApiError;

/// Everything the handlers share. Cheap to clone.
#[derive(Clone)]
pub struct State {
    pub origin_secret: Option<String>,
    pub started: Instant,
}

impl State {
    /// A state with no data files and no secret, for tests and local runs.
    pub fn for_tests() -> Self {
        Self {
            origin_secret: None,
            started: Instant::now(),
        }
    }
}

/// The whole API: routes, CORS `*`, and the uniform 404.
pub fn app(state: State) -> Router {
    routes::router()
        .fallback(|| async { ApiError::NotFound("No such endpoint".into()) })
        .layer(axum::middleware::from_fn(format::format_errors))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
