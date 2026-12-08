// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/asn/{asn}`: name and prefix counts from GeoLite2-ASN.

use super::to_value;
use crate::format::Out;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::validate::parse_asn;

pub async fn profile(
    S(st): S<State>,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let n = parse_asn(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    let profile = st
        .geo
        .asn_profile(n)
        .ok_or_else(|| ApiError::NotFound(format!("No networks announced by AS{n} in GeoLite2")))?;
    Ok(out.send(to_value(&profile)?))
}
