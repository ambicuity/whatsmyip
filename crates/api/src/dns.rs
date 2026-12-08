// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS lookups behind a trait. The real resolver asks only Cloudflare, Google or Quad9
//! (never the host's resolver or hosts file), so lookups cannot reach internal names.

use hickory_resolver::TokioResolver;
use hickory_resolver::config::{
    CLOUDFLARE, GOOGLE, QUAD9, ResolveHosts, ResolverConfig, ResolverOpts,
};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::net::{DnsError as NetDnsError, NetError};
use hickory_resolver::proto::op::ResponseCode;
use hickory_resolver::proto::rr::RecordType as Rt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

/// A boxed, sendable future: lets trait objects return async results without extra crates.
pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordType {
    A,
    Aaaa,
    Mx,
    Txt,
    Ns,
    Cname,
    Soa,
    Caa,
}

/// Types answered when `?type=` is not given (API Reference).
pub const DEFAULT_TYPES: [RecordType; 5] = [
    RecordType::A,
    RecordType::Aaaa,
    RecordType::Mx,
    RecordType::Txt,
    RecordType::Ns,
];

impl RecordType {
    pub const ALL: [RecordType; 8] = [
        RecordType::A,
        RecordType::Aaaa,
        RecordType::Mx,
        RecordType::Txt,
        RecordType::Ns,
        RecordType::Cname,
        RecordType::Soa,
        RecordType::Caa,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::Aaaa => "AAAA",
            Self::Mx => "MX",
            Self::Txt => "TXT",
            Self::Ns => "NS",
            Self::Cname => "CNAME",
            Self::Soa => "SOA",
            Self::Caa => "CAA",
        }
    }

    pub fn parse(s: &str) -> Option<RecordType> {
        Self::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(s.trim()))
    }

    fn wire(self) -> Rt {
        match self {
            Self::A => Rt::A,
            Self::Aaaa => Rt::AAAA,
            Self::Mx => Rt::MX,
            Self::Txt => Rt::TXT,
            Self::Ns => Rt::NS,
            Self::Cname => Rt::CNAME,
            Self::Soa => Rt::SOA,
            Self::Caa => Rt::CAA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Resolver {
    #[default]
    Cloudflare,
    Google,
    Quad9,
}

impl Resolver {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cloudflare => "cloudflare",
            Self::Google => "google",
            Self::Quad9 => "quad9",
        }
    }

    pub fn parse(s: &str) -> Option<Resolver> {
        [Self::Cloudflare, Self::Google, Self::Quad9]
            .into_iter()
            .find(|r| r.name().eq_ignore_ascii_case(s.trim()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsError {
    /// The name exists but has no records of this type.
    NoRecords,
    /// The name does not exist.
    NxDomain,
    /// The resolver failed or did not answer.
    Upstream,
}

pub trait DnsLookup: Send + Sync {
    /// Records of type `rt` for `name`, in presentation format.
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        via: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>>;
}

/// Used when no resolver is configured (tests, local runs): every lookup fails as upstream.
pub struct NoDns;

impl DnsLookup for NoDns {
    fn lookup<'a>(
        &'a self,
        _: &'a str,
        _: RecordType,
        _: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async { Err(DnsError::Upstream) })
    }
}

/// Per-query resolver timeout; the route adds an overall limit on top.
const QUERY_TIMEOUT: Duration = Duration::from_secs(3);

/// The real resolver: one Hickory client per public resolver.
pub struct HickoryDns {
    cloudflare: TokioResolver,
    google: TokioResolver,
    quad9: TokioResolver,
}

fn build(group: &hickory_resolver::config::ServerGroup<'_>) -> Result<TokioResolver, NetError> {
    let mut opts = ResolverOpts::default();
    opts.timeout = QUERY_TIMEOUT;
    opts.attempts = 2;
    opts.use_hosts_file = ResolveHosts::Never;
    opts.ndots = 0;
    TokioResolver::builder_with_config(
        ResolverConfig::udp_and_tcp(group),
        TokioRuntimeProvider::default(),
    )
    .with_options(opts)
    .build()
}

impl HickoryDns {
    pub fn new() -> Result<HickoryDns, NetError> {
        Ok(HickoryDns {
            cloudflare: build(&CLOUDFLARE)?,
            google: build(&GOOGLE)?,
            quad9: build(&QUAD9)?,
        })
    }

    fn pick(&self, via: Resolver) -> &TokioResolver {
        match via {
            Resolver::Cloudflare => &self.cloudflare,
            Resolver::Google => &self.google,
            Resolver::Quad9 => &self.quad9,
        }
    }
}

fn classify(err: &NetError) -> DnsError {
    match err {
        NetError::Dns(NetDnsError::NoRecordsFound(nr))
            if nr.response_code == ResponseCode::NXDomain =>
        {
            DnsError::NxDomain
        }
        NetError::Dns(NetDnsError::NoRecordsFound(_)) => DnsError::NoRecords,
        _ => DnsError::Upstream,
    }
}

impl DnsLookup for HickoryDns {
    fn lookup<'a>(
        &'a self,
        name: &'a str,
        rt: RecordType,
        via: Resolver,
    ) -> BoxFut<'a, Result<Vec<String>, DnsError>> {
        Box::pin(async move {
            // A trailing dot makes the name absolute, so no search domain is ever appended.
            let fqdn = format!("{name}.");
            let answer = self
                .pick(via)
                .lookup(fqdn.as_str(), rt.wire())
                .await
                .map_err(|e| classify(&e))?;
            Ok(answer
                .answers()
                .iter()
                .filter(|r| r.record_type() == rt.wire())
                .map(|r| r.data.to_string())
                .collect())
        })
    }
}
