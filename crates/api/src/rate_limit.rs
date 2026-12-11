// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Fixed-window rate limit: 60 requests per minute per client (IPv6 by /64).
//! Sets `X-RateLimit-Limit` and `X-RateLimit-Remaining`; 429 carries `Retry-After`.

use crate::client_ip::resolve;
use crate::{ApiError, State};
use axum::extract::{ConnectInfo, Request, State as S};
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Requests allowed per window (ARCHITECTURE.md).
pub const LIMIT: u32 = 60;
/// Window length.
pub const WINDOW: Duration = Duration::from_secs(60);
/// The map is swept of finished windows once it holds this many clients.
const SWEEP_AT: usize = 10_000;
/// Paths that are never counted.
const EXEMPT: [&str; 1] = ["/api/health"];
/// Speed-test paths are governed by the byte budget instead (a test sends ~70 requests).
const EXEMPT_PREFIX: &str = "/api/speed/";

pub struct Limiter {
    limit: u32,
    window: Duration,
    seen: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

/// IPv4 as is; IPv6 reduced to its /64, the smallest block one subscriber usually gets.
pub(crate) fn bucket(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

impl Limiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            limit,
            window,
            seen: Mutex::new(HashMap::new()),
        }
    }

    /// `Ok(remaining)` or `Err(seconds until the window ends)`.
    pub fn check(&self, ip: IpAddr, now: Instant) -> Result<u32, u64> {
        let Ok(mut seen) = self.seen.lock() else {
            return Ok(0); // a poisoned lock must not take the service down
        };
        if seen.len() >= SWEEP_AT {
            let window = self.window;
            seen.retain(|_, (start, _)| now.duration_since(*start) < window);
        }
        let entry = seen.entry(bucket(ip)).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        if entry.1 >= self.limit {
            let left = self.window.saturating_sub(now.duration_since(entry.0));
            return Err(left.as_secs().max(1));
        }
        entry.1 += 1;
        Ok(self.limit - entry.1)
    }

    pub fn limit(&self) -> u32 {
        self.limit
    }
}

/// Resolves the client address, counts the request and sets the headers.
pub async fn limit(S(st): S<State>, mut req: Request, next: Next) -> Response {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let client = resolve(req.headers(), peer, st.origin_secret.as_deref());
    req.extensions_mut().insert(client);
    let ip = client.ip();
    let path = req.uri().path();
    if EXEMPT.contains(&path) || path.starts_with(EXEMPT_PREFIX) {
        return next.run(req).await;
    }
    let (mut res, remaining) = match st.limiter.check(ip, Instant::now()) {
        Ok(left) => (next.run(req).await, left),
        Err(retry_after) => (ApiError::RateLimited { retry_after }.into_response(), 0),
    };
    let headers = res.headers_mut();
    headers.insert("x-ratelimit-limit", HeaderValue::from(st.limiter.limit()));
    headers.insert("x-ratelimit-remaining", HeaderValue::from(remaining));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_window_resets() {
        let l = Limiter::new(2, Duration::from_secs(60));
        let ip: IpAddr = "81.2.69.142".parse().unwrap();
        let t0 = Instant::now();
        assert_eq!(l.check(ip, t0), Ok(1));
        assert_eq!(l.check(ip, t0), Ok(0));
        assert_eq!(l.check(ip, t0 + Duration::from_secs(10)), Err(50));
        assert_eq!(l.check(ip, t0 + Duration::from_secs(60)), Ok(1));
    }
}
