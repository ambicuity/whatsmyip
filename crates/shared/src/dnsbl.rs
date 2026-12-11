// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS blocklists (DNSBL): which lists are asked, the query name for an address, and what an
//! answer means. A list is counted only when it answers its own test entry (127.0.0.2).

use std::net::{IpAddr, Ipv4Addr};

/// The standard test entry every list here must report as listed.
pub const TEST_IP: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// Whether a list's answer counts towards the verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// Lists single addresses for what they sent; counted.
    Listing,
    /// Lists whole providers or countries; shown apart and never counted.
    Network,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Self::Listing => "listing",
            Self::Network => "network",
        }
    }
}

/// One DNS blocklist: display name, zone, whether it answers for IPv6, and its tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct List {
    pub name: &'static str,
    pub zone: &'static str,
    pub v6: bool,
    pub tier: Tier,
}

const fn listing(name: &'static str, zone: &'static str, v6: bool) -> List {
    List {
        name,
        zone,
        v6,
        tier: Tier::Listing,
    }
}

const fn network(name: &'static str, zone: &'static str) -> List {
    List {
        name,
        zone,
        v6: false,
        tier: Tier::Network,
    }
}

/// Free to query at low volume; lists that need an account (AbuseIPDB, Project Honey Pot)
/// are not used, nor are lists that have closed (CBL, Manitu). `Listing` entries come first,
/// then `Network`; the report keeps this order.
///
/// Probe from the server, each zone asked for 127.0.0.2 (must be listed) and 127.0.0.1
/// (must not be):
/// - 2026-12-10, first 22 `Listing` entries: all passed.
/// - 2026-12-10, second round: MetuNet, NoSolicitado, MXRBL and Pedantic passed and were
///   added as `Listing`; UCEPROTECT L2 and L3, SEM Backscatter and Korea Services passed and
///   were added as `Network`. `z.mailspike.net` passed but is left out (Mailspike is already
///   here). No answer, left out: dnsbl.sorbs.net, all.spamrats.com, db.wpbl.info,
///   bl.drmx.org, dnsrbl.swinog.ch, combined.abuse.ch, dnsbl.inps.de,
///   rbl.realtimeblacklist.com, rbl.rbldns.ru, bl.fmb.la, dnsbl.cobion.com, spamrbl.imp.ch,
///   wormrbl.imp.ch. IPv6 test entries: DroneBL and blocklist.de did not answer, so only
///   Spamhaus is asked for IPv6 addresses.
pub const LISTS: [List; 30] = [
    listing("Spamhaus ZEN", "zen.spamhaus.org", true),
    listing("SpamCop", "bl.spamcop.net", false),
    listing("Barracuda BRBL", "b.barracudacentral.org", false),
    listing("PSBL", "psbl.surriel.com", false),
    listing("UCEPROTECT L1", "dnsbl-1.uceprotect.net", false),
    listing("DroneBL", "dnsbl.dronebl.org", false),
    listing("Mailspike", "bl.mailspike.net", false),
    listing("s5h", "all.s5h.net", false),
    listing("blocklist.de", "bl.blocklist.de", false),
    listing("SPFBL", "dnsbl.spfbl.net", false),
    listing("InterServer", "rbl.interserver.net", false),
    listing("NordSpam", "bl.nordspam.com", false),
    listing("Spam Eating Monkey", "bl.spameatingmonkey.net", false),
    listing("GBUdb Truncate", "truncate.gbudb.net", false),
    listing("0spam", "bl.0spam.org", false),
    listing("TTK PTE", "singular.ttk.pte.hu", false),
    listing("Schulte", "rbl.schulte.org", false),
    listing("JustSpam", "dnsbl.justspam.org", false),
    listing("Kempt", "dnsbl.kempt.net", false),
    listing("Fabel", "spamsources.fabel.dk", false),
    listing("Scientific Spam", "bl.scientificspam.net", false),
    listing("ZapBL", "dnsbl.zapbl.net", false),
    listing("MetuNet", "rbl.metunet.com", false),
    listing("NoSolicitado", "bl.nosolicitado.org", false),
    listing("MXRBL", "bl.mxrbl.com", false),
    listing("Pedantic", "spam.pedantic.org", false),
    network("UCEPROTECT L2", "dnsbl-2.uceprotect.net"),
    network("UCEPROTECT L3", "dnsbl-3.uceprotect.net"),
    network("SEM Backscatter", "backscatter.spameatingmonkey.net"),
    network("Korea Services", "korea.services.net"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListState {
    Listed,
    Clean,
    /// A policy listing (Spamhaus PBL, SPFBL's end-user code): the range is not expected to
    /// send mail directly, which is normal for home connections. Answered, never counted.
    Policy,
    /// Refused, an error code (127.255.255.x), or anything that is not a listing.
    NoAnswer,
}

impl ListState {
    pub fn name(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::Clean => "clean",
            Self::Policy => "policy",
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

/// Answers that say what kind of connection an address is, not how it behaved: a policy
/// listing, per each list's own documentation. Spamhaus ZEN: 127.0.0.10 and .11 (PBL, end
/// user ranges). SPFBL: 127.0.0.4 ("Not a mail server: a residential connection, a NAT
/// router or a dynamic IP").
const POLICY_CODES: [(&str, &[Ipv4Addr]); 2] = [
    (
        "zen.spamhaus.org",
        &[Ipv4Addr::new(127, 0, 0, 10), Ipv4Addr::new(127, 0, 0, 11)],
    ),
    ("dnsbl.spfbl.net", &[Ipv4Addr::new(127, 0, 0, 4)]),
];

/// [`state`] for the list whose public zone is `zone`: an answer made only of that list's
/// policy codes is [`ListState::Policy`].
pub fn state_in(zone: &str, answers: &[Ipv4Addr]) -> ListState {
    let codes = POLICY_CODES
        .iter()
        .find(|(z, _)| *z == zone)
        .map_or(&[][..], |(_, c)| *c);
    let policy_only = !answers.is_empty() && answers.iter().all(|a| codes.contains(a));
    if policy_only {
        ListState::Policy
    } else {
        state(answers)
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
        let mut zones: Vec<_> = LISTS.iter().map(|l| l.zone).collect();
        zones.sort_unstable();
        zones.dedup();
        assert_eq!(zones.len(), LISTS.len());
    }

    #[test]
    fn listings_come_before_network_wide_lists() {
        let first_network = LISTS.iter().position(|l| l.tier == Tier::Network);
        let first_network = first_network.unwrap();
        assert!(
            LISTS[..first_network]
                .iter()
                .all(|l| l.tier == Tier::Listing)
        );
        assert!(
            LISTS[first_network..]
                .iter()
                .all(|l| l.tier == Tier::Network)
        );
        let count = |t: Tier| LISTS.iter().filter(|l| l.tier == t).count();
        assert_eq!((count(Tier::Listing), count(Tier::Network)), (26, 4));
    }

    #[test]
    fn network_wide_lists_are_the_provider_and_country_lists() {
        let network: Vec<_> = LISTS
            .iter()
            .filter(|l| l.tier == Tier::Network)
            .map(|l| l.zone)
            .collect();
        assert_eq!(
            network,
            [
                "dnsbl-2.uceprotect.net",
                "dnsbl-3.uceprotect.net",
                "backscatter.spameatingmonkey.net",
                "korea.services.net",
            ]
        );
        assert_eq!(Tier::Listing.name(), "listing");
        assert_eq!(Tier::Network.name(), "network");
    }

    #[test]
    fn names_are_short_and_zones_are_plain_domains() {
        for l in LISTS {
            assert!(!l.name.is_empty() && l.name.len() <= 24, "{}", l.name);
            assert!(crate::validate::parse_domain(l.zone).is_ok(), "{}", l.zone);
        }
    }

    #[test]
    fn spamhaus_policy_codes_are_their_own_state() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let zen = "zen.spamhaus.org";
        assert_eq!(state_in(zen, &[ip("127.0.0.10")]), ListState::Policy);
        assert_eq!(
            state_in(zen, &[ip("127.0.0.11"), ip("127.0.0.10")]),
            ListState::Policy
        );
        assert_eq!(
            state_in(zen, &[ip("127.0.0.10"), ip("127.0.0.4")]),
            ListState::Listed,
            "a policy code beside a real listing is listed"
        );
        assert_eq!(state_in(zen, &[ip("127.0.0.2")]), ListState::Listed);
        assert_eq!(state_in(zen, &[]), ListState::Clean);
        assert_eq!(state_in(zen, &[ip("127.255.255.254")]), ListState::NoAnswer);
        // Only Spamhaus means "policy" by these codes.
        assert_eq!(
            state_in("bl.spamcop.net", &[ip("127.0.0.10")]),
            ListState::Listed
        );
        assert_eq!(ListState::Policy.name(), "policy");
    }

    #[test]
    fn spfbl_end_user_code_is_a_policy_listing() {
        // SPFBL's own table: 127.0.0.4 "Not a mail server: a residential connection, a NAT
        // router or a dynamic IP"; .2 bad reputation, .3 suspicious, .5 range without a
        // working abuse team.
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let spfbl = "dnsbl.spfbl.net";
        assert_eq!(state_in(spfbl, &[ip("127.0.0.4")]), ListState::Policy);
        assert_eq!(state_in(spfbl, &[ip("127.0.0.2")]), ListState::Listed);
        assert_eq!(state_in(spfbl, &[ip("127.0.0.3")]), ListState::Listed);
        assert_eq!(state_in(spfbl, &[ip("127.0.0.5")]), ListState::Listed);
        assert_eq!(
            state_in(spfbl, &[ip("127.0.0.10")]),
            ListState::Listed,
            "Spamhaus's codes mean nothing special here"
        );
        assert_eq!(
            state_in("zen.spamhaus.org", &[ip("127.0.0.4")]),
            ListState::Listed,
            "and SPFBL's mean nothing special to Spamhaus"
        );
    }
}
