// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/resolvers/{domain}`: public resolvers compared from our server.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::resolvers::WORK_SHARE;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_domain;

pub async fn compare(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let name = parse_domain(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let _mine = st
        .resolver_visitors
        .claim(bucket(visitor))
        .ok_or(ApiError::CheckRunning)?;
    let _slot = st
        .probe_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::ChecksBusy)?;
    // Rows finish (slow ones as failed) well before the route's own limit.
    let until = tokio::time::Instant::now() + st.probe_timeout.mul_f64(WORK_SHARE);
    let work = crate::resolvers::compare(st.probe.clone(), st.dns.clone(), name, until);
    let rows = tokio::time::timeout(st.probe_timeout, work)
        .await
        .map_err(|_| ApiError::Timeout("The resolvers took too long to answer".into()))?;
    Ok(out.send(to_value(&rows)?))
}
