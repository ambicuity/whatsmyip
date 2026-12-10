// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `POST /api/bulk`: up to 50 addresses, one per line.

use super::to_value;
use crate::format::Out;
use crate::{ApiError, State};
use axum::body::Bytes;
use axum::extract::State as S;
use axum::extract::rejection::BytesRejection;
use axum::response::Response;
use shared::api::BulkItem;
use shared::validate::parse_ip_target;

/// Most addresses per request (API Reference).
pub const MAX_ITEMS: usize = 50;
/// Largest accepted body.
pub const MAX_BODY: usize = 64 * 1024;

fn item(st: &State, line: &str) -> BulkItem {
    match parse_ip_target(line) {
        Ok(ip) => {
            let info = st.geo.lookup(ip);
            BulkItem {
                ip: line.to_string(),
                country: info.country_code,
                asn: info.asn,
                location: info.location,
                error: None,
                org: info.org,
                network: st.geo.network(ip),
                city_source: info.city_source,
            }
        }
        Err(e) => BulkItem::failed(line.to_string(), e.to_string()),
    }
}

pub async fn bulk(
    S(st): S<State>,
    out: Out,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let too_big = || ApiError::InvalidInput("The body is larger than 64 KiB".into());
    let body = body.map_err(|_| too_big())?;
    let text = std::str::from_utf8(&body)
        .map_err(|_| ApiError::InvalidInput("The body must be UTF-8 text".into()))?;
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return Err(ApiError::InvalidInput(
            "Send IP addresses, one per line".into(),
        ));
    }
    if lines.len() > MAX_ITEMS {
        return Err(ApiError::InvalidInput(format!(
            "At most {MAX_ITEMS} addresses per request"
        )));
    }
    let items: Vec<BulkItem> = lines.iter().map(|l| item(&st, l)).collect();
    Ok(out.send(to_value(&items)?))
}
