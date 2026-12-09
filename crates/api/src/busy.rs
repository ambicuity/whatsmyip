// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! One request in flight per visitor for the slow probe endpoints (MTR, resolver
//! comparison, censorship, blocklist), so one visitor cannot fill the server's slots.

use std::net::IpAddr;

/// Visitors (IPv6 by /64) with a request of one kind running: one each.
#[derive(Default)]
pub struct Visitors(std::sync::Mutex<std::collections::HashSet<IpAddr>>);

/// A visitor's running request; dropping it (finish, error, timeout, disconnect) frees it.
pub struct VisitorSlot {
    set: std::sync::Arc<Visitors>,
    key: IpAddr,
}

impl Visitors {
    /// Claims `key`; `None` when that visitor already has one running.
    pub fn claim(self: &std::sync::Arc<Self>, key: IpAddr) -> Option<VisitorSlot> {
        let mut set = self.0.lock().ok()?;
        set.insert(key).then(|| VisitorSlot {
            set: self.clone(),
            key,
        })
    }
}

impl Drop for VisitorSlot {
    fn drop(&mut self) {
        if let Ok(mut set) = self.set.0.lock() {
            set.remove(&self.key);
        }
    }
}
