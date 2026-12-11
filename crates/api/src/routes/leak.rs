// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `POST /api/leak` starts a run; `GET /api/leak/{token}` reports the resolvers that
//! looked up its names, classified against the caller's network. The caller's address is
//! looked up for that and not kept.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::leak::{LeakZone, Refused};
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::api::{LeakReport, LeakResolver, LeakStart};
use shared::leak::{Kind, LOOKUPS, classify, leaks, lookup_name, parse_token, score};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Instant;

fn zone(st: &State) -> Result<Arc<LeakZone>, ApiError> {
    st.leak.clone().ok_or_else(|| {
        ApiError::Upstream("The DNS leak test is not available on this server".into())
    })
}

pub async fn start(
    S(st): S<State>,
    ClientIp(caller, _): ClientIp,
    out: Out,
) -> Result<Response, ApiError> {
    let zone = zone(&st)?;
    let token = zone
        .store
        .register(caller, Instant::now())
        .map_err(|r| match r {
            Refused::Full => ApiError::ChecksBusy,
            // A limit on runs, not a run in progress: say how long to wait.
            Refused::Yours { retry_after_s } => ApiError::RateLimited {
                retry_after: retry_after_s,
            },
        })?;
    let names = (0..LOOKUPS)
        .map(|n| lookup_name(n, &token, &zone.zone_text))
        .collect();
    let started = LeakStart {
        token,
        zone: zone.zone_text.clone(),
        names,
    };
    Ok(out.send(to_value(&started)?))
}

pub async fn report(
    S(st): S<State>,
    ClientIp(caller, _): ClientIp,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let zone = zone(&st)?;
    let token = parse_token(raw.trim())
        .ok_or_else(|| ApiError::InvalidInput("A run token is 16 hex characters".into()))?;
    let (queries, seen) = zone
        .store
        .read(&token, Instant::now())
        .ok_or_else(|| ApiError::NotFound("No such run, or it is older than two minutes".into()))?;
    let mine = st.geo.lookup(caller).asn_number;
    let resolvers: Vec<(LeakResolver, Kind)> = seen
        .iter()
        .map(|(ip, n)| resolver(&st, *ip, *n, mine))
        .collect();
    let kinds: Vec<Kind> = resolvers.iter().map(|(_, k)| *k).collect();
    let report = LeakReport {
        token,
        queries,
        resolvers: resolvers.into_iter().map(|(r, _)| r).collect(),
        leaks: leaks(&kinds),
        score: score(&kinds),
    };
    Ok(out.send(to_value(&report)?))
}

fn resolver(st: &State, ip: IpAddr, queries: u32, mine: Option<u32>) -> (LeakResolver, Kind) {
    let info = st.geo.lookup_geolite(ip);
    let kind = classify(info.asn_number, mine);
    let name = match kind {
        Kind::Public(n) => Some(n.to_string()),
        _ => None,
    };
    let row = LeakResolver {
        ip: ip.to_string(),
        asn: info.asn_number.map(|n| format!("AS{n}")),
        org: info.org,
        country_code: info.country_code,
        city: info.city,
        kind: kind.code().into(),
        name,
        queries,
    };
    (row, kind)
}
