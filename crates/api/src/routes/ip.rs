// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The visitor's own address and lookups of any public address. `privacy` carries the Tor
//! exit and hosting-network flags once the address's ASN is known.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use shared::api::IpInfo;
use shared::validate::{is_public, parse_ip_target};
use std::net::IpAddr;

/// `GET /` and `GET /ip`: the address alone, as plain text.
pub async fn plain(ClientIp(ip, _): ClientIp) -> Response {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        format!("{ip}\n"),
    )
        .into_response()
}

/// What the service knows about the visitor. A non-public address (local use) gets nulls.
fn own_info(st: &State, ip: IpAddr) -> IpInfo {
    let mut info = if is_public(ip) {
        st.geo.lookup(ip)
    } else {
        IpInfo::new(ip.to_string())
    };
    if ip.is_ipv6() {
        info.ipv6 = Some(ip.to_string());
    }
    info.privacy = st.anon.privacy(ip, info.asn_number);
    info
}

/// `GET /api/ip` and `GET /json`.
pub async fn mine(
    S(st): S<State>,
    ClientIp(ip, _): ClientIp,
    out: Out,
) -> Result<Response, ApiError> {
    Ok(out.send(to_value(&own_info(&st, ip))?))
}

/// `GET /api/ip/{ip}`.
pub async fn lookup(
    S(st): S<State>,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let ip = parse_ip_target(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let mut info = st.geo.lookup(ip);
    if ip.is_ipv6() {
        info.ipv6 = Some(ip.to_string());
    }
    info.privacy = st.anon.privacy(ip, info.asn_number);
    Ok(out.send(to_value(&info)?))
}
