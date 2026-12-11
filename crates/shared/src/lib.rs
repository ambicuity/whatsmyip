// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.11 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Types and logic shared by the website and the API.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod api;
pub mod batch;
pub mod browser;
pub mod catalogue;
pub mod censorship;
pub mod cli;
pub mod connectivity;
pub mod dnsbl;
pub mod format;
pub mod globe;
pub mod labels;
pub mod land;
pub mod latency;
pub mod leak;
pub mod macfacts;
pub mod mailhdr;
pub mod mtr;
pub mod netstats;
pub mod ports;
pub mod privacy;
pub mod report;
pub mod results;
pub mod route;
pub mod routing;
pub mod search;
pub mod settings;
pub mod snapshot;
pub mod subnet;
pub mod trackers;
pub mod validate;
pub mod webrtc;
