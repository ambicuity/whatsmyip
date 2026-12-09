// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS blocklist lookups. Most lists refuse queries that arrive through big public resolvers,
//! so these go through the server's own (system) resolver. Each list must first report its
//! test entry (127.0.0.2) as listed; one that does not is left out of the counts.

use crate::State;
use crate::dns::{BoxFut, DnsError, DnsLookup, RecordType, Resolver, classify};
use hickory_resolver::TokioResolver;
use hickory_resolver::config::ResolveHosts;
use hickory_resolver::net::NetError;
use shared::api::{BlocklistReport, ListResult};
use shared::dnsbl::{LISTS, ListState, TEST_IP, query_name, state};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// Longest wait for one list's answer; a slower list counts as not answering.
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(4);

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

/// One list's state for `name`; anything unclear is `NoAnswer`.
async fn ask(dns: &dyn DnsLookup, name: &str, wait: Duration) -> ListState {
    let found = tokio::time::timeout(wait, dns.lookup(name, RecordType::A, Resolver::default()));
    match found.await {
        Ok(Ok(a)) => {
            let ips: Vec<Ipv4Addr> = a.iter().filter_map(|s| s.trim().parse().ok()).collect();
            if ips.len() == a.len() {
                state(&ips)
            } else {
                ListState::NoAnswer
            }
        }
        Ok(Err(DnsError::NxDomain | DnsError::NoRecords)) => ListState::Clean,
        Ok(Err(DnsError::Upstream)) | Err(_) => ListState::NoAnswer,
    }
}

async fn one(dns: &dyn DnsLookup, ip: IpAddr, zone: &str, wait: Duration) -> ListState {
    let test = query_name(IpAddr::V4(TEST_IP), zone);
    let target = query_name(ip, zone);
    let (works, real) = tokio::join!(ask(dns, &test, wait), ask(dns, &target, wait));
    if works == ListState::Listed {
        real
    } else {
        ListState::NoAnswer
    }
}

/// Every list that covers the address family, asked in parallel.
pub async fn check(st: State, ip: IpAddr) -> BlocklistReport {
    let mut set = tokio::task::JoinSet::new();
    let wanted = LISTS.iter().filter(|l| ip.is_ipv4() || l.2);
    for (i, (name, zone, _)) in wanted.enumerate() {
        let (dns, wait) = (st.dnsbl.clone(), st.dnsbl_query_timeout);
        set.spawn(async move {
            let s = one(dns.as_ref(), ip, zone, wait).await;
            (
                i,
                ListResult {
                    name: (*name).into(),
                    zone: (*zone).into(),
                    state: s.name().into(),
                },
            )
        });
    }
    let mut found: Vec<(usize, ListResult)> = set.join_all().await;
    found.sort_by_key(|(i, _)| *i);
    let lists: Vec<ListResult> = found.into_iter().map(|(_, l)| l).collect();
    let count = |s: &str| u32::try_from(lists.iter().filter(|l| l.state == s).count()).unwrap_or(0);
    BlocklistReport {
        ip: ip.to_string(),
        listed: count("listed"),
        answered: count("listed") + count("clean"),
        lists,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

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
