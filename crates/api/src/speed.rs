// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Speed-test limits (PRODUCT.md): 25 MB per request, 200 MB per client per minute, shared
//! by downloads and uploads, and 3 GB per minute for all clients together. The download data is one incompressible block made once and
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
/// Bytes all clients together may move per window (about 400 Mbit/s, 15 full tests).
pub const SPEED_SERVER_BUDGET: u64 = 3_000_000_000;
/// The budget window.
pub const SPEED_WINDOW: Duration = Duration::from_secs(60);
/// Every request costs at least this much, so tiny requests cannot flood the server.
pub const SPEED_MIN_CHARGE: u64 = 64 * 1024;
/// The map is swept of finished windows once it holds this many clients.
const SWEEP_AT: usize = 10_000;

/// Why a charge was refused, with the seconds until its window ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// This client spent its own budget.
    Client(u64),
    /// All clients together spent the server's budget.
    Server(u64),
}

#[derive(Default)]
struct Spent {
    clients: HashMap<IpAddr, (Instant, u64)>,
    server: Option<(Instant, u64)>,
}

pub struct SpeedBudget {
    limit: u64,
    server_limit: u64,
    window: Duration,
    spent: Mutex<Spent>,
}

/// Whole seconds left in a window that began at `start`, rounded up, at least 1.
fn secs_left(window: Duration, start: Instant, now: Instant) -> u64 {
    let left = window.saturating_sub(now.duration_since(start));
    left.as_millis()
        .div_ceil(1000)
        .try_into()
        .unwrap_or(u64::MAX)
        .max(1)
}

/// The window's `(start, spent)`, restarted when it has ended.
fn current(slot: (Instant, u64), window: Duration, now: Instant) -> (Instant, u64) {
    if now.duration_since(slot.0) >= window {
        (now, 0)
    } else {
        slot
    }
}

impl SpeedBudget {
    pub fn new(limit: u64, window: Duration) -> Self {
        Self {
            limit,
            server_limit: SPEED_SERVER_BUDGET,
            window,
            spent: Mutex::new(Spent::default()),
        }
    }

    /// The same budget with another limit for all clients together.
    pub fn with_server_limit(self, server_limit: u64) -> Self {
        Self {
            server_limit,
            ..self
        }
    }

    /// Charges `bytes` (at least the minimum) to `ip`'s window and the server's; when either
    /// would pass its budget nothing is charged and the refusal says which.
    pub fn charge(&self, ip: IpAddr, bytes: u64, now: Instant) -> Result<(), Refusal> {
        let Ok(mut spent) = self.spent.lock() else {
            return Ok(()); // a poisoned lock must not take the service down
        };
        let window = self.window;
        if spent.clients.len() >= SWEEP_AT {
            spent
                .clients
                .retain(|_, (start, _)| now.duration_since(*start) < window);
        }
        let key = bucket(ip);
        let client = current(
            spent.clients.get(&key).copied().unwrap_or((now, 0)),
            window,
            now,
        );
        let server = current(spent.server.unwrap_or((now, 0)), window, now);
        let cost = bytes.max(SPEED_MIN_CHARGE);
        if client.1.saturating_add(cost) > self.limit {
            return Err(Refusal::Client(
                window
                    .saturating_sub(now.duration_since(client.0))
                    .as_secs()
                    .max(1),
            ));
        }
        if server.1.saturating_add(cost) > self.server_limit {
            return Err(Refusal::Server(secs_left(window, server.0, now)));
        }
        spent.clients.insert(key, (client.0, client.1 + cost));
        spent.server = Some((server.0, server.1 + cost));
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

    #[test]
    fn server_cap_refuses_every_client_until_its_window_ends() {
        let b = SpeedBudget::new(300_000, Duration::from_secs(60)).with_server_limit(400_000);
        let (one, two): (IpAddr, IpAddr) = ([192, 0, 2, 1].into(), [192, 0, 2, 2].into());
        let t = Instant::now();
        assert_eq!(b.charge(one, 250_000, t), Ok(()));
        assert_eq!(b.charge(two, 250_000, t), Err(Refusal::Server(60)));
        assert_eq!(
            b.charge(two, 150_000, t),
            Ok(()),
            "the refused charge was not kept"
        );
        let later = t + Duration::from_secs(61);
        assert_eq!(b.charge(two, 250_000, later), Ok(()));
    }
}
