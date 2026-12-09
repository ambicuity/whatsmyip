// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Results of tools the visitor ran, as the home page and Your IP Info summarise them.
//! Filled by the tool pages; absent until a tool has run in this visit.

use crate::netstats::LatencyStats;
use serde::{Deserialize, Serialize};

/// Speed Test result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedResult {
    pub down_mbps: f64,
    pub up_mbps: f64,
    pub ping_ms: f64,
    /// Throughput samples scaled to 0..1, oldest first, for the sparkline.
    pub samples: Vec<f64>,
    #[serde(default)]
    pub jitter_ms: Option<f64>,
    /// Share of latency probes that got no answer, 0–100.
    #[serde(default)]
    pub loss_pct: Option<f64>,
    /// Bufferbloat grade (`A+` … `F`).
    #[serde(default)]
    pub bufferbloat: Option<String>,
    /// Host name of the server the test ran against.
    #[serde(default)]
    pub server: Option<String>,
}

/// Connectivity Test result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnResult {
    pub v4: Option<String>,
    pub v6: Option<String>,
    /// Round trips to the API.
    pub rtt: LatencyStats,
    pub handshake_ms: Option<f64>,
    pub dns_ms: Option<f64>,
    /// Resource Timing `nextHopProtocol` (`h2`, `h3`, `http/1.1`).
    pub protocol: Option<String>,
    /// Whether STUN over UDP answered; `None` when it could not be tried.
    pub udp: Option<bool>,
    /// (answered, tried) endpoints: main host, IPv4 host, STUN.
    pub reachable: (u8, u8),
}

/// WebRTC and DNS leak results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakResult {
    /// Whether WebRTC exposed an address other than the public one; `None` until the
    /// WebRTC test runs (the DNS leak test can run alone). Older snapshots hold a bool,
    /// which still reads.
    pub webrtc_leak: Option<bool>,
    pub local_ip: Option<String>,
    /// DNS resolvers seen, with a short description; `None` until the DNS leak test runs.
    pub dns_servers: Option<(usize, String)>,
    pub dns_leaks: Option<usize>,
}

/// One measured edge for Global Latency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EdgeLatency {
    pub code: String,
    pub ms: f64,
    pub lat: f64,
    pub lng: f64,
    /// Mean change between consecutive timings; absent in older results.
    #[serde(default)]
    pub jitter_ms: Option<f64>,
    /// Requests that failed, in percent; absent in older results.
    #[serde(default)]
    pub loss_pct: Option<f64>,
    #[serde(default)]
    pub city: Option<String>,
}

/// Security Checklist, Persona and blocklist summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SecuritySummary {
    pub percent: u8,
    pub archetype: String,
    /// (clean, answered) blocklists: lists that did not answer are not counted.
    pub blocklists: Option<(u32, u32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_edge_latency_still_reads() {
        let e: EdgeLatency =
            serde_json::from_str(r#"{"code":"FRA","ms":12.0,"lat":50.0,"lng":8.5}"#).unwrap();
        assert_eq!((e.jitter_ms, e.loss_pct, e.city), (None, None, None));
    }
}
