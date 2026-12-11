// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/tls/{host}?port=`: the server's TLS handshakes with a host name (never a bare
//! address) on one of the TLS ports. The name must resolve only to public addresses; one
//! check per visitor, a probe slot, and 8 s for everything.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::tls::{TlsError, describe};
use crate::{ApiError, State};
use axum::extract::{Path, Query, State as S};
use axum::response::Response;
use shared::api::TlsReport;
use shared::ports::TLS_PORTS;
use shared::validate::parse_domain;
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_PORT: u16 = 443;

fn port(q: &HashMap<String, String>) -> Result<u16, ApiError> {
    let Some(raw) = q.get("port") else {
        return Ok(DEFAULT_PORT);
    };
    raw.trim()
        .parse::<u16>()
        .ok()
        .filter(|p| TLS_PORTS.contains(p))
        .ok_or_else(|| {
            let list: Vec<String> = TLS_PORTS.iter().map(u16::to_string).collect();
            ApiError::InvalidInput(format!("port must be one of {}", list.join(", ")))
        })
}

fn host(raw: &str) -> Result<String, ApiError> {
    let bare = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if bare.parse::<IpAddr>().is_ok() {
        return Err(ApiError::InvalidInput(
            "Enter a host name: certificates are checked for names, not bare addresses".into(),
        ));
    }
    parse_domain(raw).map_err(|e| ApiError::InvalidInput(e.to_string()))
}

fn today() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    i64::try_from(secs / 86_400).unwrap_or(0)
}

fn failed(e: TlsError, host: &str, port: u16, secs: u64) -> ApiError {
    match e {
        TlsError::Connect => {
            ApiError::Upstream(format!("Could not connect to {host} on port {port}"))
        }
        TlsError::Handshake(why) => {
            ApiError::Upstream(format!("The TLS handshake with {host} failed: {why}"))
        }
        TlsError::Timeout => too_slow(secs),
        TlsError::Refused => {
            ApiError::InvalidInput("Private, loopback and link-local targets are refused".into())
        }
        TlsError::Unavailable => {
            ApiError::Upstream("The TLS checker is not available on this server".into())
        }
    }
}

fn too_slow(secs: u64) -> ApiError {
    ApiError::Timeout(format!(
        "The server did not finish the TLS handshake in {secs} seconds"
    ))
}

async fn run(st: &State, host: &str, port: u16) -> Result<TlsReport, ApiError> {
    let ip = super::mtr::resolve(st, host).await?;
    let secs = st.tls_timeout.as_secs().max(1);
    let raw = st
        .tls
        .check(host, ip, port)
        .await
        .map_err(|e| failed(e, host, port, secs))?;
    Ok(describe(host, ip, port, &raw, today()))
}

pub async fn check(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    out: Out,
) -> Result<Response, ApiError> {
    let port = port(&q)?;
    let host = host(&raw)?;
    let _mine = st
        .tls_visitors
        .claim(bucket(visitor))
        .ok_or(ApiError::CheckRunning)?;
    let _slot = st
        .probe_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::ChecksBusy)?;
    let secs = st.tls_timeout.as_secs().max(1);
    let report = tokio::time::timeout(st.tls_timeout, run(&st, &host, port))
        .await
        .map_err(|_| too_slow(secs))??;
    Ok(out.send(to_value(&report)?))
}
