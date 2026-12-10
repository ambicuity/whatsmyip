// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS blocklists (DNSBL): which lists are asked, the query name for an address, and what an
//! answer means. A list is counted only when it answers its own test entry (127.0.0.2).

use std::net::{IpAddr, Ipv4Addr};

/// The standard test entry every list here must report as listed.
pub const TEST_IP: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// Name, zone, and whether the list answers for IPv6 addresses. Free to query at low volume;
/// lists that need an account (AbuseIPDB, Project Honey Pot) are not used, nor are lists
/// that block whole providers or countries (UCEPROTECT L2/L3) or that have closed (CBL,
/// Manitu). Each was checked from the server on 2026-12-10: it lists 127.0.0.2 and not 127.0.0.1.
pub const LISTS: [(&str, &str, bool); 22] = [
    ("Spamhaus ZEN", "zen.spamhaus.org", true),
    ("SpamCop", "bl.spamcop.net", false),
    ("Barracuda BRBL", "b.barracudacentral.org", false),
    ("PSBL", "psbl.surriel.com", false),
    ("UCEPROTECT L1", "dnsbl-1.uceprotect.net", false),
    ("DroneBL", "dnsbl.dronebl.org", false),
    ("Mailspike", "bl.mailspike.net", false),
    ("s5h", "all.s5h.net", false),
    ("blocklist.de", "bl.blocklist.de", false),
    ("SPFBL", "dnsbl.spfbl.net", false),
    ("InterServer", "rbl.interserver.net", false),
    ("NordSpam", "bl.nordspam.com", false),
    ("Spam Eating Monkey", "bl.spameatingmonkey.net", false),
    ("GBUdb Truncate", "truncate.gbudb.net", false),
    ("0spam", "bl.0spam.org", false),
    ("TTK PTE", "singular.ttk.pte.hu", false),
    ("Schulte", "rbl.schulte.org", false),
    ("JustSpam", "dnsbl.justspam.org", false),
    ("Kempt", "dnsbl.kempt.net", false),
    ("Fabel", "spamsources.fabel.dk", false),
    ("Scientific Spam", "bl.scientificspam.net", false),
    ("ZapBL", "dnsbl.zapbl.net", false),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListState {
    Listed,
    Clean,
    /// Refused, an error code (127.255.255.x), or anything that is not a listing.
    NoAnswer,
}

impl ListState {
    pub fn name(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Clean => "clean",
            Self::NoAnswer => "no_answer",
        }
    }
}

/// `d.c.b.a.zone` for IPv4; reversed nibbles for IPv6.
pub fn query_name(ip: IpAddr, zone: &str) -> String {
    let labels: Vec<String> = match ip {
        IpAddr::V4(v4) => v4.octets().iter().rev().map(u8::to_string).collect(),
        IpAddr::V6(v6) => v6
            .octets()
            .iter()
            .rev()
            .flat_map(|b| [b & 0x0f, b >> 4])
            .map(|n| format!("{n:x}"))
            .collect(),
    };
    format!("{}.{zone}", labels.join("."))
}

/// What a list's A answers mean (an empty answer is NXDOMAIN or no records: not listed).
pub fn state(answers: &[Ipv4Addr]) -> ListState {
    let listing = |a: &Ipv4Addr| {
        let [x, y, _, _] = a.octets();
        x == 127 && y != 255
    };
    if answers.is_empty() {
        ListState::Clean
    } else if answers.iter().all(listing) {
        ListState::Listed
    } else {
        ListState::NoAnswer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnsbl_query_names_v4_and_v6() {
        let v4: IpAddr = "192.0.2.10".parse().unwrap();
        assert_eq!(
            query_name(v4, "zen.spamhaus.org"),
            "10.2.0.192.zen.spamhaus.org"
        );
        let v6: IpAddr = "2001:db8::1".parse().unwrap();
        let name = query_name(v6, "zen.spamhaus.org");
        assert!(name.starts_with("1.0.0.0.0.0.0.0."), "{name}");
        assert!(name.ends_with("8.b.d.0.1.0.0.2.zen.spamhaus.org"), "{name}");
        assert_eq!(name.split('.').count(), 32 + 3);
    }

    #[test]
    fn dnsbl_codes() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        assert_eq!(state(&[ip("127.0.0.2")]), ListState::Listed);
        assert_eq!(
            state(&[ip("127.0.0.10"), ip("127.0.0.4")]),
            ListState::Listed
        );
        assert_eq!(state(&[]), ListState::Clean);
        assert_eq!(state(&[ip("127.255.255.254")]), ListState::NoAnswer);
        assert_eq!(state(&[ip("8.8.8.8")]), ListState::NoAnswer);
    }

    #[test]
    fn lists_have_unique_zones() {
        let mut zones: Vec<_> = LISTS.iter().map(|l| l.1).collect();
        zones.sort_unstable();
        zones.dedup();
        assert_eq!(zones.len(), LISTS.len());
    }
}
