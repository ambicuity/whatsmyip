// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Header search: tools, docs pages, or an IP address, ASN or domain typed by the visitor.

use crate::catalogue::{DOC_GROUPS, Group, TOOL_GROUPS};
use std::net::IpAddr;

/// Longest valid domain name, in characters.
const MAX_DOMAIN_LEN: usize = 253;
/// Longest valid domain label, in characters.
const MAX_LABEL_LEN: usize = 63;

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    Tool(&'static str),
    Doc(&'static str),
    Ip(IpAddr),
    Asn(u32),
    Domain(String),
}

fn parse_asn(q: &str) -> Option<u32> {
    let digits = q
        .get(..2)
        .filter(|p| p.eq_ignore_ascii_case("as"))
        .map(|_| &q[2..])?;
    digits.parse().ok()
}

fn is_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_LABEL_LEN
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// True for a hostname with at least two labels and an alphabetic top-level label.
pub fn is_domain(q: &str) -> bool {
    let labels: Vec<&str> = q.split('.').collect();
    q.len() <= MAX_DOMAIN_LEN
        && labels.len() >= 2
        && labels.iter().all(|l| is_label(l))
        && labels
            .last()
            .is_some_and(|t| t.chars().all(|c| c.is_ascii_alphabetic()))
}

/// Catalogue names matching `q`: prefix matches first, then substring matches.
fn name_hits(groups: &'static [Group], q: &str) -> Vec<&'static str> {
    let names = groups.iter().flat_map(|g| g.items).map(|i| i.name);
    let (prefix, other): (Vec<_>, Vec<_>) = names
        .filter(|n| n.to_lowercase().contains(q))
        .partition(|n| n.to_lowercase().starts_with(q));
    prefix.into_iter().chain(other).collect()
}

/// Up to `limit` results for the header search box. An address, ASN or domain comes first.
pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let direct = if let Ok(ip) = q.parse::<IpAddr>() {
        Some(Hit::Ip(ip))
    } else if let Some(asn) = parse_asn(&q) {
        Some(Hit::Asn(asn))
    } else if is_domain(&q) {
        Some(Hit::Domain(q.clone()))
    } else {
        None
    };
    let tools = name_hits(TOOL_GROUPS, &q).into_iter().map(Hit::Tool);
    let docs = name_hits(DOC_GROUPS, &q).into_iter().map(Hit::Doc);
    direct
        .into_iter()
        .chain(tools)
        .chain(docs)
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn tool_name_prefix_ranks_first() {
        assert_eq!(search("speed", 8)[0], Hit::Tool("Speed Test"));
    }

    #[test]
    fn ip_address_is_recognised() {
        let ip: IpAddr = "8.8.8.8".parse().unwrap();
        assert_eq!(search("8.8.8.8", 8)[0], Hit::Ip(ip));
        assert!(matches!(search("2606:4700::1111", 8)[0], Hit::Ip(_)));
    }

    #[test]
    fn asn_is_recognised_case_insensitively() {
        assert_eq!(search("AS13335", 8)[0], Hit::Asn(13335));
        assert_eq!(search("as15169", 8)[0], Hit::Asn(15169));
    }

    #[test]
    fn domain_is_recognised() {
        assert_eq!(
            search("example.com", 8)[0],
            Hit::Domain("example.com".into())
        );
        assert_eq!(
            search(" Example.COM ", 8)[0],
            Hit::Domain("example.com".into())
        );
    }

    #[test]
    fn non_domains_are_not_domains() {
        for q in ["speed", "a..b", "-bad.com", "x.123", "has space.com"] {
            assert!(
                !search(q, 8).iter().any(|h| matches!(h, Hit::Domain(_))),
                "{q}"
            );
        }
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(search("", 8).is_empty());
        assert!(search("   ", 8).is_empty());
    }

    #[test]
    fn results_respect_limit() {
        assert!(search("t", 3).len() <= 3);
    }

    #[test]
    fn docs_pages_are_found_after_tools() {
        let hits = search("test", 20);
        let first_doc = hits.iter().position(|h| matches!(h, Hit::Doc(_)));
        let last_tool = hits.iter().rposition(|h| matches!(h, Hit::Tool(_)));
        if let (Some(d), Some(t)) = (first_doc, last_tool) {
            assert!(t < d);
        }
        assert!(search("changelog", 8).contains(&Hit::Doc("Changelog")));
    }
}
