// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Global Latency from the browser: timed `no-cors` GETs to each AWS region's public
//! DynamoDB `/ping` (nothing readable comes back, and no cookies go out). One warm-up
//! request opens the connection, then `TIMED` requests are measured. Regions run one
//! after another; nothing more is sent once the page closes.

use super::timed_get;
use shared::latency::Region;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Measured requests per region, after the warm-up.
pub const TIMED: usize = 3;
/// Longest wait for one request; a request cut off here counts as lost.
const WAIT_MS: i32 = 4_000;

/// One region's timings (`None` = lost); `None` overall once the page has closed.
pub async fn region(r: &Region, alive: &Arc<AtomicBool>) -> Option<Vec<Option<f64>>> {
    let url = shared::latency::url(r);
    let live = || alive.load(Ordering::Relaxed);
    if !live() {
        return None;
    }
    let _ = timed_get(&url, WAIT_MS).await;
    let mut samples = Vec::with_capacity(TIMED);
    for _ in 0..TIMED {
        if !live() {
            return None;
        }
        let t = timed_get(&url, WAIT_MS).await;
        samples.push(t.filter(|t| t.answered).map(|t| t.ms));
    }
    live().then_some(samples)
}
