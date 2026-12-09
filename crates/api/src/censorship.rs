// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The server's side of the censorship check: one A query through each public DoH
//! resolver and plain UDP, each answer tagged with its network, and HTTPS reach.

use crate::State;
use crate::dns::{DnsError, RecordType, Resolver};
use crate::resolvers::{Outcome, Proto, SPECS, targets};
use shared::api::{CensorshipReport, Reach, Vantage};
use shared::validate::is_public;
use std::net::IpAddr;
use std::time::Instant;

fn vantage(st: &State, name: String, outcome: Outcome, ms: Option<f64>) -> Vantage {
    let (kind, answers) = match outcome {
        Outcome::Answers(a) => ("answers", a),
        Outcome::NxDomain => ("nxdomain", Vec::new()),
        Outcome::Failed => ("failed", Vec::new()),
    };
    let mut asns: Vec<String> = answers
        .iter()
        .filter_map(|a| a.parse::<IpAddr>().ok())
        .filter(|ip| is_public(*ip))
        .filter_map(|ip| st.geo.lookup(ip).asn_number)
        .map(|n| format!("AS{n}"))
        .collect();
    asns.sort();
    asns.dedup();
    Vantage {
        name,
        place: "server".into(),
        outcome: kind.into(),
        answers,
        asns,
        ms: if kind == "failed" { None } else { ms },
    }
}

/// One DoH query per resolver that offers DoH, in design order.
async fn doh(st: &State, domain: &str) -> Vec<Vantage> {
    let mut set = tokio::task::JoinSet::new();
    for (i, spec) in SPECS.iter().enumerate() {
        let (st, domain) = (st.clone(), domain.to_string());
        set.spawn(async move {
            let endpoints = targets(spec, st.dns.as_ref()).await;
            let doh = endpoints.iter().find(|(p, _)| *p == Proto::Doh)?;
            let (outcome, ms) = match doh.1 {
                Some(t) => st.probe.samples(t, &domain, 1).await.pop()?,
                None => (Outcome::Failed, None),
            };
            Some((i, vantage(&st, format!("{} DoH", spec.name), outcome, ms)))
        });
    }
    let mut found: Vec<(usize, Vantage)> = set.join_all().await.into_iter().flatten().collect();
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().map(|(_, v)| v).collect()
}

/// Plain DNS over UDP through Cloudflare, as a resolver without encryption sees it.
async fn udp(st: &State, domain: &str) -> Vantage {
    let start = Instant::now();
    let answer = st
        .dns
        .lookup(domain, RecordType::A, Resolver::Cloudflare)
        .await;
    let ms = Some(start.elapsed().as_secs_f64() * 1000.0);
    let outcome = match answer {
        Ok(a) => Outcome::Answers(a),
        Err(DnsError::NoRecords) => Outcome::Answers(Vec::new()),
        Err(DnsError::NxDomain) => Outcome::NxDomain,
        Err(DnsError::Upstream) => Outcome::Failed,
    };
    vantage(st, "Cloudflare UDP".into(), outcome, ms)
}

/// The first public answer, preferring plain DNS; never a private address.
fn reach_address(server: &[Vantage]) -> Option<IpAddr> {
    server
        .iter()
        .rev()
        .flat_map(|v| v.answers.iter())
        .filter_map(|a| a.parse::<IpAddr>().ok())
        .find(|ip| is_public(*ip))
}

pub async fn check(st: State, domain: String) -> CensorshipReport {
    let (mut server, plain) = tokio::join!(doh(&st, &domain), udp(&st, &domain));
    server.push(plain);
    let reach = match reach_address(&server) {
        Some(ip) => st.reach.https(&domain, ip).await,
        None => Reach {
            detail: "no public address to connect to".into(),
            ..Reach::default()
        },
    };
    CensorshipReport {
        domain,
        server,
        reach,
    }
}
