// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Results of tools the visitor ran, as the home page and Your IP Info summarise them.
//! Filled by the tool pages; absent until a tool has run in this visit.

use serde::{Deserialize, Serialize};

/// Speed Test result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedResult {
    pub down_mbps: f64,
    pub up_mbps: f64,
    pub ping_ms: f64,
    /// Throughput samples scaled to 0..1, oldest first, for the sparkline.
    pub samples: Vec<f64>,
}

/// WebRTC and DNS leak results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeakResult {
    /// Whether WebRTC exposed an address other than the public one.
    pub webrtc_leak: bool,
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
}

/// Security Checklist, Persona and blocklist summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SecuritySummary {
    pub percent: u8,
    pub archetype: String,
    /// (listed, checked) blocklists.
    pub blocklists: Option<(u32, u32)>,
}
