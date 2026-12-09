// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/headers`: the request headers as they reached the API, for the Browser
//! Information page. Secrets and forwarding headers (which carry addresses) are never echoed.

use axum::Json;
use axum::http::HeaderMap;
use shared::api::HeaderEcho;

/// Headers never echoed, lower-case.
pub const HIDDEN: &[&str] = &[
    "cookie",
    "authorization",
    "proxy-authorization",
    "x-origin-secret",
    "x-real-ip",
    "x-client-ip",
    "forwarded",
    "cf-connecting-ip",
    "true-client-ip",
];

/// Most headers echoed, and longest value in characters.
pub const MAX_HEADERS: usize = 64;
pub const MAX_VALUE: usize = 512;

fn hidden(name: &str) -> bool {
    name.starts_with("x-forwarded-") || HIDDEN.contains(&name)
}

/// The echo for `headers`, in received order.
pub fn echo(headers: &HeaderMap) -> HeaderEcho {
    let headers = headers
        .iter()
        .filter(|(name, _)| !hidden(name.as_str()))
        .take(MAX_HEADERS)
        .map(|(name, value)| {
            let text = String::from_utf8_lossy(value.as_bytes());
            (
                name.as_str().to_string(),
                text.chars().take(MAX_VALUE).collect(),
            )
        })
        .collect();
    HeaderEcho { headers }
}

pub async fn headers(map: HeaderMap) -> Json<HeaderEcho> {
    Json(echo(&map))
}
