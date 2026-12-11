// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS leak test. The browser looks up random names under our zone; our authoritative
//! listener (`listener`) records which resolvers asked, per run token, for two minutes;
//! expired runs are deleted when the next run starts. Only resolver addresses are kept,
//! plus a keyed hash of the starting client's rate-limit bucket (never its address) so
//! one client cannot fill the store.

pub mod listener;
pub mod wire;

use hickory_resolver::proto::rr::Name;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a run's results are kept.
pub const TTL: Duration = Duration::from_secs(120);
/// Live runs at most; new runs are refused (503 busy) beyond this.
pub const MAX_RUNS: usize = 4096;
/// Resolvers kept per run; further ones only add to the query count.
pub const MAX_RESOLVERS: usize = 32;
/// Live runs one client (rate-limit bucket: an IPv4 address or IPv6 /64) may hold.
pub const MAX_RUNS_PER_CLIENT: usize = 4;

/// Why a run was not started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Every slot holds a live run.
    Full,
    /// This client already holds `MAX_RUNS_PER_CLIENT` live runs; the oldest frees its
    /// slot after `retry_after_s` seconds (at least 1).
    Yours { retry_after_s: u64 },
}

#[derive(Debug)]
struct Run {
    born: Instant,
    /// Keyed hash of the starting client's rate-limit bucket.
    client: u64,
    queries: u32,
    resolvers: Vec<(IpAddr, u32)>,
}

/// Runs by token.
#[derive(Debug, Default)]
pub struct LeakStore {
    runs: Mutex<HashMap<String, Run>>,
    /// This process's secret keys for the client hash.
    keys: std::hash::RandomState,
}

impl LeakStore {
    /// A new run's token for `client` (the caller's address). Expired runs are deleted
    /// first; refused when the store is full or this client holds too many live runs.
    pub fn register(&self, client: IpAddr, now: Instant) -> Result<String, Refused> {
        let mut runs = self.runs.lock().map_err(|_| Refused::Full)?;
        runs.retain(|_, r| live(r, now));
        if runs.len() >= MAX_RUNS {
            return Err(Refused::Full);
        }
        let client = self.keys.hash_one(crate::rate_limit::bucket(client));
        let mine: Vec<Instant> = runs
            .values()
            .filter(|r| r.client == client)
            .map(|r| r.born)
            .collect();
        if mine.len() >= MAX_RUNS_PER_CLIENT {
            let oldest = mine.iter().min().copied().unwrap_or(now);
            let left = TTL.saturating_sub(now.saturating_duration_since(oldest));
            return Err(Refused::Yours {
                retry_after_s: left.as_secs().max(1),
            });
        }
        let token = loop {
            let t = Self::fresh_token().ok_or(Refused::Full)?;
            if !runs.contains_key(&t) {
                break t;
            }
        };
        let run = Run {
            born: now,
            client,
            queries: 0,
            resolvers: Vec::new(),
        };
        runs.insert(token.clone(), run);
        Ok(token)
    }

    /// Notes one query from `ip` for `token`; false when the run is unknown or expired.
    pub fn record(&self, token: &str, ip: IpAddr, now: Instant) -> bool {
        let Ok(mut runs) = self.runs.lock() else {
            return false;
        };
        let Some(run) = runs.get_mut(token).filter(|r| live(r, now)) else {
            return false;
        };
        run.queries = run.queries.saturating_add(1);
        if let Some((_, n)) = run.resolvers.iter_mut().find(|(seen, _)| *seen == ip) {
            *n = n.saturating_add(1);
        } else if run.resolvers.len() < MAX_RESOLVERS {
            run.resolvers.push((ip, 1));
        }
        true
    }

    /// Queries received and resolvers (with their query counts) for a live run.
    pub fn read(&self, token: &str, now: Instant) -> Option<(u32, Vec<(IpAddr, u32)>)> {
        let runs = self.runs.lock().ok()?;
        let run = runs.get(token).filter(|r| live(r, now))?;
        Some((run.queries, run.resolvers.clone()))
    }

    /// 64 bits from the operating system's random source, as 16 lowercase hex digits.
    fn fresh_token() -> Option<String> {
        crate::random::text(16, b"0123456789abcdef").ok()
    }
}

fn live(run: &Run, now: Instant) -> bool {
    now.saturating_duration_since(run.born) <= TTL
}

/// The zone we answer for, our name server's name, and the runs.
#[derive(Debug)]
pub struct LeakZone {
    pub zone: Name,
    pub zone_text: String,
    pub ns: Name,
    pub store: LeakStore,
}

impl LeakZone {
    /// `zone` and `ns` must be valid domain names (checked in `config`).
    pub fn new(zone: &str, ns: &str) -> Option<LeakZone> {
        let fqdn = |n: &str| Name::from_ascii(format!("{}.", n.trim_end_matches('.'))).ok();
        Some(LeakZone {
            zone: fqdn(zone)?.to_lowercase(),
            zone_text: zone.trim_end_matches('.').to_ascii_lowercase(),
            ns: fqdn(ns)?.to_lowercase(),
            store: LeakStore::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    const ME: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 50));

    #[test]
    fn expired_runs_are_deleted_on_the_next_start() {
        let s = LeakStore::default();
        let now = Instant::now();
        let old = s.register(ME, now).unwrap();
        assert!(s.record(&old, ip("192.0.2.1"), now));
        let later = now + TTL + Duration::from_secs(1);
        s.register(ip("198.51.100.1"), later).unwrap();
        let runs = s.runs.lock().unwrap();
        assert!(!runs.contains_key(&old), "expired run still held");
        assert_eq!(runs.len(), 1);
    }

    #[test]
    fn one_client_is_capped_and_others_still_start() {
        let s = LeakStore::default();
        let now = Instant::now();
        for _ in 0..MAX_RUNS_PER_CLIENT {
            assert!(s.register(ME, now).is_ok());
        }
        // The oldest of the client's runs frees its slot when it expires.
        let later = now + Duration::from_secs(20);
        assert_eq!(
            s.register(ME, later),
            Err(Refused::Yours {
                retry_after_s: TTL.as_secs() - 20
            })
        );
        assert!(s.register(ip("198.51.100.1"), now).is_ok());
        // Once they expire the client may start again.
        assert!(s.register(ME, now + TTL + Duration::from_secs(1)).is_ok());
    }

    #[test]
    fn tokens_are_unique_hex_and_readable() {
        let s = LeakStore::default();
        let now = Instant::now();
        let a = s.register(ME, now).unwrap();
        let b = s.register(ME, now).unwrap();
        assert_ne!(a, b);
        assert!(shared::leak::parse_token(&a).is_some(), "{a}");
        assert_eq!(s.read(&a, now), Some((0, vec![])));
    }

    #[test]
    fn records_resolvers_with_counts() {
        let s = LeakStore::default();
        let now = Instant::now();
        let t = s.register(ME, now).unwrap();
        assert!(s.record(&t, ip("192.0.2.1"), now));
        assert!(s.record(&t, ip("192.0.2.1"), now));
        assert!(s.record(&t, ip("2001:db8::1"), now));
        assert!(!s.record("0000000000000000", ip("192.0.2.9"), now));
        let (queries, resolvers) = s.read(&t, now).unwrap();
        assert_eq!(queries, 3);
        assert_eq!(
            resolvers,
            vec![(ip("192.0.2.1"), 2), (ip("2001:db8::1"), 1)]
        );
    }

    #[test]
    fn runs_expire_and_resolvers_are_capped() {
        let s = LeakStore::default();
        let now = Instant::now();
        let t = s.register(ME, now).unwrap();
        for i in 0..40u8 {
            s.record(&t, IpAddr::from([192, 0, 2, i]), now);
        }
        let (queries, resolvers) = s.read(&t, now).unwrap();
        assert_eq!((queries, resolvers.len()), (40, MAX_RESOLVERS));
        let later = now + TTL + Duration::from_secs(1);
        assert_eq!(s.read(&t, later), None);
        assert!(!s.record(&t, ip("192.0.2.1"), later));
    }

    #[test]
    fn full_store_refuses_until_runs_expire() {
        let s = LeakStore::default();
        let now = Instant::now();
        let client = |i: usize| IpAddr::from([10, 0, (i >> 8) as u8, i as u8]);
        for i in 0..MAX_RUNS {
            assert!(s.register(client(i), now).is_ok());
        }
        assert_eq!(s.register(ip("198.51.100.1"), now), Err(Refused::Full));
        let later = now + TTL + Duration::from_secs(1);
        assert!(s.register(ip("198.51.100.1"), later).is_ok());
    }

    #[test]
    fn zone_names_are_lowercase_fqdns() {
        let z = LeakZone::new("Leak.Example.NET", "ns.example.net.").unwrap();
        assert_eq!(z.zone.to_string(), "leak.example.net.");
        assert_eq!(z.zone_text, "leak.example.net");
        assert_eq!(z.ns.to_string(), "ns.example.net.");
    }
}
