// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.14 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Route table.

mod asn;
mod blocklist;
mod bulk;
mod censorship;
mod dns;
mod headers;
mod health;
mod ip;
mod leak;
mod mac;
mod mtr;
mod ping;
mod port;
mod report;
mod resolvers;
mod speed;
mod status;
mod tls;
mod whois;

use crate::{ApiError, State};
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use serde::Serialize;

/// Any response type as a JSON value for `Out::send`.
pub(crate) fn to_value<T: Serialize>(v: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(v).map_err(|_| ApiError::Internal)
}

pub fn router() -> Router<State> {
    Router::new()
        .route("/", get(ip::plain))
        .route("/ip", get(ip::plain))
        .route("/json", get(ip::mine))
        .route("/api/ip", get(ip::mine))
        .route("/api/ip/{ip}", get(ip::lookup))
        .route(
            "/api/bulk",
            post(bulk::bulk).layer(DefaultBodyLimit::max(bulk::MAX_BODY)),
        )
        .route("/api/asn/{asn}", get(asn::profile))
        .route("/api/dns/{domain}", get(dns::records))
        .route("/api/whois/{domain}", get(whois::whois))
        .route("/api/mac/{mac}", get(mac::vendor))
        .route("/api/mtr/{host}", get(mtr::trace))
        .route("/api/ping/{host}", get(ping::ping))
        .route("/api/resolvers/{domain}", get(resolvers::compare))
        .route("/api/censorship/{domain}", get(censorship::check))
        .route("/api/blocklist/{ip}", get(blocklist::check))
        .route("/api/tls/{host}", get(tls::check))
        .route("/api/port", get(port::check))
        .route("/api/leak", post(leak::start))
        .route("/api/leak/{token}", get(leak::report))
        .route("/api/headers", get(headers::headers))
        .route("/api/health", get(health::health))
        .route("/api/status", get(status::status))
        .route(
            "/api/report",
            post(report::create).layer(DefaultBodyLimit::max(crate::reports::MAX_BODY + 1)),
        )
        .route("/api/report/{id}", get(report::read))
        .route("/r/{id}", get(report::short))
        .route("/api/speed/down", get(speed::down))
        .route(
            "/api/speed/up",
            post(speed::up).layer(DefaultBodyLimit::disable()),
        )
}
