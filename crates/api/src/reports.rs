// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Share links: reports the visitor chose to share (masked in the browser first), kept
//! in SQLite until their expiry (30 days at most). Nothing about the creator is stored;
//! the hourly create quota keys on a keyed hash of the rate-limit bucket, in memory.

use crate::db::{Db, DbError};
use crate::geo::epoch_date;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Largest report body accepted.
pub const MAX_BODY: usize = 64 * 1024;
/// Reports one client may create per hour.
pub const PER_CLIENT_PER_HOUR: usize = 10;
/// Live reports at most; new ones are refused (503 busy) beyond this.
pub const MAX_LIVE: i64 = 20_000;
/// Total bytes of live reports kept at once (about 4,000 full-size reports).
pub const MAX_LIVE_BYTES: i64 = 256 * 1024 * 1024;
const HOUR: Duration = Duration::from_secs(3600);
/// Clients tracked by the quota; past this the oldest hour's entries are dropped.
const CLIENTS_TRACKED: usize = 100_000;
/// Fresh ids tried before giving up (a clash is already one in 2^60).
const ID_TRIES: usize = 5;
const ID_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Per-client creates in the last hour.
#[derive(Debug, Default)]
pub struct Quota {
    keys: RandomState,
    seen: Mutex<HashMap<u64, Vec<Instant>>>,
}

impl Quota {
    /// Counts a create for `client`; false when it already made `PER_CLIENT_PER_HOUR`.
    pub fn take(&self, client: IpAddr, now: Instant) -> bool {
        let key = self.keys.hash_one(crate::rate_limit::bucket(client));
        let Ok(mut seen) = self.seen.lock() else {
            return false;
        };
        if seen.len() >= CLIENTS_TRACKED {
            seen.retain(|_, t| t.iter().any(|t| now.saturating_duration_since(*t) < HOUR));
        }
        let times = seen.entry(key).or_default();
        times.retain(|t| now.saturating_duration_since(*t) < HOUR);
        if times.len() >= PER_CLIENT_PER_HOUR {
            return false;
        }
        times.push(now);
        true
    }
}

/// Why a report was not stored.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    Full,
    Db,
}

impl From<DbError> for Refused {
    fn from(_: DbError) -> Self {
        Refused::Db
    }
}

/// A fresh id of `shared::report::ID_LEN` letters and digits (about 60 bits from SipHash
/// under this process's secret random keys).
pub fn fresh_id() -> String {
    let mut h = RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.write_u128(nanos);
    let (mut a, mut b) = (h.finish(), RandomState::new().build_hasher().finish());
    (0..shared::report::ID_LEN)
        .map(|i| {
            let n = if i % 2 == 0 { &mut a } else { &mut b };
            let c = ID_CHARS[(*n % ID_CHARS.len() as u64) as usize];
            *n /= ID_CHARS.len() as u64;
            char::from(c)
        })
        .collect()
}

/// `YYYY-MM-DDTHH:MM:SSZ` for seconds since 1970.
pub fn rfc3339(secs: u64) -> String {
    let day = secs % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        epoch_date(secs),
        day / 3600,
        day % 3600 / 60,
        day % 60
    )
}

/// Room for one more report of `adding` bytes beside `live` reports totalling `bytes`.
fn has_room(live: i64, bytes: i64, adding: usize) -> bool {
    let adding = i64::try_from(adding).unwrap_or(i64::MAX);
    live < MAX_LIVE && bytes.saturating_add(adding) <= MAX_LIVE_BYTES
}

/// Deletes expired reports, refuses when full, stores `body` under a new id.
pub async fn store(db: &Arc<Db>, body: String, expires: i64, now: i64) -> Result<String, Refused> {
    db.call(move |c| {
        c.execute("DELETE FROM reports WHERE expires <= ?1", [now])?;
        let (live, bytes): (i64, i64) = c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(LENGTH(CAST(body AS BLOB))), 0) FROM reports",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if !has_room(live, bytes, body.len()) {
            return Ok(None);
        }
        for _ in 0..ID_TRIES {
            let id = fresh_id();
            let added = c.execute(
                "INSERT OR IGNORE INTO reports(id, body, expires) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, body, expires],
            )?;
            if added == 1 {
                return Ok(Some(id));
            }
        }
        Err(rusqlite::Error::QueryReturnedNoRows)
    })
    .await?
    .ok_or(Refused::Full)
}

/// A live report's JSON.
pub async fn fetch(db: &Arc<Db>, id: String, now: i64) -> Result<Option<String>, DbError> {
    db.call(move |c| {
        let mut q = c.prepare("SELECT body FROM reports WHERE id = ?1 AND expires > ?2")?;
        let mut rows = q.query(rusqlite::params![id, now])?;
        rows.next()?.map(|r| r.get(0)).transpose()
    })
    .await
}

/// Deletes expired reports (called hourly by the status sampler too).
pub async fn purge(db: &Arc<Db>, now: i64) -> Result<(), DbError> {
    db.call(move |c| c.execute("DELETE FROM reports WHERE expires <= ?1", [now]))
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_has_room_until_the_count_or_byte_budget_is_spent() {
        assert!(has_room(0, 0, MAX_BODY));
        assert!(!has_room(MAX_LIVE, 0, 1), "count cap");
        assert!(has_room(1, MAX_LIVE_BYTES - 10, 10));
        assert!(!has_room(1, MAX_LIVE_BYTES - 10, 11), "byte cap");
    }

    #[test]
    fn ids_are_valid_and_differ() {
        let a = fresh_id();
        let b = fresh_id();
        assert!(shared::report::parse_id(&a).is_some(), "{a}");
        assert_ne!(a, b);
    }

    #[test]
    fn rfc3339_utc() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_775_365_261), "2026-04-05T05:01:01Z");
    }

    #[test]
    fn quota_per_client_per_hour() {
        let q = Quota::default();
        let now = Instant::now();
        let me: IpAddr = "192.0.2.1".parse().unwrap();
        for _ in 0..PER_CLIENT_PER_HOUR {
            assert!(q.take(me, now));
        }
        assert!(!q.take(me, now));
        assert!(q.take("192.0.2.2".parse().unwrap(), now));
        assert!(q.take(me, now + HOUR));
    }
}
