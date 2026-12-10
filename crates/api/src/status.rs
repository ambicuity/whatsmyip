// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Service Status: the API records each UTC hour it runs (no addresses, no requests),
//! keeps 30 days, and reports 60 bars of 12 hours, its memory and its request rate. An
//! hour with no record is unknown (the API was not there to write it), never "down".

use crate::db::{Db, DbError};
use shared::api::{Status, StatusBar};
use std::sync::{Arc, Mutex};

/// Hours kept and shown (30 days).
pub const WINDOW_HOURS: i64 = 720;
/// Bars in the timeline, 12 hours each.
pub const BARS: usize = 60;
const BAR_HOURS: i64 = WINDOW_HOURS / BARS as i64;
/// How often the sampler writes the current hour.
pub const SAMPLE_EVERY: std::time::Duration = std::time::Duration::from_secs(600);

/// The current UTC hour since 1970.
pub fn now_hour() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| (d.as_secs() / 3600) as i64)
}

/// The current minute since 1970.
pub fn now_minute() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| (d.as_secs() / 60) as i64)
}

/// Counts every API request for the request rate (a number only, nothing about it).
pub async fn count_requests(
    axum::extract::State(st): axum::extract::State<crate::State>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    st.requests.count(now_minute());
    next.run(req).await
}

/// Writes the current hour now and every `SAMPLE_EVERY` (and deletes expired share links),
/// for as long as the process runs.
pub async fn sampler(db: Arc<Db>) {
    let mut tick = tokio::time::interval(SAMPLE_EVERY);
    loop {
        tick.tick().await;
        if let Err(e) = sample(&db, now_hour()).await {
            eprintln!("status sample failed: {e}");
        }
        let secs = now_hour().saturating_mul(3600);
        if let Err(e) = crate::reports::purge(&db, secs).await {
            eprintln!("report purge failed: {e}");
        }
    }
}

/// `YYYY-MM-DD HH:00` (UTC) for an hour since 1970.
pub fn hour_label(hour: i64) -> String {
    let secs = u64::try_from(hour.max(0)).unwrap_or(0) * 3600;
    format!(
        "{} {:02}:00",
        crate::geo::epoch_date(secs),
        hour.rem_euclid(24)
    )
}

/// Records inside the window ending at `now`, and the first of them.
fn in_window(hours: &[i64], now: i64) -> (Vec<i64>, Option<i64>) {
    let from = now - WINDOW_HOURS + 1;
    let kept: Vec<i64> = hours
        .iter()
        .copied()
        .filter(|h| (from..=now).contains(h))
        .collect();
    let first = kept.iter().copied().min();
    (kept, first)
}

/// Uptime % over the hours since the first record, hours up, hours since the first.
pub fn summary(hours: &[i64], now: i64) -> (Option<f64>, u32, u32) {
    let (kept, first) = in_window(hours, now);
    let Some(first) = first else {
        return (None, 0, 0);
    };
    let up = u32::try_from(kept.len()).unwrap_or(u32::MAX);
    let since = u32::try_from(now - first + 1).unwrap_or(u32::MAX);
    (Some(f64::from(up) * 100.0 / f64::from(since)), up, since)
}

/// 60 bars of 12 hours, oldest first.
pub fn bars(hours: &[i64], now: i64) -> Vec<StatusBar> {
    let (kept, first) = in_window(hours, now);
    let from = now - WINDOW_HOURS + 1;
    (0..BARS as i64)
        .map(|k| {
            let start = from + k * BAR_HOURS;
            let range = start..start + BAR_HOURS;
            let count = |f: &dyn Fn(i64) -> bool| range.clone().filter(|h| f(*h)).count();
            StatusBar {
                start: hour_label(start),
                hours_up: u8::try_from(kept.iter().filter(|h| range.contains(h)).count())
                    .unwrap_or(u8::MAX),
                hours: u8::try_from(count(&|h| first.is_some_and(|f| h >= f) && h <= now))
                    .unwrap_or(u8::MAX),
            }
        })
        .collect()
}

/// Resident bytes from `/proc/self/statm` (second field, in pages).
pub fn resident_bytes(statm: &str, page: u64) -> Option<u64> {
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    pages.checked_mul(page)
}

/// This process's resident memory; `None` where `/proc` does not exist.
pub fn memory() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    resident_bytes(&statm, 4096)
}

/// API requests counted per minute (minute = seconds since 1970 / 60).
#[derive(Debug, Default)]
pub struct Requests {
    inner: Mutex<Counts>,
}

#[derive(Debug, Default)]
struct Counts {
    /// The first minute anything was counted.
    first: Option<i64>,
    minute: i64,
    count: u64,
    /// The minute before `minute` that had requests, and how many.
    prev: Option<(i64, u64)>,
}

impl Requests {
    pub fn count(&self, minute: i64) {
        if let Ok(mut c) = self.inner.lock() {
            if c.first.is_none() {
                *c = Counts {
                    first: Some(minute),
                    minute,
                    ..Counts::default()
                };
            } else if c.minute != minute {
                c.prev = Some((c.minute, c.count));
                c.minute = minute;
                c.count = 0;
            }
            c.count = c.count.saturating_add(1);
        }
    }

    /// Requests per second over the minute before `minute`; `None` until a whole minute
    /// has passed since counting began.
    pub fn per_second(&self, minute: i64) -> Option<f64> {
        let c = self.inner.lock().ok()?;
        if c.first.is_none_or(|f| minute <= f) {
            return None;
        }
        let last = if c.minute == minute - 1 {
            c.count
        } else if c.minute == minute {
            c.prev
                .filter(|(m, _)| *m == minute - 1)
                .map_or(0, |(_, n)| n)
        } else {
            0
        };
        Some(last as f64 / 60.0)
    }
}

/// Writes this hour and drops hours older than the window.
pub async fn sample(db: &Arc<Db>, now: i64) -> Result<(), DbError> {
    db.call(move |c| {
        c.execute("INSERT OR IGNORE INTO samples(hour) VALUES (?1)", [now])?;
        c.execute("DELETE FROM samples WHERE hour <= ?1", [now - WINDOW_HOURS])
    })
    .await
    .map(|_| ())
}

/// The status report; history is empty without a database.
pub async fn read(db: Option<&Arc<Db>>, requests: &Requests, now: i64, minute: i64) -> Status {
    let hours = match db {
        Some(db) => db
            .call(move |c| {
                let mut q = c.prepare("SELECT hour FROM samples WHERE hour > ?1")?;
                let rows = q.query_map([now - WINDOW_HOURS], |r| r.get::<_, i64>(0))?;
                rows.collect::<Result<Vec<i64>, _>>()
            })
            .await
            .unwrap_or_default(),
        None => Vec::new(),
    };
    // The API is answering, so this hour is up even before the sampler writes it.
    let hours = if db.is_some() && !hours.contains(&now) {
        hours.into_iter().chain([now]).collect()
    } else {
        hours
    };
    let (uptime_pct, hours_up, hours_since_first) = summary(&hours, now);
    Status {
        uptime_pct,
        hours_up,
        hours_since_first,
        memory_bytes: memory(),
        requests_per_s: requests.per_second(minute),
        bars: if db.is_some() {
            bars(&hours, now)
        } else {
            Vec::new()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_cover_thirty_days_in_twelve_hour_steps() {
        let now = 500_000;
        let b = bars(&[], now);
        assert_eq!(b.len(), BARS);
        assert!(b.iter().all(|b| b.hours == 0 && b.hours_up == 0));
        assert_eq!(b[0].start, hour_label(now - WINDOW_HOURS + 1));
        // First record 30 hours ago, one hour missing since.
        let hours: Vec<i64> = (now - 29..=now).filter(|h| *h != now - 5).collect();
        let b = bars(&hours, now);
        let up: u32 = b.iter().map(|b| u32::from(b.hours_up)).sum();
        let total: u32 = b.iter().map(|b| u32::from(b.hours)).sum();
        assert_eq!((up, total), (29, 30));
        assert_eq!(b.last().unwrap().hours, 12);
        assert!(b[..BARS - 3].iter().all(|b| b.hours == 0));
    }

    #[test]
    fn uptime_counts_hours_since_the_first_record() {
        assert_eq!(summary(&[], 100), (None, 0, 0));
        let (pct, up, since) = summary(&[91, 92, 93, 95, 96, 97, 98, 99, 100], 100);
        assert_eq!((up, since), (9, 10));
        assert_eq!(pct, Some(90.0));
        // Older than the window is ignored.
        assert_eq!(summary(&[100 - WINDOW_HOURS], 100), (None, 0, 0));
    }

    #[test]
    fn hour_labels_are_utc() {
        assert_eq!(hour_label(0), "1970-01-01 00:00");
        assert_eq!(hour_label(493_157), "2026-04-05 05:00");
    }

    #[test]
    fn resident_memory_from_statm() {
        assert_eq!(
            resident_bytes("2000 300 100 1 0 50 0", 4096),
            Some(1_228_800)
        );
        assert_eq!(resident_bytes("garbage", 4096), None);
        assert_eq!(resident_bytes("", 4096), None);
    }

    #[tokio::test]
    async fn the_hour_being_served_counts_as_up_before_the_sampler_records_it() {
        // Seen live: 100% at 10:59, then 50% at 11:03 until the 10-minute sampler ran.
        let dir = std::env::temp_dir().join(format!("wmi-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Arc::new(Db::open(&dir).unwrap());
        let now = 500_000;
        sample(&db, now - 1).await.unwrap();
        let s = read(Some(&db), &Requests::default(), now, 0).await;
        assert_eq!(
            (s.uptime_pct, s.hours_up, s.hours_since_first),
            (Some(100.0), 2, 2)
        );
        assert_eq!(s.bars.last().map(|b| (b.hours_up, b.hours)), Some((2, 2)));
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn request_rate_is_the_last_full_minute() {
        let c = Requests::default();
        assert_eq!(c.per_second(10), None);
        for _ in 0..120 {
            c.count(10);
        }
        assert_eq!(c.per_second(10), None, "minute 10 is not over yet");
        c.count(11);
        assert_eq!(c.per_second(11), Some(2.0));
        assert_eq!(c.per_second(13), Some(0.0), "an idle minute reads zero");
    }
}
