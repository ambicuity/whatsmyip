// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/blocklist/{ip}`: DNS blocklists for a public address; only lists that
//! answered their test entry are counted.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_ip_target;

pub async fn check(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let bare = raw.trim().trim_start_matches('[').trim_end_matches(']');
    let ip = parse_ip_target(bare)
        .map_err(|_| ApiError::InvalidInput("Give a public IPv4 or IPv6 address".into()))?;
    let _mine = st
        .blocklist_visitors
        .claim(bucket(visitor))
        .ok_or(ApiError::CheckRunning)?;
    let _slot = st
        .probe_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::ChecksBusy)?;
    let wait = st.probe_timeout;
    let report = tokio::time::timeout(wait, crate::dnsbl::check(st, ip))
        .await
        .map_err(|_| ApiError::Timeout("The blocklist check took too long".into()))?;
    Ok(out.send(to_value(&report)?))
}
