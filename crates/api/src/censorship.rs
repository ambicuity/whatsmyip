// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The server's side of the censorship check: one A query through each public DoH
//! resolver and plain UDP, each answer tagged with its network, and HTTPS reach. Every
//! query is uncached and bounded by the check's time limit, so a slow leg reads failed
//! instead of losing the whole report.

use crate::State;
use crate::resolvers::{Outcome, Proto, SPECS, Target, endpoint_samples, left, targets};
use shared::api::{CensorshipReport, Reach, Vantage};
use shared::validate::is_public;
use std::net::{IpAddr, Ipv4Addr};
use tokio::time::Instant;

/// Share of the route's time limit for the DNS queries.
const DNS_SHARE: f64 = 0.45;
/// Share for DNS plus the HTTPS reach that follows it.
const TOTAL_SHARE: f64 = 0.9;
/// Cloudflare over plain DNS: the unencrypted path an on-path box can rewrite.
const CLOUDFLARE_UDP: Target = Target {
    ip: IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
    host: "one.one.one.one",
    proto: Proto::Udp,
};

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
async fn doh(st: &State, domain: &str, until: Instant) -> Vec<Vantage> {
    let mut set = tokio::task::JoinSet::new();
    for (i, spec) in SPECS.iter().enumerate() {
        let (st, domain) = (st.clone(), domain.to_string());
        set.spawn(async move {
            let endpoints = targets(spec, st.dns.as_ref(), until).await;
            let doh = endpoints.iter().find(|(p, _)| *p == Proto::Doh)?;
            let (outcome, ms) = endpoint_samples(st.probe.as_ref(), doh.1, &domain, 1, until)
                .await
                .pop()
                .unwrap_or((Outcome::Failed, None));
            Some((i, vantage(&st, format!("{} DoH", spec.name), outcome, ms)))
        });
    }
    let mut found: Vec<(usize, Vantage)> = set.join_all().await.into_iter().flatten().collect();
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().map(|(_, v)| v).collect()
}

/// Plain DNS over UDP through Cloudflare, uncached, as an on-path box would see it.
async fn udp(st: &State, domain: &str, until: Instant) -> Vantage {
    let (outcome, ms) = endpoint_samples(st.probe.as_ref(), Some(CLOUDFLARE_UDP), domain, 1, until)
        .await
        .pop()
        .unwrap_or((Outcome::Failed, None));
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

fn failed_reach(detail: &str) -> Reach {
    Reach {
        detail: detail.into(),
        ..Reach::default()
    }
}

pub async fn check(st: State, domain: String) -> CensorshipReport {
    let start = Instant::now();
    let dns_until = start + st.probe_timeout.mul_f64(DNS_SHARE);
    let end = start + st.probe_timeout.mul_f64(TOTAL_SHARE);
    let (mut server, plain) =
        tokio::join!(doh(&st, &domain, dns_until), udp(&st, &domain, dns_until));
    server.push(plain);
    let reach = match reach_address(&server) {
        Some(ip) => tokio::time::timeout(left(end), st.reach.https(&domain, ip))
            .await
            .unwrap_or_else(|_| failed_reach("timed out")),
        None if server.iter().any(|v| v.outcome == "nxdomain")
            && !server.iter().any(|v| v.outcome == "answers") =>
        {
            failed_reach("the name does not exist (NXDOMAIN)")
        }
        None => failed_reach("no public address to connect to"),
    };
    CensorshipReport {
        domain,
        server,
        reach,
    }
}
