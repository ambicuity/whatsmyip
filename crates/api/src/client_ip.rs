// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The visitor's address. `X-Client-IP` is trusted only with the Worker's secret;
//! otherwise the first `X-Forwarded-For` value when the peer is a private address (Caddy,
//! through Docker's gateway), otherwise the socket peer. A public peer reached the API
//! directly, so its `X-Forwarded-For` is its own claim and is ignored.

use crate::ApiError;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::{HeaderMap, request::Parts};
use shared::validate::is_public;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// The resolved client address, put in request extensions by the rate-limit middleware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientIp(pub IpAddr);

/// Equal-length byte comparison that does not stop at the first difference.
fn same_secret(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    !expected.is_empty()
        && a.len() == b.len()
        && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn header_ip(headers: &HeaderMap, name: &str) -> Option<IpAddr> {
    let raw = headers.get(name)?.to_str().ok()?;
    raw.split(',').next()?.trim().parse().ok()
}

/// Applies the trust rules above.
pub fn resolve(headers: &HeaderMap, peer: Option<SocketAddr>, secret: Option<&str>) -> IpAddr {
    let trusted = match (
        secret,
        headers.get("x-origin-secret").and_then(|v| v.to_str().ok()),
    ) {
        (Some(expected), Some(given)) => same_secret(given, expected),
        _ => false,
    };
    let from_worker = trusted.then(|| header_ip(headers, "x-client-ip")).flatten();
    let via_proxy = peer.is_none_or(|p| !is_public(p.ip()));
    let forwarded = via_proxy
        .then(|| header_ip(headers, "x-forwarded-for"))
        .flatten();
    let ip = from_worker
        .or(forwarded)
        .or(peer.map(|p| p.ip()))
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// Reads the address resolved by the middleware; computes it if the middleware did not run.
impl FromRequestParts<crate::State> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &crate::State) -> Result<Self, ApiError> {
        if let Some(ip) = parts.extensions.get::<ClientIp>() {
            return Ok(*ip);
        }
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0);
        Ok(ClientIp(resolve(
            &parts.headers,
            peer,
            st.origin_secret.as_deref(),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_compare_needs_equal_non_empty_values() {
        assert!(same_secret("abc", "abc"));
        assert!(!same_secret("abd", "abc"));
        assert!(!same_secret("ab", "abc"));
        assert!(!same_secret("", ""));
    }

    #[test]
    fn mapped_v6_peer_is_reported_as_v4() {
        let peer: SocketAddr = "[::ffff:81.2.69.142]:1".parse().unwrap();
        assert_eq!(
            resolve(&HeaderMap::new(), Some(peer), None).to_string(),
            "81.2.69.142"
        );
    }
}
