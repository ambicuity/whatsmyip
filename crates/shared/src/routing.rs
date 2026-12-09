// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Rule / Routing check: do the addresses seen through Cloudflare, through the IPv4
//! host directly and through STUN agree? Only addresses of the same family are compared.

use std::net::IpAddr;

/// What each path reported; `stun` holds every server-reflexive address.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathCheck {
    pub via_cf: Option<IpAddr>,
    pub direct_v4: Option<IpAddr>,
    pub stun: Vec<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing was measured.
    NotRun,
    /// Every same-family pair agrees.
    Matched,
    /// These paths showed a different address than the Cloudflare one (or than IPv4
    /// direct, for STUN when Cloudflare saw another family).
    Split(Vec<&'static str>),
    /// Something was measured, but no two addresses of one family to compare.
    Unverified,
}

/// The reference for a family: Cloudflare's address, else the direct IPv4 one.
fn reference(c: &PathCheck, v4: bool) -> Option<(&'static str, IpAddr)> {
    [("Cloudflare", c.via_cf), ("IPv4 direct", c.direct_v4)]
        .into_iter()
        .find_map(|(n, ip)| ip.filter(|i| i.is_ipv4() == v4).map(|i| (n, i)))
}

/// IPv4 exits must be equal; IPv6 exits match within one /64, since a host's temporary
/// (privacy) and stable addresses share it and either may answer STUN.
fn same_exit(a: IpAddr, b: IpAddr) -> bool {
    match (a, b) {
        (IpAddr::V6(a), IpAddr::V6(b)) => a.segments()[..4] == b.segments()[..4],
        _ => a == b,
    }
}

pub fn evaluate(c: &PathCheck) -> Verdict {
    if c.via_cf.is_none() && c.direct_v4.is_none() && c.stun.is_empty() {
        return Verdict::NotRun;
    }
    let paths = [("Cloudflare", c.via_cf), ("IPv4 direct", c.direct_v4)]
        .into_iter()
        .filter_map(|(n, ip)| ip.map(|i| (n, i)))
        .chain(c.stun.iter().map(|i| ("STUN", *i)));
    let (mut compared, mut split) = (false, Vec::new());
    for (name, ip) in paths {
        let Some((ref_name, ref_ip)) = reference(c, ip.is_ipv4()) else {
            continue;
        };
        if ref_name == name {
            continue;
        }
        compared = true;
        if !same_exit(ip, ref_ip) && !split.contains(&name) {
            split.push(name);
        }
    }
    match (compared, split.is_empty()) {
        (false, _) => Verdict::Unverified,
        (true, true) => Verdict::Matched,
        (true, false) => Verdict::Split(split),
    }
}

/// The Cloudflare data centre from `/cdn-cgi/trace` (`colo=SFO`).
pub fn trace_colo(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("colo="))
        .map(str::trim)
        .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn same_exit_everywhere_matches() {
        let c = PathCheck {
            via_cf: Some(ip("198.51.100.7")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![ip("198.51.100.7")],
        };
        assert_eq!(evaluate(&c), Verdict::Matched);
    }

    #[test]
    fn stun_differs_is_split() {
        let c = PathCheck {
            via_cf: Some(ip("198.51.100.7")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![ip("203.0.113.9")],
        };
        assert_eq!(evaluate(&c), Verdict::Split(vec!["STUN"]));
    }

    #[test]
    fn routing_compares_only_same_family() {
        let c = PathCheck {
            via_cf: Some(ip("2001:db8::1")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![],
        };
        assert_eq!(
            evaluate(&c),
            Verdict::Unverified,
            "v6 and v4 are not compared"
        );
        let c = PathCheck {
            via_cf: Some(ip("2001:db8::1")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![ip("198.51.100.7"), ip("2001:db8::1")],
        };
        assert_eq!(evaluate(&c), Verdict::Matched);
        let c = PathCheck {
            via_cf: Some(ip("2001:db8::1")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![ip("198.51.100.8")],
        };
        assert_eq!(evaluate(&c), Verdict::Split(vec!["STUN"]));
        let c = PathCheck {
            via_cf: Some(ip("198.51.100.1")),
            direct_v4: Some(ip("198.51.100.7")),
            stun: vec![],
        };
        assert_eq!(evaluate(&c), Verdict::Split(vec!["IPv4 direct"]));
    }

    #[test]
    fn nothing_measured_is_not_run() {
        assert_eq!(evaluate(&PathCheck::default()), Verdict::NotRun);
        let only_one = PathCheck {
            via_cf: Some(ip("198.51.100.7")),
            ..PathCheck::default()
        };
        assert_eq!(evaluate(&only_one), Verdict::Unverified);
    }

    #[test]
    fn colo_from_trace() {
        assert_eq!(trace_colo("fl=1\ncolo=SFO\n").as_deref(), Some("SFO"));
        assert_eq!(trace_colo("colo=sfo"), None);
        assert_eq!(trace_colo("colo=SFOX"), None);
        assert_eq!(trace_colo(""), None);
    }

    #[test]
    fn ipv6_privacy_addresses_in_one_prefix_match() {
        let c = PathCheck {
            via_cf: Some(ip("2001:db8:1:2::aaaa")),
            direct_v4: None,
            stun: vec![ip("2001:db8:1:2::aaaa"), ip("2001:db8:1:2::1")],
        };
        assert_eq!(evaluate(&c), Verdict::Matched);
    }

    #[test]
    fn ipv6_in_another_prefix_splits() {
        let c = PathCheck {
            via_cf: Some(ip("2001:db8:1:2::aaaa")),
            direct_v4: None,
            stun: vec![ip("2001:db8:9:9::1")],
        };
        assert_eq!(evaluate(&c), Verdict::Split(vec!["STUN"]));
    }
}
