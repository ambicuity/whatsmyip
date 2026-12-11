// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Two facts about an address, named for what they are: it is a Tor exit (in the Tor
//! Project's public exit list), and its network is a hosting, cloud or VPN provider (its
//! ASN is in `data/hosting_asns.txt`). Nothing here claims to detect a VPN.
//!
//! The exit list is downloaded hourly in the background; the request carries no visitor
//! data. A failed or empty download keeps the last good list, whose age is reported.

use crate::dns::BoxFut;
use shared::api::Privacy;
use std::collections::HashSet;
use std::net::IpAddr;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

/// The Tor Project's list of exit addresses, one per line.
pub const TOR_EXIT_URL: &str = "https://check.torproject.org/torbulkexitlist";
/// Largest list read.
pub const MAX_LIST_BYTES: usize = 5 * 1024 * 1024;
/// Longest one download may take.
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the list is downloaded.
pub const REFRESH_EVERY: Duration = Duration::from_secs(60 * 60);
/// Most exit addresses kept.
pub const MAX_EXITS: usize = 100_000;
/// Hosting, cloud and commercial VPN networks by ASN.
pub const HOSTING_ASNS: &str = include_str!("../data/hosting_asns.txt");

/// Exit addresses, one per line; comments and anything else are ignored.
pub fn parse_exits(text: &str) -> HashSet<IpAddr> {
    text.lines()
        .filter_map(|l| l.trim().parse::<IpAddr>().ok())
        .take(MAX_EXITS)
        .collect()
}

/// ASNs from `ASN  name` lines; `#` comments and blank lines are skipped.
pub fn parse_hosting(text: &str) -> HashSet<u32> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().next())
        .filter_map(|n| shared::validate::parse_asn(n).ok())
        .collect()
}

/// Where the exit list comes from.
pub trait ExitList: Send + Sync {
    /// The list's text, or `Err` on any failure (network, status, size, encoding).
    fn fetch<'a>(&'a self) -> BoxFut<'a, Result<String, ()>>;
}

/// No network: every download fails. For tests and local runs.
pub struct NoExitList;

impl ExitList for NoExitList {
    fn fetch<'a>(&'a self) -> BoxFut<'a, Result<String, ()>> {
        Box::pin(async { Err(()) })
    }
}

struct Exits {
    set: HashSet<IpAddr>,
    loaded: Instant,
}

/// The hosting ASNs and the last good exit list.
pub struct Anon {
    hosting: HashSet<u32>,
    exits: RwLock<Option<Exits>>,
}

impl Anon {
    pub fn new(hosting: HashSet<u32>) -> Self {
        Self {
            hosting,
            exits: RwLock::new(None),
        }
    }

    /// The built-in hosting list and no exit list yet.
    pub fn builtin() -> Self {
        Self::new(parse_hosting(HOSTING_ASNS))
    }

    /// Hosting ASNs known.
    pub fn hosting_len(&self) -> usize {
        self.hosting.len()
    }

    /// Exit addresses held; 0 before the first good download.
    pub fn exits_len(&self) -> usize {
        self.read(|e| e.map_or(0, |e| e.set.len()))
    }

    fn read<T>(&self, f: impl FnOnce(Option<&Exits>) -> T) -> T {
        match self.exits.read() {
            Ok(guard) => f(guard.as_ref()),
            Err(poisoned) => f(poisoned.get_ref().as_ref()),
        }
    }

    /// Whole hours since the list in use was downloaded; `None` when none ever loaded.
    pub fn tor_list_age_h(&self) -> Option<u64> {
        self.read(|e| e.map(|e| e.loaded.elapsed().as_secs() / 3600))
    }

    /// Replaces the exit list, unless the new one is empty. Returns whether it replaced.
    pub fn set_exits(&self, set: HashSet<IpAddr>) -> bool {
        if set.is_empty() {
            return false;
        }
        let fresh = Some(Exits {
            set,
            loaded: Instant::now(),
        });
        match self.exits.write() {
            Ok(mut guard) => *guard = fresh,
            Err(poisoned) => *poisoned.into_inner() = fresh,
        }
        true
    }

    /// Downloads the list once; on failure or an empty list the last good one is kept.
    pub async fn refresh(&self, list: &dyn ExitList) -> bool {
        match list.fetch().await {
            Ok(text) => self.set_exits(parse_exits(&text)),
            Err(()) => false,
        }
    }

    /// The flags for an address; `None` when its ASN is unknown and it is not a known exit.
    /// The exit list is checked first: a Tor exit needs no ASN record to be one.
    pub fn privacy(&self, ip: IpAddr, asn: Option<u32>) -> Option<Privacy> {
        let (tor, tor_list_age_h) = self.read(|e| match e {
            Some(e) => (
                e.set.contains(&ip),
                Some(e.loaded.elapsed().as_secs() / 3600),
            ),
            None => (false, None),
        });
        if asn.is_none() && !tor {
            return None;
        }
        let hosting = asn.is_some_and(|n| self.hosting.contains(&n));
        Some(Privacy {
            vpn: hosting,
            proxy: tor,
            tor,
            hosting,
            tor_list_age_h,
        })
    }
}

/// Downloads the exit list now and every [`REFRESH_EVERY`], for as long as the process runs.
/// Logs counts and age only.
pub async fn refresher(anon: Arc<Anon>, list: Arc<dyn ExitList>) {
    let mut tick = tokio::time::interval(REFRESH_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        if anon.refresh(list.as_ref()).await {
            eprintln!("tor exit list: {} addresses", anon.exits_len());
            continue;
        }
        match anon.tor_list_age_h() {
            Some(h) => eprintln!("tor exit list: download failed; keeping the list from {h} h ago"),
            None => eprintln!("tor exit list: download failed; no list yet, tor reads false"),
        }
    }
}

/// The real list: one HTTPS GET to [`TOR_EXIT_URL`], no redirects, no cookies, nothing
/// about any visitor; at most [`MAX_LIST_BYTES`] in [`FETCH_TIMEOUT`].
pub struct ReqwestExitList {
    client: reqwest::Client,
    url: String,
}

impl ReqwestExitList {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .user_agent(concat!("whatsmyip-api/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            client,
            url: TOR_EXIT_URL.into(),
        })
    }

    async fn get(&self) -> Result<String, ()> {
        let mut res = self.client.get(&self.url).send().await.map_err(|_| ())?;
        if !res.status().is_success() {
            return Err(());
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|_| ())? {
            if body.len() + chunk.len() > MAX_LIST_BYTES {
                return Err(());
            }
            body.extend_from_slice(&chunk);
        }
        String::from_utf8(body).map_err(|_| ())
    }
}

impl ExitList for ReqwestExitList {
    fn fetch<'a>(&'a self) -> BoxFut<'a, Result<String, ()>> {
        Box::pin(self.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    /// Answers each call with the next item; then fails.
    struct Script(std::sync::Mutex<Vec<Result<String, ()>>>);

    impl Script {
        fn new(items: Vec<Result<String, ()>>) -> Self {
            Self(std::sync::Mutex::new(items.into_iter().rev().collect()))
        }
    }

    impl ExitList for Script {
        fn fetch<'a>(&'a self) -> BoxFut<'a, Result<String, ()>> {
            let next = self.0.lock().unwrap().pop().unwrap_or(Err(()));
            Box::pin(async move { next })
        }
    }

    #[test]
    fn parse_exits_reads_one_address_per_line() {
        let text = "# Tor exits\n185.220.101.1\n  185.220.101.2  \n\nnot an address\n2a0b:f4c2::1\n1.2.3.4 extra\n185.220.101.1\r\n";
        let got = parse_exits(text);
        let want: HashSet<IpAddr> = ["185.220.101.1", "185.220.101.2", "2a0b:f4c2::1"]
            .into_iter()
            .map(ip)
            .collect();
        assert_eq!(got, want);
        assert!(parse_exits("").is_empty());
        assert!(parse_exits("<html>error</html>").is_empty());
    }

    #[test]
    fn parse_exits_keeps_at_most_the_cap() {
        let many: String = (0..MAX_EXITS + 500)
            .map(|i| format!("10.{}.{}.{}\n", i >> 16 & 255, i >> 8 & 255, i & 255))
            .collect();
        assert_eq!(parse_exits(&many).len(), MAX_EXITS);
    }

    #[test]
    fn parse_hosting_reads_asn_lines_and_skips_comments() {
        let text = "# Amazon (aws.amazon.com)\n16509  AMAZON-02\n14618 AMAZON-AES\n\nAS13335  CLOUDFLARENET\njunk line\n99999999999 too big\n";
        let got = parse_hosting(text);
        assert_eq!(got, HashSet::from([16509, 14618, 13335]));
    }

    #[test]
    fn privacy_names_tor_hosting_and_other_networks() {
        let anon = Anon::new(HashSet::from([16509]));
        assert!(anon.set_exits(HashSet::from([ip("185.220.101.1")])));
        let tor = anon.privacy(ip("185.220.101.1"), Some(60729)).unwrap();
        assert!(tor.tor && tor.proxy && !tor.hosting && !tor.vpn);
        assert_eq!(tor.tor_list_age_h, Some(0));
        let cloud = anon.privacy(ip("3.5.140.2"), Some(16509)).unwrap();
        assert!(cloud.hosting && cloud.vpn && !cloud.tor && !cloud.proxy);
        let home = anon.privacy(ip("81.2.69.142"), Some(20712)).unwrap();
        assert_eq!(
            home,
            Privacy {
                tor_list_age_h: Some(0),
                ..Privacy::default()
            }
        );
        assert_eq!(
            anon.privacy(ip("81.2.69.142"), None),
            None,
            "unknown ASN, not an exit"
        );
    }

    #[test]
    fn a_tor_exit_is_flagged_even_without_an_asn_record() {
        let anon = Anon::new(HashSet::from([16509]));
        assert!(anon.set_exits(HashSet::from([ip("185.220.101.1")])));
        let p = anon.privacy(ip("185.220.101.1"), None).unwrap();
        assert!(p.tor && p.proxy && !p.hosting && !p.vpn, "{p:?}");
        assert_eq!(p.tor_list_age_h, Some(0));
    }

    #[test]
    fn list_never_loaded_reads_tor_false_with_no_age() {
        let anon = Anon::new(HashSet::from([16509]));
        let p = anon.privacy(ip("185.220.101.1"), Some(16509)).unwrap();
        assert!(!p.tor && !p.proxy && p.hosting && p.vpn);
        assert_eq!(p.tor_list_age_h, None);
        assert_eq!(anon.tor_list_age_h(), None);
        assert_eq!(anon.exits_len(), 0);
    }

    #[tokio::test]
    async fn failed_download_keeps_the_last_good_list() {
        let anon = Anon::new(HashSet::new());
        let list = Script::new(vec![
            Ok("185.220.101.1\n185.220.101.2\n".into()),
            Err(()),
            Ok(String::new()),
            Ok("<html>Service unavailable</html>".into()),
            Ok("185.220.1".into()),
        ]);
        assert!(anon.refresh(&list).await, "first download loads");
        for _ in 0..4 {
            assert!(!anon.refresh(&list).await);
            assert_eq!(anon.exits_len(), 2);
            assert!(anon.privacy(ip("185.220.101.2"), Some(1)).unwrap().tor);
        }
        assert_eq!(anon.tor_list_age_h(), Some(0));
        let never = Anon::new(HashSet::new());
        assert!(!never.refresh(&NoExitList).await);
        assert_eq!(never.tor_list_age_h(), None);
    }

    #[test]
    fn set_exits_refuses_an_empty_list() {
        let anon = Anon::new(HashSet::new());
        assert!(!anon.set_exits(HashSet::new()));
        assert_eq!(anon.tor_list_age_h(), None);
    }

    #[test]
    fn hosting_file_parses_every_line_without_duplicates() {
        let mut seen = HashSet::new();
        let mut entries = 0;
        for line in HOSTING_ASNS.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (asn, name) = line.split_once(char::is_whitespace).expect("ASN  name");
            let asn: u32 = asn.parse().unwrap_or_else(|_| panic!("bad ASN: {line}"));
            assert!(!name.trim().is_empty(), "holder name missing: {line}");
            assert!(seen.insert(asn), "duplicate ASN {asn}");
            entries += 1;
        }
        assert_eq!(parse_hosting(HOSTING_ASNS).len(), entries);
        assert!(entries >= 19, "{entries}");
        for named in [
            16509, 14618, 15169, 396982, 8075, 14061, 24940, 16276, 63949, 20473, 31898, 45102,
            132203, 12876, 51167, 60781, 9009, 212238, 60068, 13335,
        ] {
            assert!(seen.contains(&named), "the plan names AS{named}");
        }
    }

    /// `cargo test -p api real_tor_list -- --ignored`: one download from the Tor Project.
    #[tokio::test]
    #[ignore = "downloads the real Tor exit list"]
    async fn real_tor_list_downloads_and_parses() {
        let anon = Anon::new(HashSet::new());
        let list = ReqwestExitList::new().unwrap();
        assert!(anon.refresh(&list).await, "download or parse failed");
        let n = anon.exits_len();
        eprintln!("tor exit list: {n} addresses");
        assert!(n > 500, "{n}");
        assert_eq!(anon.tor_list_age_h(), Some(0));
    }

    #[test]
    fn builtin_has_the_hosting_file() {
        let anon = Anon::builtin();
        assert_eq!(anon.hosting_len(), parse_hosting(HOSTING_ASNS).len());
        assert_eq!(anon.exits_len(), 0);
    }
}
