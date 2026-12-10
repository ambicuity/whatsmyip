// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/port?ports=22,80,443`: which of the visitor's own ports accept a TCP connection
//! from the server. There is no target parameter: the address is the request's `ClientIp`,
//! and it must be public IPv4. One run per visitor; the standard rate limit applies.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::{ApiError, State};
use axum::extract::{Query, State as S};
use axum::response::Response;
use shared::api::PortReport;
use shared::ports::parse_list;
use shared::validate::is_public;
use std::collections::HashMap;
use std::net::IpAddr;

const NEEDS_V4: &str = "Port Check needs a public IPv4 address";

pub async fn check(
    S(st): S<State>,
    ClientIp(visitor): ClientIp,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let raw = q.get("ports").ok_or_else(|| {
        ApiError::InvalidInput("ports is required, for example ports=22,80,443".into())
    })?;
    let ports = parse_list(raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    if !matches!(visitor, IpAddr::V4(_)) || !is_public(visitor) {
        return Err(ApiError::InvalidInput(NEEDS_V4.into()));
    }
    let _mine = st
        .port_visitors
        .claim(bucket(visitor))
        .ok_or(ApiError::CheckRunning)?;
    let states = crate::portcheck::check(st.ports.clone(), visitor, &ports, st.port_wait).await;
    let report = PortReport {
        ip: visitor.to_string(),
        ports: states,
    };
    Ok(out.send(to_value(&report)?))
}
