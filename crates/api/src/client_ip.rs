// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The visitor's address and how it was established. `X-Client-IP` is trusted only with the
//! Worker's secret; otherwise the last `X-Forwarded-For` value (the one the nearest proxy,
//! Caddy, appended) when the peer is a private address; otherwise the socket peer. A public
//! peer reached the API directly, so its `X-Forwarded-For` is its own claim and is ignored.
//! Only [`Source::Worker`] is proof of who the visitor is; Port Check requires it.

use crate::ApiError;
use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::{HeaderMap, request::Parts};
use shared::validate::is_public;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// How the address was established.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `X-Client-IP` from the Worker, authenticated by the origin secret.
    Worker,
    /// The last `X-Forwarded-For` value, from a private peer (the reverse proxy).
    Forwarded,
    /// The socket peer itself.
    Peer,
}

/// The resolved client address, put in request extensions by the rate-limit middleware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientIp(pub IpAddr, pub Source);

impl ClientIp {
    pub fn ip(self) -> IpAddr {
        self.0
    }
}

/// Equal-length byte comparison that does not stop at the first difference.
fn same_secret(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    !expected.is_empty()
        && a.len() == b.len()
        && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `X-Client-IP`: exactly one address (the Worker sends one).
fn worker_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let raw = headers.get("x-client-ip")?.to_str().ok()?;
    raw.trim().parse().ok()
}

/// The last value over every `X-Forwarded-For` line. An unreadable last value gives `None`:
/// falling back to an earlier value would trust what the client wrote.
fn last_forwarded(headers: &HeaderMap) -> Option<IpAddr> {
    let last_line = headers.get_all("x-forwarded-for").iter().next_back()?;
    let raw = last_line.to_str().ok()?;
    raw.rsplit(',').next()?.trim().parse().ok()
}

fn unmap(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// Applies the trust rules above.
pub fn resolve(headers: &HeaderMap, peer: Option<SocketAddr>, secret: Option<&str>) -> ClientIp {
    let trusted = match (
        secret,
        headers.get("x-origin-secret").and_then(|v| v.to_str().ok()),
    ) {
        (Some(expected), Some(given)) => same_secret(given, expected),
        _ => false,
    };
    if let Some(ip) = trusted.then(|| worker_ip(headers)).flatten() {
        return ClientIp(unmap(ip), Source::Worker);
    }
    let via_proxy = peer.is_none_or(|p| !is_public(p.ip()));
    if let Some(ip) = via_proxy.then(|| last_forwarded(headers)).flatten() {
        return ClientIp(unmap(ip), Source::Forwarded);
    }
    let ip = peer.map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |p| p.ip());
    ClientIp(unmap(ip), Source::Peer)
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
        Ok(resolve(&parts.headers, peer, st.origin_secret.as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";
    const PRIVATE_PEER: &str = "172.18.0.2:40000";

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(*k, HeaderValue::from_static(v));
        }
        h
    }

    fn from(pairs: &[(&'static str, &'static str)], peer: &str) -> ClientIp {
        resolve(&headers(pairs), Some(peer.parse().unwrap()), Some(SECRET))
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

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
            resolve(&HeaderMap::new(), Some(peer), None),
            ClientIp(ip("81.2.69.142"), Source::Peer)
        );
    }

    #[test]
    fn the_worker_address_needs_the_secret() {
        let worker = [("x-origin-secret", SECRET), ("x-client-ip", "81.2.69.142")];
        assert_eq!(
            from(&worker, PRIVATE_PEER),
            ClientIp(ip("81.2.69.142"), Source::Worker)
        );
        let wrong = [("x-origin-secret", "guess"), ("x-client-ip", "81.2.69.142")];
        assert_eq!(from(&wrong, PRIVATE_PEER).1, Source::Peer);
        let none = resolve(&headers(&worker), Some(PRIVATE_PEER.parse().unwrap()), None);
        assert_eq!(
            none.1,
            Source::Peer,
            "no secret configured: never the Worker"
        );
        let two = [
            ("x-origin-secret", SECRET),
            ("x-client-ip", "8.8.8.8, 81.2.69.142"),
        ];
        assert_ne!(from(&two, PRIVATE_PEER).1, Source::Worker);
    }

    #[test]
    fn forwarded_for_uses_the_rightmost_value() {
        let one = [("x-forwarded-for", "81.2.69.142")];
        assert_eq!(
            from(&one, PRIVATE_PEER),
            ClientIp(ip("81.2.69.142"), Source::Forwarded)
        );
        let chain = [("x-forwarded-for", "8.8.8.8, 1.1.1.1,81.2.69.142")];
        assert_eq!(from(&chain, PRIVATE_PEER).0, ip("81.2.69.142"));
        let lines = [
            ("x-forwarded-for", "8.8.8.8"),
            ("x-forwarded-for", "9.9.9.9, 81.2.69.142"),
        ];
        assert_eq!(from(&lines, PRIVATE_PEER).0, ip("81.2.69.142"));
    }

    #[test]
    fn an_unreadable_last_value_never_falls_back_to_an_earlier_one() {
        let bad = [("x-forwarded-for", "81.2.69.142, nonsense")];
        assert_eq!(
            from(&bad, PRIVATE_PEER),
            ClientIp(ip("172.18.0.2"), Source::Peer)
        );
    }

    #[test]
    fn a_public_peer_ignores_forwarded_for() {
        let claim = [("x-forwarded-for", "8.8.8.8")];
        assert_eq!(
            from(&claim, "81.2.69.142:5000"),
            ClientIp(ip("81.2.69.142"), Source::Peer)
        );
    }
}
