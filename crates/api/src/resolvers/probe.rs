// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The real probe: one fresh hickory resolver per endpoint, no cache, so every sample is
//! a query the resolver actually answered. DoH and DoT verify the resolver's certificate
//! against the platform's roots (the same verifier reqwest uses).

use super::{Outcome, Proto, ResolverProbe, Sample, Target, left};
use crate::dns::{BoxFut, DnsError, classify};
use hickory_resolver::TokioResolver;
use hickory_resolver::config::{NameServerConfig, ResolveHosts, ResolverConfig, ResolverOpts};
use hickory_resolver::net::NetError;
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::op::ResponseCode;
use hickory_resolver::proto::rr::RecordType;
use std::time::{Duration, Instant};

/// Per-query wait; a resolver slower than this counts as failed for that sample.
const QUERY_TIMEOUT: Duration = Duration::from_secs(2);
/// A zone deliberately signed wrong: validating resolvers answer SERVFAIL.
const BROKEN_DNSSEC: &str = "dnssec-failed.org.";

pub struct HickoryProbe;

fn resolver(t: Target) -> Option<TokioResolver> {
    let ns = match t.proto {
        Proto::Udp => NameServerConfig::udp(t.ip),
        Proto::Doh => NameServerConfig::https(t.ip, t.host.into(), None),
        Proto::Dot => NameServerConfig::tls(t.ip, t.host.into()),
    };
    let mut opts = ResolverOpts::default();
    opts.cache_size = 0;
    opts.timeout = QUERY_TIMEOUT;
    opts.attempts = 0;
    opts.use_hosts_file = ResolveHosts::Never;
    opts.ndots = 0;
    TokioResolver::builder_with_config(
        ResolverConfig::from_parts(None, vec![], vec![ns]),
        TokioRuntimeProvider::default(),
    )
    .with_options(opts)
    .build()
    .ok()
}

async fn one(r: &TokioResolver, fqdn: &str) -> Sample {
    let start = Instant::now();
    let answer = r.lookup(fqdn, RecordType::A).await;
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    match answer.map_err(|e| classify(&e)) {
        Ok(found) => {
            let ips = found
                .answers()
                .iter()
                .filter(|r| r.record_type() == RecordType::A)
                .map(|r| r.data.to_string())
                .collect();
            (Outcome::Answers(ips), Some(ms))
        }
        Err(DnsError::NoRecords) => (Outcome::Answers(Vec::new()), Some(ms)),
        Err(DnsError::NxDomain) => (Outcome::NxDomain, Some(ms)),
        Err(DnsError::Upstream) => (Outcome::Failed, None),
    }
}

fn is_servfail(e: &NetError) -> bool {
    use hickory_resolver::net::DnsError as Net;
    matches!(e, NetError::Dns(Net::ResponseCode(ResponseCode::ServFail)))
}

impl ResolverProbe for HickoryProbe {
    fn samples<'a>(
        &'a self,
        t: Target,
        name: &'a str,
        n: usize,
        until: tokio::time::Instant,
    ) -> BoxFut<'a, Vec<Sample>> {
        Box::pin(async move {
            let Some(r) = resolver(t) else {
                return vec![(Outcome::Failed, None); n];
            };
            let fqdn = format!("{name}.");
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                let wait = left(until);
                let sample = if wait.is_zero() {
                    None
                } else {
                    tokio::time::timeout(wait, one(&r, &fqdn)).await.ok()
                };
                out.push(sample.unwrap_or((Outcome::Failed, None)));
            }
            out
        })
    }

    fn validates<'a>(&'a self, t: Target) -> BoxFut<'a, Option<bool>> {
        Box::pin(async move {
            let r = resolver(t)?;
            match r.lookup(BROKEN_DNSSEC, RecordType::A).await {
                Ok(_) => Some(false),
                Err(e) if is_servfail(&e) => Some(true),
                Err(_) => None,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn target(ip: &str, host: &'static str, proto: Proto) -> Target {
        Target {
            ip: ip.parse::<IpAddr>().unwrap(),
            host,
            proto,
        }
    }

    /// Real network: `cargo test -p api real_resolvers -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn real_resolvers_answer_and_validate() {
        for t in [
            target("1.1.1.1", "cloudflare-dns.com", Proto::Doh),
            target("1.1.1.1", "cloudflare-dns.com", Proto::Dot),
            target("8.8.8.8", "dns.google", Proto::Doh),
            target("208.67.222.222", "doh.opendns.com", Proto::Udp),
        ] {
            let until = tokio::time::Instant::now() + Duration::from_secs(10);
            let s = HickoryProbe.samples(t, "example.com", 3, until).await;
            println!(
                "{t:?} {s:?} validates={:?}",
                HickoryProbe.validates(t).await
            );
            assert!(
                s.iter().all(
                    |(o, ms)| matches!(o, Outcome::Answers(a) if !a.is_empty()) && ms.is_some()
                )
            );
        }
        let cf = target("1.1.1.1", "cloudflare-dns.com", Proto::Doh);
        assert_eq!(HickoryProbe.validates(cf).await, Some(true));
    }
}
