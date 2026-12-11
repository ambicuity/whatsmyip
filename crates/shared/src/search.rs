// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Header search, as in the design's `matchesFor`: an address, ASN, MAC or domain offers the
//! tools that take it (pre-filled), then tools whose name or group matches, then docs pages.

use crate::catalogue::{DOC_GROUPS, Group, TOOL_GROUPS};
use std::net::Ipv4Addr;

/// Longest valid domain name, in characters.
const MAX_DOMAIN_LEN: usize = 253;
/// Longest valid domain label, in characters.
const MAX_LABEL_LEN: usize = 63;
/// Longest IPv4 prefix length.
const MAX_V4_PREFIX: u8 = 32;
/// Prefix the IP Calculator gets when the visitor typed a bare address (design default).
const DEFAULT_CALC_PREFIX: &str = "/24";

/// What a result opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tool(&'static str),
    Doc(&'static str),
}

/// One search result: what it opens, the group label shown beside it, its icon, and the
/// text to pre-fill in the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub target: Target,
    pub group: &'static str,
    pub icon: &'static str,
    pub input: Option<String>,
}

fn find(groups: &'static [Group], name: &str, doc: bool, input: Option<String>) -> Option<Match> {
    let (group, item) = groups
        .iter()
        .find_map(|g| g.items.iter().find(|i| i.name == name).map(|i| (g, i)))?;
    let target = if doc {
        Target::Doc(item.name)
    } else {
        Target::Tool(item.name)
    };
    let icon = if item.icon == "webrtc" {
        "i-monitor"
    } else {
        item.icon
    };
    Some(Match {
        target,
        group: group.label,
        icon,
        input,
    })
}

fn tool(name: &str, input: &str) -> Option<Match> {
    find(TOOL_GROUPS, name, false, Some(input.to_string()))
}

/// IPv4 address with an optional `/prefix`: returns the address and the calculator input.
fn parse_v4(q: &str) -> Option<(String, String)> {
    let (addr, prefix) = match q.split_once('/') {
        Some((a, p)) => (a, Some(p)),
        None => (q, None),
    };
    addr.parse::<Ipv4Addr>().ok()?;
    let calc = match prefix {
        Some(p) => {
            p.parse::<u8>().ok().filter(|n| *n <= MAX_V4_PREFIX)?;
            q.to_string()
        }
        None => format!("{addr}{DEFAULT_CALC_PREFIX}"),
    };
    Some((addr.to_string(), calc))
}

fn is_asn(q: &str) -> bool {
    q.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("as"))
        && q.len() > 2
        && q[2..].chars().all(|c| c.is_ascii_digit())
}

fn is_mac(q: &str) -> bool {
    let parts: Vec<&str> = q.split([':', '-']).collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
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

/// Tools that accept what the visitor typed, pre-filled with it.
fn direct(q: &str) -> Vec<Match> {
    let found = if let Some((addr, calc)) = parse_v4(q) {
        vec![
            tool("Bulk IP Lookup", &addr),
            tool("IP Blocklist Check", &addr),
            tool("IP Calculator", &calc),
            tool("MTR Test (Traceroute)", &addr),
        ]
    } else if is_asn(q) {
        vec![tool("ASN Profile Lookup", &q.to_uppercase())]
    } else if is_mac(q) {
        vec![tool("MAC Lookup", q)]
    } else if is_domain(q) {
        vec![
            tool("DNS Resolution", q),
            tool("Whois Search", q),
            tool("MTR Test (Traceroute)", q),
        ]
    } else {
        Vec::new()
    };
    found.into_iter().flatten().collect()
}

/// Items whose name or group label contains `ql` (lower-case).
fn by_name(groups: &'static [Group], ql: &str, doc: bool) -> Vec<Match> {
    groups
        .iter()
        .flat_map(|g| g.items.iter().map(move |i| (g, i)))
        .filter(|(g, i)| i.name.to_lowercase().contains(ql) || g.label.to_lowercase().contains(ql))
        .filter_map(|(_, i)| find(groups, i.name, doc, None))
        .collect()
}

/// Up to `limit` results for the header search box, without duplicate targets.
pub fn search(query: &str, limit: usize) -> Vec<Match> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let ql = q.to_lowercase();
    let all = direct(q)
        .into_iter()
        .chain(by_name(TOOL_GROUPS, &ql, false))
        .chain(by_name(DOC_GROUPS, &ql, true));
    let mut out: Vec<Match> = Vec::new();
    for m in all {
        if out.len() == limit {
            break;
        }
        if !out.iter().any(|o| o.target == m.target) {
            out.push(m);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(q: &str) -> Vec<(&'static str, Option<String>)> {
        search(q, 8)
            .into_iter()
            .filter_map(|m| match m.target {
                Target::Tool(t) => Some((t, m.input)),
                Target::Doc(_) => None,
            })
            .collect()
    }

    #[test]
    fn tool_name_matches_and_shows_its_group() {
        let m = &search("speed", 8)[0];
        assert_eq!(m.target, Target::Tool("Speed Test"));
        assert_eq!(m.group, "IP INFOS & NETWORK");
        assert_eq!(m.icon, "icon-speed");
        assert_eq!(m.input, None);
    }

    #[test]
    fn group_label_matches_its_tools() {
        let found = tools("security & audit");
        assert_eq!(found.len(), 8);
        assert_eq!(found[0].0, "Invisibility Test");
        assert!(found.iter().any(|f| f.0 == "Port Check"), "{found:?}");
    }

    #[test]
    fn ipv4_offers_lookup_blocklist_calculator_and_mtr() {
        let found = tools("8.8.8.8");
        assert_eq!(
            found[..4],
            [
                ("Bulk IP Lookup", Some("8.8.8.8".into())),
                ("IP Blocklist Check", Some("8.8.8.8".into())),
                ("IP Calculator", Some("8.8.8.8/24".into())),
                ("MTR Test (Traceroute)", Some("8.8.8.8".into())),
            ]
        );
    }

    #[test]
    fn ipv4_with_prefix_keeps_the_prefix_for_the_calculator() {
        let found = tools("10.0.0.0/8");
        assert_eq!(found[0], ("Bulk IP Lookup", Some("10.0.0.0".into())));
        assert_eq!(found[2], ("IP Calculator", Some("10.0.0.0/8".into())));
    }

    #[test]
    fn invalid_ipv4_is_not_treated_as_an_address() {
        assert!(tools("999.1.1.1").is_empty());
        assert!(tools("1.2.3.4/33").is_empty());
    }

    #[test]
    fn asn_opens_the_asn_profile_uppercased() {
        assert_eq!(
            tools("as13335")[0],
            ("ASN Profile Lookup", Some("AS13335".into()))
        );
    }

    #[test]
    fn mac_address_opens_mac_lookup() {
        assert_eq!(
            tools("00:1A:2b:3c:4d:5e")[0],
            ("MAC Lookup", Some("00:1A:2b:3c:4d:5e".into()))
        );
        assert_eq!(tools("00-1a-2b-3c-4d-5e")[0].0, "MAC Lookup");
    }

    #[test]
    fn domain_offers_dns_whois_and_mtr() {
        let found = tools(" Example.com ");
        assert_eq!(
            found[..3],
            [
                ("DNS Resolution", Some("Example.com".into())),
                ("Whois Search", Some("Example.com".into())),
                ("MTR Test (Traceroute)", Some("Example.com".into())),
            ]
        );
    }

    #[test]
    fn non_domains_are_not_domains() {
        for q in ["a..b", "-bad.com", "x.123", "has space.com"] {
            assert!(!is_domain(q), "{q}");
        }
        assert!(is_domain("sub.example.co.uk"));
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(search("", 8).is_empty());
        assert!(search("   ", 8).is_empty());
    }

    #[test]
    fn results_respect_limit_and_have_no_duplicates() {
        assert!(search("t", 3).len() <= 3);
        let m = search("8.8.8.8", 8);
        let names: Vec<_> = m.iter().map(|x| x.target).collect();
        let mut dedup = names.clone();
        dedup.dedup();
        assert_eq!(names.len(), dedup.len());
    }

    #[test]
    fn docs_pages_come_after_tools() {
        let m = search("changelog", 8);
        assert_eq!(m[0].target, Target::Doc("Changelog"));
        assert_eq!(m[0].group, "DOCUMENTATION");
        let mixed = search("test", 20);
        let first_doc = mixed
            .iter()
            .position(|m| matches!(m.target, Target::Doc(_)));
        let last_tool = mixed
            .iter()
            .rposition(|m| matches!(m.target, Target::Tool(_)));
        if let (Some(d), Some(t)) = (first_doc, last_tool) {
            assert!(t < d);
        }
    }
}
