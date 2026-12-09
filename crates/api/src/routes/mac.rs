// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/mac/{mac}`: the vendor registered for the address's prefix.

use super::to_value;
use crate::format::Out;
use crate::{ApiError, State};
use axum::extract::{Path, State as S};
use axum::response::Response;
use shared::api::MacVendor;
use shared::validate::parse_mac;

/// Bit 1 of the first byte: set on randomised and other locally administered addresses.
const LOCAL_BIT: u8 = 0x02;

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub async fn vendor(
    S(st): S<State>,
    Path(raw): Path<String>,
    out: Out,
) -> Result<Response, ApiError> {
    let mac = parse_mac(&raw).map_err(|e| ApiError::InvalidInput(e.to_string()))?;
    if mac[0] & LOCAL_BIT != 0 {
        return Err(ApiError::NotFound(
            "Locally administered address (randomised); no vendor is registered for it".into(),
        ));
    }
    let prefix = hex(&mac[..3]);
    let (vendor, address) = st
        .oui
        .vendor(mac)
        .ok_or_else(|| ApiError::NotFound(format!("No vendor is registered for {prefix}")))?;
    let body = MacVendor {
        mac: hex(&mac),
        prefix,
        vendor: vendor.to_string(),
        address: address.map(str::to_string),
    };
    Ok(out.send(to_value(&body)?))
}
