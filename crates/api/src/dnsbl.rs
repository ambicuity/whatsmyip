// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS blocklist lookups. Most lists refuse queries that arrive through big public resolvers,
//! so these go through the server's own (system) resolver. Each list must first report its
//! test entry (127.0.0.2) as listed; one that does not is left out of the counts.
//! Only `Listing` lists count; `Network` lists are reported but never counted. With a
//! Spamhaus DQS key, Spamhaus ZEN is asked through `{key}.zen.dq.spamhaus.net`.

use crate::State;
use crate::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver, classify};
use hickory_resolver::TokioResolver;
use hickory_resolver::config::ResolveHosts;
use hickory_resolver::net::NetError;
use shared::api::{BlocklistReport, ListResult};
use shared::dnsbl::{LISTS, List, ListState, TEST_IP, Tier, query_name, state_in};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// Longest wait for one list's answer; a slower list counts as not answering.
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(4);

/// Spamhaus ZEN's public zone, replaced by the DQS zone when a key is set.
const SPAMHAUS_ZEN: &str = "zen.spamhaus.org";
const DQS_KEY_LEN: std::ops::RangeInclusive<usize> = 16..=64;

/// A Spamhaus Data Query Service key: ASCII letters and digits only, so it can never add a
/// label or change the query name. Its `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct DqsKey(String);

impl DqsKey {
    pub fn parse(raw: &str) -> Option<Self> {
        let ok = DQS_KEY_LEN.contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphanumeric());
        ok.then(|| Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for DqsKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DqsKey(set)")
    }
}

/// The zone actually asked: Spamhaus through DQS when there is a key, else the list's own.
pub fn query_zone(zone: &str, key: Option<&DqsKey>) -> String {
    match key {
        Some(k) if zone == SPAMHAUS_ZEN => format!("{}.zen.dq.spamhaus.net", k.as_str()),
        _ => zone.to_string(),
    }
}

/// The system resolver (`/etc/resolv.conf`), never the hosts file.
pub struct SystemDns(TokioResolver);

impl SystemDns {
    pub fn new() -> Result<Self, NetError> {
        let mut b = TokioResolver::builder_tokio()?;
        let opts = b.options_mut();
        opts.use_hosts_file = ResolveHosts::Never;
        opts.ndots = 0;
        opts.timeout = QUERY_TIMEOUT;
        opts.attempts = 1;
        Ok(Self(b.build()?))
    }
}

impl DnsLookup for SystemDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            let fqdn = format!("{name}.");
            let found = self.0.lookup(fqdn.as_str(), rt.wire()).await;
            let found = found.map_err(|e| classify(&e))?;
            Ok(found
                .answers()
                .iter()
                .filter(|r| r.record_type() == rt.wire())
                .map(|r| r.data.to_string())
                .collect())
        })
    }
}

/// One list's state for `name` (the list's public zone is `zone`); anything unclear is
/// `NoAnswer`.
async fn ask(dns: &dyn DnsLookup, name: &str, zone: &str, wait: Duration) -> ListState {
    let found = tokio::time::timeout(wait, dns.lookup(name, RecordType::A, Resolver::default()));
    match found.await {
        Ok(Ok(a)) => {
            let ips: Vec<Ipv4Addr> = a.iter().filter_map(|s| s.trim().parse().ok()).collect();
            if ips.len() == a.len() {
                state_in(zone, &ips)
            } else {
                ListState::NoAnswer
            }
        }
        Ok(Err(DnsError::NxDomain | DnsError::NoRecords)) => ListState::Clean,
        Ok(Err(DnsError::Upstream)) | Err(_) => ListState::NoAnswer,
    }
}

/// `query_zone` is where the questions go (the DQS name with a key); `zone` is the list's own.
async fn one(
    dns: &dyn DnsLookup,
    ip: IpAddr,
    query_zone: &str,
    zone: &str,
    wait: Duration,
) -> ListState {
    let test = query_name(IpAddr::V4(TEST_IP), query_zone);
    let target = query_name(ip, query_zone);
    let (works, real) = tokio::join!(ask(dns, &test, zone, wait), ask(dns, &target, zone, wait));
    if works == ListState::Listed {
        real
    } else {
        ListState::NoAnswer
    }
}

/// Every list that covers the address family, asked in parallel; the report keeps the
/// order of `LISTS` (listings, then network-wide lists).
pub async fn check(st: State, ip: IpAddr) -> BlocklistReport {
    let mut set = tokio::task::JoinSet::new();
    let wanted = LISTS.iter().filter(|l| ip.is_ipv4() || l.v6);
    for (i, list) in wanted.enumerate() {
        let (dns, wait) = (st.dnsbl.clone(), st.dnsbl_query_timeout);
        let zone = query_zone(list.zone, st.dnsbl_dqs_key.as_ref());
        set.spawn(async move {
            let s = one(dns.as_ref(), ip, &zone, list.zone, wait).await;
            (i, row(list, s))
        });
    }
    let mut found: Vec<(usize, ListResult)> = set.join_all().await;
    found.sort_by_key(|(i, _)| *i);
    let lists: Vec<ListResult> = found.into_iter().map(|(_, l)| l).collect();
    let count = |s: &str| {
        let n = lists
            .iter()
            .filter(|l| l.tier == Tier::Listing.name() && l.state == s)
            .count();
        u32::try_from(n).unwrap_or(0)
    };
    BlocklistReport {
        ip: ip.to_string(),
        listed: count("listed"),
        answered: count("listed") + count("clean") + count("policy"),
        lists,
    }
}

/// The public row: the list's own zone, never the DQS name (it holds the key).
fn row(list: &List, s: ListState) -> ListResult {
    ListResult {
        name: list.name.into(),
        zone: list.zone.into(),
        state: s.name().into(),
        tier: list.tier.name().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn dqs_key_takes_letters_and_digits_only() {
        let key = "abcdefghij0123456789klmnop";
        assert_eq!(DqsKey::parse(key).unwrap().as_str(), key);
        for bad in [
            "",
            "short",
            "abcdefghij.0123456789",
            "abcdefghij-0123456789",
            "äbcdefghij0123456789",
        ] {
            assert!(DqsKey::parse(bad).is_none(), "{bad}");
        }
        assert!(DqsKey::parse(&"a".repeat(64)).is_some());
        assert!(DqsKey::parse(&"a".repeat(65)).is_none());
        let shown = format!("{:?}", DqsKey::parse(key).unwrap());
        assert!(!shown.contains(key), "{shown}");
    }

    #[test]
    fn spamhaus_zone_moves_to_dqs_only_with_a_key() {
        let key = DqsKey::parse("abcdefghij0123456789klmnop");
        assert_eq!(
            query_zone("zen.spamhaus.org", key.as_ref()),
            "abcdefghij0123456789klmnop.zen.dq.spamhaus.net"
        );
        assert_eq!(query_zone("zen.spamhaus.org", None), "zen.spamhaus.org");
        assert_eq!(query_zone("bl.spamcop.net", key.as_ref()), "bl.spamcop.net");
    }

    /// Real network: `cargo test -p api real_dnsbl -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_dnsbl_lists_answer_their_test_entry() {
        let st = State {
            dnsbl: Arc::new(SystemDns::new().unwrap()),
            ..State::for_tests()
        };
        let r = check(st, "1.1.1.1".parse().unwrap()).await;
        for l in &r.lists {
            println!("{:<16} {}", l.name, l.state);
        }
        println!("listed {} of {}", r.listed, r.answered);
        assert!(r.answered > 0);
    }
}
