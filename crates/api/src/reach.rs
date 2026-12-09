// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whether a website answers HTTPS from our server. The connection goes only to an address
//! the caller already checked is public (pinned, so DNS cannot redirect it), port 443,
//! no redirects followed, and the body is never read.

use crate::dns::BoxFut;
use shared::api::Reach as ReachResult;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

/// Longest wait for the response headers.
const WAIT: Duration = Duration::from_secs(5);

pub trait Reach: Send + Sync {
    /// `GET https://{domain}/` connecting to `ip` only.
    fn https<'a>(&'a self, domain: &'a str, ip: IpAddr) -> BoxFut<'a, ReachResult>;
}

/// Used when no network is configured: not measured.
pub struct NoReach;

impl Reach for NoReach {
    fn https<'a>(&'a self, _: &'a str, _: IpAddr) -> BoxFut<'a, ReachResult> {
        Box::pin(async {
            ReachResult {
                detail: "not measured".into(),
                ..ReachResult::default()
            }
        })
    }
}

pub struct ReqwestReach;

fn failure(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "could not connect or TLS failed"
    } else {
        "failed"
    }
}

impl Reach for ReqwestReach {
    fn https<'a>(&'a self, domain: &'a str, ip: IpAddr) -> BoxFut<'a, ReachResult> {
        Box::pin(async move {
            let client = reqwest::Client::builder()
                // A proxy would resolve the name itself and undo the pinning.
                .no_proxy()
                .resolve(domain, SocketAddr::new(ip, 443))
                .redirect(reqwest::redirect::Policy::none())
                .timeout(WAIT)
                .user_agent(concat!("whatsmyip-api/", env!("CARGO_PKG_VERSION")))
                .build();
            let Ok(client) = client else {
                return ReachResult {
                    detail: "failed".into(),
                    ..ReachResult::default()
                };
            };
            let start = Instant::now();
            match client.get(format!("https://{domain}/")).send().await {
                Ok(res) => ReachResult {
                    ok: true,
                    status: Some(res.status().as_u16()),
                    detail: format!("HTTP {}", res.status().as_u16()),
                    ms: Some(start.elapsed().as_secs_f64() * 1000.0),
                },
                Err(e) => ReachResult {
                    detail: failure(&e).into(),
                    ..ReachResult::default()
                },
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real network: `cargo test -p api real_reach -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_reach_pins_the_address() {
        let ip: IpAddr = "1.1.1.1".parse().unwrap();
        let r = ReqwestReach.https("one.one.one.one", ip).await;
        println!("{r:?}");
        assert!(r.ok && r.status.is_some());
        // The wrong address for the name: the certificate does not match.
        let r = ReqwestReach.https("www.google.com", ip).await;
        println!("{r:?}");
        assert!(!r.ok);
    }
}
