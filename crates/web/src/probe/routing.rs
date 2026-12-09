// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Rule / Routing check: the address this site sees, the one the IPv4 host sees
//! directly, and the ones STUN reports, plus the Cloudflare data centre from
//! `/cdn-cgi/trace` (same origin). Any path that fails is left empty, never guessed.

use super::{stun, timing};
use crate::net::{get_json, get_text};
use shared::api::IpInfo;
use shared::connectivity::ipv4_origin;
use shared::routing::{PathCheck, trace_colo};
use shared::webrtc::{parse, public_ips};
use std::net::IpAddr;
use std::sync::atomic::AtomicBool;

/// How long STUN may gather for the check.
const STUN_MS: f64 = 4000.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoutingRun {
    pub check: PathCheck,
    pub colo: Option<String>,
    /// `nextHopProtocol` of the `/api/ip` request.
    pub protocol: Option<String>,
}

async fn seen_ip(url: &str) -> Option<IpAddr> {
    get_json::<IpInfo>(url).await.ok()?.ip.parse().ok()
}

async fn stun_ips(alive: &AtomicBool) -> Vec<IpAddr> {
    let got = stun::gather(STUN_MS, alive).await;
    let cands: Vec<_> = got.candidates.iter().filter_map(|l| parse(l)).collect();
    public_ips(&cands)
        .iter()
        .filter_map(|s| s.parse().ok())
        .collect()
}

/// Runs the paths one after another: the HTTP ones are quick, STUN is capped at 4 s.
pub async fn check(alive: &AtomicBool) -> RoutingRun {
    let via_cf = seen_ip("/api/ip").await;
    let host = web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .unwrap_or_default();
    let direct_v4 = match ipv4_origin(&host) {
        Some(origin) => seen_ip(&format!("{origin}/api/ip")).await,
        None => None,
    };
    let colo = get_text("/cdn-cgi/trace")
        .await
        .ok()
        .and_then(|t| trace_colo(&t));
    let stun = stun_ips(alive).await;
    RoutingRun {
        check: PathCheck {
            via_cf,
            direct_v4,
            stun,
        },
        colo,
        protocol: timing::protocol_of("/api/ip"),
    }
}
