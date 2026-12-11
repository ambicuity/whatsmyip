// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.8 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/mtr/{host}?packets=N`: a trace from the server to a public IPv4 target. The
//! target checks, the bounded query numbers and the guarded trace run are shared with
//! `/api/ping`.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::dns::{DnsError, RecordType, Resolver};
use crate::format::Out;
use crate::mtr::TraceError;
use crate::{ApiError, State};
use axum::extract::{Path, Query, State as S};
use axum::response::Response;
use shared::api::{MtrHop, MtrReport};
use shared::mtr::{hop_stats, parse_raw, public_path};
use shared::validate::{is_public, parse_domain, parse_ip_target};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};

/// Probe rounds when `packets` is not given, and the accepted range (ARCHITECTURE.md).
const DEFAULT_PACKETS: u16 = 10;
/// mtr sends one round per second (non-root cannot go faster), so 50 rounds plus its
/// closing wait fit the 60 s limit.
const PACKETS: std::ops::RangeInclusive<u16> = 10..=50;
const IPV6_ONLY: &str = "IPv6-only targets are not supported yet; the server has no IPv6 address.";

/// A whole number query parameter in `range`, or `default` when absent.
pub(super) fn whole_in(
    q: &HashMap<String, String>,
    key: &str,
    default: u16,
    range: std::ops::RangeInclusive<u16>,
) -> Result<u16, ApiError> {
    let Some(raw) = q.get(key) else {
        return Ok(default);
    };
    raw.trim()
        .parse::<u16>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| {
            ApiError::InvalidInput(format!(
                "{key} must be a whole number from {} to {}",
                range.start(),
                range.end()
            ))
        })
}

fn refused() -> ApiError {
    ApiError::InvalidInput("Private, loopback and link-local targets are refused".into())
}

/// The name's A records; refused unless every one is public. Shared with `/api/tls`.
pub(super) async fn resolve(st: &State, name: &str) -> Result<IpAddr, ApiError> {
    let upstream = || ApiError::Upstream("DNS did not answer in time. Retry shortly.".into());
    let answer = tokio::time::timeout(
        st.upstream_timeout,
        st.dns.lookup(name, RecordType::A, Resolver::default()),
    )
    .await
    .map_err(|_| upstream())?;
    let records = answer.map_err(|e| match e {
        DnsError::NoRecords => {
            ApiError::InvalidInput(format!("{name} has no IPv4 address. {IPV6_ONLY}"))
        }
        DnsError::NxDomain => ApiError::NotFound(format!("{name} does not exist")),
        DnsError::Upstream => upstream(),
    })?;
    let ips: Vec<Ipv4Addr> = records
        .iter()
        .filter_map(|r| r.trim().parse().ok())
        .collect();
    if ips.iter().any(|ip| !is_public(IpAddr::V4(*ip))) {
        return Err(refused());
    }
    ips.first().map(|ip| IpAddr::V4(*ip)).ok_or_else(upstream)
}

/// The target as shown, and the IPv4 address to trace.
pub(super) async fn target(st: &State, raw: &str) -> Result<(String, IpAddr), ApiError> {
    let bare = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if bare.parse::<IpAddr>().is_ok() {
        let ip = parse_ip_target(bare).map_err(|_| refused())?;
        if ip.is_ipv6() {
            return Err(ApiError::InvalidInput(IPV6_ONLY.into()));
        }
        return Ok((ip.to_string(), ip));
    }
    let name = parse_domain(raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let ip = resolve(st, &name).await?;
    Ok((name, ip))
}

fn locate(st: &State, mut hop: MtrHop) -> MtrHop {
    let Some(ip) = hop.ip.as_deref().and_then(|s| s.parse::<IpAddr>().ok()) else {
        return hop;
    };
    if !is_public(ip) {
        return hop;
    }
    let info = st.geo.lookup_geolite(ip);
    hop.asn = info.asn_number.map(|n| format!("AS{n}"));
    hop.org = info.org;
    hop.city = info.city;
    hop.country_code = info.country_code;
    hop.lat = info.lat;
    hop.lng = info.lng;
    hop
}

fn report(st: &State, name: String, ip: IpAddr, cycles: u16, raw: &str) -> MtrReport {
    let hops = parse_raw(raw, cycles, Some(ip))
        .iter()
        .map(hop_stats)
        .collect();
    let route: Vec<MtrHop> = public_path(hops)
        .into_iter()
        .map(|h| locate(st, h))
        .collect();
    let last = route.last();
    let ip_text = ip.to_string();
    MtrReport {
        target: name,
        reached: last.is_some_and(|h| h.ip.as_deref() == Some(ip_text.as_str())),
        ip: ip_text,
        packets: cycles,
        hops: u16::try_from(route.len()).unwrap_or(u16::MAX),
        loss_pct: last.map_or(100.0, |h| h.loss_pct),
        avg_ms: last.and_then(|h| h.avg_ms),
        route,
    }
}

/// Runs the tracer for one visitor: one run per visitor (shared by MTR and Ping), a server
/// slot, and the time limit. `what` names the run in the timeout message.
pub(super) async fn run_trace(
    st: &State,
    visitor: IpAddr,
    ip: IpAddr,
    cycles: u16,
    what: &str,
) -> Result<String, ApiError> {
    let _mine = st
        .mtr_visitors
        .claim(crate::rate_limit::bucket(visitor))
        .ok_or(ApiError::TraceRunning)?;
    let _slot = st
        .mtr_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::Busy)?;
    let secs = st.mtr_timeout.as_secs().max(1);
    tokio::time::timeout(st.mtr_timeout, st.tracer.trace(ip, cycles))
        .await
        .map_err(|_| ApiError::Timeout(format!("The {what} took longer than {secs} seconds")))?
        .map_err(|e| {
            ApiError::Upstream(match e {
                TraceError::Unavailable => "Traceroute is not available on this server".into(),
                TraceError::Failed(why) => {
                    eprintln!("{}", why.log_line());
                    format!("The {what} failed. Retry shortly.")
                }
            })
        })
}

pub async fn trace(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let cycles = whole_in(&q, "packets", DEFAULT_PACKETS, PACKETS)?;
    let (name, ip) = target(&st, &raw).await?;
    let text = run_trace(&st, visitor, ip, cycles, "trace").await?;
    Ok(out.send(to_value(&report(&st, name, ip, cycles, &text))?))
}
