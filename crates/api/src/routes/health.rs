// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/health`: liveness, version and data-file builds.

use crate::State;
use axum::{Json, extract::State as S};
use serde_json::{Value, json};

pub async fn health(S(state): S<State>) -> Json<Value> {
    let (city, asn) = state.geo.builds();
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_s": state.started.elapsed().as_secs(),
        "geoip": { "city": city, "asn": asn },
    }))
}
