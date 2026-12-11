// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/port?ports=22,80,443`: which of the visitor's own ports accept a TCP connection
//! from the server. There is no target parameter: the address is the request's `ClientIp`,
//! and only one the Worker vouched for with the origin secret. A forwarded header or a direct
//! peer could be someone else's address, and this endpoint connects to it. It must be public
//! IPv4. One run per visitor; the standard rate limit applies.

use super::to_value;
use crate::client_ip::{ClientIp, Source};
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
const MAIN_SITE: &str = "Port Check works only on the main site address \
(https://whatsmyip.riteshrana.engineer), which proves which address is yours";
const NOT_HERE: &str = "Port Check is not available in this run (no origin secret is set)";

pub async fn check(
    S(st): S<State>,
    ClientIp(visitor, source): ClientIp,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let raw = q.get("ports").ok_or_else(|| {
        ApiError::InvalidInput("ports is required, for example ports=22,80,443".into())
    })?;
    let ports = parse_list(raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    if st.origin_secret.is_none() {
        return Err(ApiError::Upstream(NOT_HERE.into()));
    }
    if source != Source::Worker {
        return Err(ApiError::InvalidInput(MAIN_SITE.into()));
    }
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
