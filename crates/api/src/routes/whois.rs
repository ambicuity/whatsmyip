// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/whois/{domain}`: registry data over RDAP.

use super::to_value;
use crate::format::Out;
use crate::rdap::{RdapError, parse_whois};
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_domain;

pub async fn whois(
    S(st): S<State>,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let name = parse_domain(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let upstream =
        || ApiError::Upstream("The registry (RDAP) did not answer in time. Retry shortly.".into());
    let reply = tokio::time::timeout(st.upstream_timeout, st.rdap.domain(&name))
        .await
        .map_err(|_| upstream())?;
    let tld = name.rsplit('.').next().unwrap_or_default();
    let v = reply.map_err(|e| match e {
        RdapError::NotFound => ApiError::NotFound(format!("The registry has no record of {name}")),
        RdapError::NoServer => ApiError::NotFound(format!("No RDAP service is listed for .{tld}")),
        RdapError::Upstream => upstream(),
    })?;
    Ok(out.send(to_value(&parse_whois(&name, &v))?))
}
