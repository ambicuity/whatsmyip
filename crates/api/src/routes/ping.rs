// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/ping/{host}?count=N`: the server pings a public IPv4 target with the MTR tracer
//! and reports the target's own row. Same target checks, slots, per-visitor claim and time
//! limit as `/api/mtr`.

use super::mtr::{run_trace, target, whole_in};
use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::{ApiError, State};
use axum::extract::{Path, Query, State as S};
use axum::response::Response;
use shared::mtr::{hop_stats, parse_raw, ping_of};
use std::collections::HashMap;

/// Probes when `count` is not given, and the accepted range (spec D2).
const DEFAULT_COUNT: u16 = 5;
const COUNT: std::ops::RangeInclusive<u16> = 4..=20;

pub async fn ping(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let count = whole_in(&q, "count", DEFAULT_COUNT, COUNT)?;
    let (name, ip) = target(&st, &raw).await?;
    let text = run_trace(&st, visitor, ip, count, "ping").await?;
    let route: Vec<_> = parse_raw(&text, count, Some(ip))
        .iter()
        .map(hop_stats)
        .collect();
    let report = ping_of(&route, ip, name);
    let report = shared::api::PingReport {
        sent: report.sent.max(u32::from(count)),
        ..report
    };
    Ok(out.send(to_value(&report)?))
}
