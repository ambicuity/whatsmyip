// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Public resolver comparison from our server: timed queries over the protocols each
//! resolver offers, and whether it refuses a name with broken DNSSEC.

mod probe;

pub use probe::HickoryProbe;

use crate::dns::{BoxFut, DnsLookup, RecordType, Resolver};
use shared::api::ResolverRow;
use shared::netstats::summary;
use shared::validate::is_public;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

/// Timed queries per resolver, split evenly across its protocols.
pub const SAMPLES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    Udp,
    Doh,
    Dot,
}

impl Proto {
    pub fn label(self) -> &'static str {
        match self {
            Self::Udp => "UDP",
            Self::Doh => "DoH",
            Self::Dot => "DoT",
        }
    }
}

/// One resolver endpoint: the address we connect to, and the TLS name for DoH/DoT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub ip: IpAddr,
    pub host: &'static str,
    pub proto: Proto,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A reply with these A records (possibly none).
    Answers(Vec<String>),
    NxDomain,
    /// No reply, a timeout, or an error response.
    Failed,
}

/// One timed query; the time is `None` when it failed.
pub type Sample = (Outcome, Option<f64>);

pub trait ResolverProbe: Send + Sync {
    /// `n` timed A queries for `name`, in order.
    fn samples<'a>(&'a self, t: Target, name: &'a str, n: usize) -> BoxFut<'a, Vec<Sample>>;
    /// `Some(true)` when it refuses `dnssec-failed.org` (SERVFAIL): it validates.
    fn validates<'a>(&'a self, t: Target) -> BoxFut<'a, Option<bool>>;
}

/// Used when no network is configured: every query fails, nothing is invented.
pub struct NoProbe;

impl ResolverProbe for NoProbe {
    fn samples<'a>(&'a self, _: Target, _: &'a str, n: usize) -> BoxFut<'a, Vec<Sample>> {
        Box::pin(async move { vec![(Outcome::Failed, None); n] })
    }

    fn validates<'a>(&'a self, _: Target) -> BoxFut<'a, Option<bool>> {
        Box::pin(async { None })
    }
}

/// A resolver as the design lists it. `None` as an address: resolve `host` at run time.
pub struct Spec {
    pub name: &'static str,
    pub shown: Option<Ipv4Addr>,
    pub host: &'static str,
    pub endpoints: &'static [(Proto, Option<Ipv4Addr>)],
}

const CF: Option<Ipv4Addr> = Some(Ipv4Addr::new(1, 1, 1, 1));
const GOOGLE: Option<Ipv4Addr> = Some(Ipv4Addr::new(8, 8, 8, 8));
const QUAD9: Option<Ipv4Addr> = Some(Ipv4Addr::new(9, 9, 9, 9));
const OPENDNS: Option<Ipv4Addr> = Some(Ipv4Addr::new(208, 67, 222, 222));

/// Design order. NextDNS answers on addresses tied to the account, so its DoH host is
/// resolved; OpenDNS serves DoH from a different address than its UDP resolver.
pub const SPECS: [Spec; 5] = [
    Spec {
        name: "Cloudflare",
        shown: CF,
        host: "cloudflare-dns.com",
        endpoints: &[(Proto::Doh, CF), (Proto::Dot, CF)],
    },
    Spec {
        name: "Google",
        shown: GOOGLE,
        host: "dns.google",
        endpoints: &[(Proto::Doh, GOOGLE), (Proto::Dot, GOOGLE)],
    },
    Spec {
        name: "Quad9",
        shown: QUAD9,
        host: "dns.quad9.net",
        endpoints: &[(Proto::Doh, QUAD9), (Proto::Dot, QUAD9)],
    },
    Spec {
        name: "NextDNS",
        shown: None,
        host: "dns.nextdns.io",
        endpoints: &[(Proto::Doh, None)],
    },
    Spec {
        name: "OpenDNS",
        shown: OPENDNS,
        host: "doh.opendns.com",
        endpoints: &[(Proto::Udp, OPENDNS), (Proto::Doh, None)],
    },
];

/// The first public IPv4 address of a resolver's own host name.
async fn host_ip(dns: &dyn DnsLookup, host: &str) -> Option<IpAddr> {
    let found = dns
        .lookup(host, RecordType::A, Resolver::default())
        .await
        .ok()?;
    found
        .iter()
        .filter_map(|r| r.trim().parse::<Ipv4Addr>().ok())
        .map(IpAddr::V4)
        .find(|ip| is_public(*ip))
}

/// Every endpoint of `spec` with its address; `None` when the host did not resolve.
pub(crate) async fn targets(spec: &Spec, dns: &dyn DnsLookup) -> Vec<(Proto, Option<Target>)> {
    let mut out = Vec::new();
    for (proto, fixed) in spec.endpoints {
        let ip = match fixed {
            Some(ip) => Some(IpAddr::V4(*ip)),
            None => host_ip(dns, spec.host).await,
        };
        let target = ip.map(|ip| Target {
            ip,
            host: spec.host,
            proto: *proto,
        });
        out.push((*proto, target));
    }
    out
}

/// One resolver's row: its samples in endpoint order, median, answers and validation.
pub async fn row(
    spec: &Spec,
    probe: &dyn ResolverProbe,
    dns: &dyn DnsLookup,
    name: &str,
) -> ResolverRow {
    let endpoints = targets(spec, dns).await;
    let each = SAMPLES / endpoints.len().max(1);
    let mut samples: Vec<Sample> = Vec::new();
    for (_, target) in &endpoints {
        match target {
            Some(t) => samples.extend(probe.samples(*t, name, each).await),
            None => samples.extend(vec![(Outcome::Failed, None); each]),
        }
    }
    let first = endpoints.iter().find_map(|(_, t)| *t);
    let validates = match first {
        Some(t) => probe.validates(t).await,
        None => None,
    };
    let times: Vec<Option<f64>> = samples.iter().map(|(_, ms)| *ms).collect();
    let answers = samples.iter().find_map(|(o, _)| match o {
        Outcome::Answers(a) => Some(a.clone()),
        _ => None,
    });
    ResolverRow {
        name: spec.name.into(),
        ip: spec.shown.map(|ip| ip.to_string()),
        protocols: endpoints
            .iter()
            .map(|(p, _)| p.label().to_string())
            .collect(),
        ms: summary(&times).median,
        answered: samples.iter().any(|(o, _)| *o != Outcome::Failed),
        samples_ms: times,
        validates,
        answers: answers.unwrap_or_default(),
    }
}

/// All rows in design order, resolvers measured in parallel.
pub async fn compare(
    probe: Arc<dyn ResolverProbe>,
    dns: Arc<dyn DnsLookup>,
    name: String,
) -> Vec<ResolverRow> {
    let mut set = tokio::task::JoinSet::new();
    for (i, spec) in SPECS.iter().enumerate() {
        let (probe, dns, name) = (probe.clone(), dns.clone(), name.clone());
        set.spawn(async move { (i, row(spec, probe.as_ref(), dns.as_ref(), &name).await) });
    }
    let mut rows: Vec<(usize, ResolverRow)> = set.join_all().await;
    rows.sort_by_key(|(i, _)| *i);
    rows.into_iter().map(|(_, r)| r).collect()
}
