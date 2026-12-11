// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/censorship/{domain}`: the server's vantage points and HTTPS reach. The
//! visitor's own answers are gathered by their browser and compared there.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_domain;

pub async fn check(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let name = parse_domain(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let _mine = st
        .censorship_visitors
        .claim(bucket(visitor))
        .ok_or(ApiError::CheckRunning)?;
    let _slot = st
        .probe_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::ChecksBusy)?;
    let wait = st.probe_timeout;
    let report = tokio::time::timeout(wait, crate::censorship::check(st, name))
        .await
        .map_err(|_| ApiError::Timeout("The censorship check took too long".into()))?;
    Ok(out.send(to_value(&report)?))
}
