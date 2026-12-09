// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Speed-test limits (PRODUCT.md): 25 MB per request, 200 MB per client per minute, shared
//! by downloads and uploads. The download data is one incompressible block made once and
//! served as zero-copy slices, so memory stays at one block however many tests run.

use crate::rate_limit::bucket;
use axum::body::Bytes;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Largest download or upload in one request.
pub const SPEED_MAX_REQUEST: u64 = 25_000_000;
/// Bytes one client may move per window (one full test).
pub const SPEED_BUDGET: u64 = 200_000_000;
/// The budget window.
pub const SPEED_WINDOW: Duration = Duration::from_secs(60);
/// Every request costs at least this much, so tiny requests cannot flood the server.
pub const SPEED_MIN_CHARGE: u64 = 64 * 1024;
/// The map is swept of finished windows once it holds this many clients.
const SWEEP_AT: usize = 10_000;

pub struct SpeedBudget {
    limit: u64,
    window: Duration,
    spent: Mutex<HashMap<IpAddr, (Instant, u64)>>,
}

impl SpeedBudget {
    pub fn new(limit: u64, window: Duration) -> Self {
        Self {
            limit,
            window,
            spent: Mutex::new(HashMap::new()),
        }
    }

    /// Charges `bytes` (at least the minimum) to `ip`'s window; `Err(seconds to wait)` when
    /// the charge would pass the budget, in which case nothing is charged.
    pub fn charge(&self, ip: IpAddr, bytes: u64, now: Instant) -> Result<(), u64> {
        let Ok(mut spent) = self.spent.lock() else {
            return Ok(()); // a poisoned lock must not take the service down
        };
        if spent.len() >= SWEEP_AT {
            let window = self.window;
            spent.retain(|_, (start, _)| now.duration_since(*start) < window);
        }
        let entry = spent.entry(bucket(ip)).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        let cost = bytes.max(SPEED_MIN_CHARGE);
        if entry.1.saturating_add(cost) > self.limit {
            let left = self.window.saturating_sub(now.duration_since(entry.0));
            return Err(left.as_secs().max(1));
        }
        entry.1 += cost;
        Ok(())
    }
}

impl Default for SpeedBudget {
    fn default() -> Self {
        Self::new(SPEED_BUDGET, SPEED_WINDOW)
    }
}

/// `SPEED_MAX_REQUEST` bytes from xorshift64*: every byte value, no repeating blocks.
fn make_block() -> Bytes {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let len = usize::try_from(SPEED_MAX_REQUEST).unwrap_or(usize::MAX);
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        out.extend_from_slice(&x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_le_bytes());
    }
    out.truncate(len);
    Bytes::from(out)
}

/// The first `n` bytes of the shared block (`n` already checked against the cap).
pub fn block(n: u64) -> Bytes {
    static BLOCK: OnceLock<Bytes> = OnceLock::new();
    let all = BLOCK.get_or_init(make_block);
    let n = usize::try_from(n).unwrap_or(all.len()).min(all.len());
    all.slice(0..n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_resets_and_refusal_charges_nothing() {
        let b = SpeedBudget::new(300_000, Duration::from_secs(60));
        let ip: IpAddr = "192.0.2.1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0]));
        let t = Instant::now();
        assert!(b.charge(ip, 150_000, t).is_ok());
        assert!(b.charge(ip, 200_000, t).is_err());
        assert!(
            b.charge(ip, 100_000, t).is_ok(),
            "the refused charge was not kept"
        );
        assert!(b.charge(ip, 150_000, t + Duration::from_secs(61)).is_ok());
    }
}
