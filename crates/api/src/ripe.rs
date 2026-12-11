// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Announced prefixes of an AS, from RIPEstat, asked only when a visitor runs ASN Profile
//! Lookup. Only the AS number is sent. Answers are cached for an hour; a slow answer keeps
//! being fetched in the background so the next lookup has it; at most [`SLOTS`] fetches run
//! at once and one per AS.

use crate::dns::BoxFut;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, watch};

pub const RIPE_URL: &str = "https://stat.ripe.net/data/announced-prefixes/data.json";
/// How long a lookup waits for RIPEstat before answering without the counts.
pub const RIPE_WAIT: Duration = Duration::from_secs(7);
/// Longest one background fetch may take (the largest networks take about 8 s).
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(25);
/// The largest network's answer is under 3 MB.
const MAX_REPLY: usize = 16 * 1024 * 1024;
pub const TTL: Duration = Duration::from_secs(60 * 60);
pub const MAX_ENTRIES: usize = 2_000;
pub const SLOTS: usize = 4;

/// `(IPv4 prefixes, IPv6 prefixes)` announced now.
pub type Counts = (u32, u32);

/// One question to RIPEstat.
pub trait Announced: Send + Sync {
    fn fetch<'a>(&'a self, asn: u32) -> BoxFut<'a, Option<Counts>>;
}

/// No network: never an answer. Tests and local runs.
pub struct NoRipe;

impl Announced for NoRipe {
    fn fetch<'a>(&'a self, _: u32) -> BoxFut<'a, Option<Counts>> {
        Box::pin(async { None })
    }
}

/// The counts in a RIPEstat `announced-prefixes` answer; `None` unless its status is "ok".
pub fn parse_counts(v: &Value) -> Option<Counts> {
    if v.get("status")?.as_str()? != "ok" {
        return None;
    }
    let prefixes = v.get("data")?.get("prefixes")?.as_array()?;
    let (mut v4, mut v6) = (0u32, 0u32);
    for p in prefixes.iter().filter_map(|p| p.get("prefix")?.as_str()) {
        if p.contains(':') {
            v6 = v6.saturating_add(1);
        } else {
            v4 = v4.saturating_add(1);
        }
    }
    Some((v4, v6))
}

/// RIPEstat over HTTPS: no redirects, capped reply, the current hour only (the default
/// two-week window takes several times longer for large networks).
pub struct RipeStat {
    client: reqwest::Client,
}

impl RipeStat {
    pub fn new() -> Result<RipeStat, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .user_agent(concat!("whatsmyip-api/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(RipeStat { client })
    }

    async fn get(&self, asn: u32) -> Option<Counts> {
        // Every part is digits, '-', ':' or a fixed word: nothing needs escaping.
        let hour = crate::status::hour_label(crate::status::now_hour()).replace(' ', "T");
        let url = format!(
            "{RIPE_URL}?resource=AS{asn}&starttime={hour}&endtime={hour}&sourceapp=whatsmyip"
        );
        let mut res = self.client.get(&url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.ok()? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_REPLY {
                return None;
            }
        }
        parse_counts(&serde_json::from_slice(&body).ok()?)
    }
}

impl Announced for RipeStat {
    fn fetch<'a>(&'a self, asn: u32) -> BoxFut<'a, Option<Counts>> {
        Box::pin(self.get(asn))
    }
}

type Flight = watch::Receiver<Option<Option<Counts>>>;

/// Cache, in-flight fetches and slots around an [`Announced`] source.
pub struct Ripe {
    source: Arc<dyn Announced>,
    cache: Mutex<HashMap<u32, (Counts, Instant)>>,
    flights: Mutex<HashMap<u32, Flight>>,
    slots: Arc<Semaphore>,
    wait: Duration,
    fetch_timeout: Duration,
}

impl Ripe {
    pub fn new(source: Arc<dyn Announced>) -> Ripe {
        Self::with_waits(source, RIPE_WAIT, FETCH_TIMEOUT)
    }

    pub fn with_waits(source: Arc<dyn Announced>, wait: Duration, fetch_timeout: Duration) -> Ripe {
        Ripe {
            source,
            cache: Mutex::new(HashMap::new()),
            flights: Mutex::new(HashMap::new()),
            slots: Arc::new(Semaphore::new(SLOTS)),
            wait,
            fetch_timeout,
        }
    }

    fn cached(&self, asn: u32, now: Instant) -> Option<Counts> {
        let cache = self.cache.lock().ok()?;
        let (counts, at) = cache.get(&asn)?;
        (now.saturating_duration_since(*at) < TTL).then_some(*counts)
    }

    fn remember(&self, asn: u32, counts: Counts, now: Instant) {
        let Ok(mut cache) = self.cache.lock() else {
            return;
        };
        if cache.len() >= MAX_ENTRIES && !cache.contains_key(&asn) {
            let oldest = cache.iter().min_by_key(|(_, (_, at))| *at).map(|(k, _)| *k);
            if let Some(k) = oldest {
                cache.remove(&k);
            }
        }
        cache.insert(asn, (counts, now));
    }

    /// The fetch for `asn` already running, or a new one; `None` when every slot is busy.
    fn flight(self: &Arc<Self>, asn: u32) -> Option<Flight> {
        let mut flights = self.flights.lock().ok()?;
        if let Some(rx) = flights.get(&asn) {
            return Some(rx.clone());
        }
        let permit = self.slots.clone().try_acquire_owned().ok()?;
        let (tx, rx) = watch::channel(None);
        flights.insert(asn, rx.clone());
        let me = self.clone();
        tokio::spawn(async move {
            let got = tokio::time::timeout(me.fetch_timeout, me.source.fetch(asn))
                .await
                .ok()
                .flatten();
            if let Some(c) = got {
                me.remember(asn, c, Instant::now());
            }
            if let Ok(mut flights) = me.flights.lock() {
                flights.remove(&asn);
            }
            drop(permit);
            let _ = tx.send(Some(got));
        });
        Some(rx)
    }

    /// The counts for `asn`: cached, or fetched within the wait, else `None`.
    pub async fn counts(self: &Arc<Self>, asn: u32) -> Option<Counts> {
        if let Some(c) = self.cached(asn, Instant::now()) {
            return Some(c);
        }
        let mut rx = self.flight(asn)?;
        let answered = tokio::time::timeout(self.wait, rx.wait_for(Option::is_some)).await;
        answered.ok()?.ok().and_then(|v| *v).flatten()
    }

    pub fn len(&self) -> usize {
        self.cache.lock().map_or(0, |c| c.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Answers `(asn, asn * 2)` after `delay`, counting the questions.
    struct Fake {
        delay: Duration,
        asked: AtomicUsize,
    }

    impl Fake {
        fn new(delay_ms: u64) -> Arc<Fake> {
            Arc::new(Fake {
                delay: Duration::from_millis(delay_ms),
                asked: AtomicUsize::new(0),
            })
        }
    }

    impl Announced for Fake {
        fn fetch<'a>(&'a self, asn: u32) -> BoxFut<'a, Option<Counts>> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                tokio::time::sleep(self.delay).await;
                Some((asn, asn * 2))
            })
        }
    }

    fn ripe(source: Arc<Fake>, wait_ms: u64) -> Arc<Ripe> {
        Arc::new(Ripe::with_waits(
            source,
            Duration::from_millis(wait_ms),
            Duration::from_secs(5),
        ))
    }

    #[test]
    fn counts_v4_and_v6_prefixes_of_an_ok_answer() {
        let ok = serde_json::json!({"status": "ok", "data": {"prefixes": [
            {"prefix": "193.0.0.0/21"}, {"prefix": "2001:67c:2e8::/48"}, {"prefix": "193.0.10.0/23"}, {"x": 1}
        ]}});
        assert_eq!(parse_counts(&ok), Some((2, 1)));
        let none = serde_json::json!({"status": "ok", "data": {"prefixes": []}});
        assert_eq!(
            parse_counts(&none),
            Some((0, 0)),
            "announces nothing: zero, not unknown"
        );
        for bad in [
            serde_json::json!({"status": "error", "data": {"prefixes": []}}),
            serde_json::json!({"status": "ok"}),
            serde_json::json!({"data": {"prefixes": []}}),
            serde_json::json!("nonsense"),
        ] {
            assert_eq!(parse_counts(&bad), None, "{bad}");
        }
    }

    #[tokio::test]
    async fn a_quick_answer_is_returned_and_cached() {
        let src = Fake::new(10);
        let r = ripe(src.clone(), 500);
        assert_eq!(r.counts(3333).await, Some((3333, 6666)));
        assert_eq!(r.counts(3333).await, Some((3333, 6666)));
        assert_eq!(
            src.asked.load(Ordering::SeqCst),
            1,
            "the second came from the cache"
        );
    }

    #[tokio::test]
    async fn a_slow_answer_reads_unknown_now_and_is_there_next_time() {
        let src = Fake::new(200);
        let r = ripe(src.clone(), 20);
        assert_eq!(r.counts(16509).await, None, "not within the wait");
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(
            r.counts(16509).await,
            Some((16509, 33018)),
            "the background fetch finished"
        );
        assert_eq!(src.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn lookups_of_one_as_share_one_fetch() {
        let src = Fake::new(100);
        let r = ripe(src.clone(), 500);
        let (a, b, c) = tokio::join!(r.counts(15169), r.counts(15169), r.counts(15169));
        assert_eq!([a, b, c], [Some((15169, 30338)); 3]);
        assert_eq!(src.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn at_most_four_fetches_run_and_the_rest_read_unknown() {
        let src = Fake::new(300);
        let r = ripe(src.clone(), 20);
        for asn in 1..=6 {
            assert_eq!(r.counts(asn).await, None);
        }
        assert_eq!(
            src.asked.load(Ordering::SeqCst),
            SLOTS,
            "two were refused a slot"
        );
    }

    #[test]
    fn the_cache_expires_and_stays_bounded() {
        let r = Ripe::new(Arc::new(NoRipe));
        let t0 = Instant::now();
        r.remember(1, (1, 1), t0);
        assert_eq!(r.cached(1, t0 + TTL / 2), Some((1, 1)));
        assert_eq!(r.cached(1, t0 + TTL), None);
        for i in 0..(MAX_ENTRIES as u32 + 10) {
            r.remember(i + 10, (i, i), t0 + Duration::from_millis(u64::from(i)));
        }
        assert_eq!(r.len(), MAX_ENTRIES);
    }

    #[tokio::test]
    async fn without_a_source_there_are_no_counts() {
        let r = Arc::new(Ripe::new(Arc::new(NoRipe)));
        assert_eq!(r.counts(3333).await, None);
        assert!(r.is_empty());
    }

    /// Real network: `cargo test -p api real_ripe -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_ripe() {
        let src = RipeStat::new().unwrap();
        let ripe_ncc = src.get(3333).await;
        println!("AS3333 {ripe_ncc:?}");
        assert!(ripe_ncc.is_some_and(|(v4, _)| v4 > 0));
    }
}
