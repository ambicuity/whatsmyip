// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/whois/{domain}`: registry data over RDAP, or over WHOIS (port 43) for top-level
//! domains with no RDAP service. The port-43 path runs one lookup per visitor at a time.

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::rate_limit::bucket;
use crate::rdap::{RdapError, parse_whois};
use crate::whois43::{self, Whois43Error};
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_domain;

pub async fn whois(
    S(st): S<State>,
    ClientIp(visitor, _): ClientIp,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let name = parse_domain(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let upstream =
        || ApiError::Upstream("The registry did not answer in time. Retry shortly.".into());
    let reply = tokio::time::timeout(st.upstream_timeout, st.rdap.domain(&name))
        .await
        .map_err(|_| upstream())?;
    let tld = name.rsplit('.').next().unwrap_or_default();
    let no_service =
        || ApiError::NotFound(format!("No WHOIS or RDAP service is listed for .{tld}"));
    let missing = || ApiError::NotFound(format!("The registry has no record of {name}"));
    let v = match reply {
        Ok(v) => v,
        Err(RdapError::NotFound) => return Err(missing()),
        Err(RdapError::Upstream) => return Err(upstream()),
        // No RDAP for this top-level domain: ask the registry's WHOIS server instead.
        Err(RdapError::NoServer) => {
            let _mine = st
                .whois_visitors
                .claim(bucket(visitor))
                .ok_or(ApiError::CheckRunning)?;
            let found = tokio::time::timeout(
                st.upstream_timeout,
                whois43::lookup(st.whois43.as_ref(), &st.whois_referrals, &name),
            )
            .await
            .map_err(|_| upstream())?;
            let record = found.map_err(|e| match e {
                Whois43Error::NoServer => no_service(),
                Whois43Error::NotFound => missing(),
                Whois43Error::Upstream => upstream(),
            })?;
            return Ok(out.send(to_value(&record)?));
        }
    };
    Ok(out.send(to_value(&parse_whois(&name, &v))?))
}
