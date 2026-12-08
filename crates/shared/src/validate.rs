// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Target validation for every API input: IPs, ASNs, MAC addresses and domains.

use crate::search::is_domain;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Why an input was refused. `Display` is the sentence shown to the visitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    Empty,
    Malformed(&'static str),
    NotPublic,
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("Nothing was given"),
            Self::Malformed(what) => write!(f, "Not a valid {what}"),
            Self::NotPublic => f.write_str(
                "Private, loopback, reserved and link-local addresses are not looked up",
            ),
        }
    }
}

impl std::error::Error for InputError {}

fn trimmed(s: &str) -> Result<&str, InputError> {
    let t = s.trim();
    if t.is_empty() {
        Err(InputError::Empty)
    } else {
        Ok(t)
    }
}

/// A public IPv4 or IPv6 address; anything else is refused.
pub fn parse_ip_target(s: &str) -> Result<IpAddr, InputError> {
    let ip: IpAddr = trimmed(s)?
        .parse()
        .map_err(|_| InputError::Malformed("IP address"))?;
    if is_public(ip) {
        Ok(ip)
    } else {
        Err(InputError::NotPublic)
    }
}

/// True for a globally routable unicast address.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped().or_else(|| embedded_v4(v6)) {
            Some(v4) => is_public_v4(v4),
            None => is_public_v6(v6),
        },
    }
}

/// The IPv4 address carried inside IPv4-compatible (`::a.b.c.d`), NAT64 (`64:ff9b::/96`)
/// and 6to4 (`2002::/16`) addresses, so they are judged by that address.
/// Teredo (`2001::/32`) hides an obfuscated client address and is refused in `is_public_v6`.
fn embedded_v4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let s = ip.segments();
    let tail = |hi: u16, lo: u16| Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo));
    let low_v4 = tail(s[6], s[7]);
    match s {
        [0, 0, 0, 0, 0, 0, _, _] if !ip.is_loopback() && !ip.is_unspecified() => Some(low_v4),
        [0x64, 0xff9b, 0, 0, 0, 0, _, _] => Some(low_v4),
        [0x2002, hi, lo, ..] => Some(tail(hi, lo)),
        _ => None,
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // CGNAT 100.64/10
        || (a == 198 && (18..20).contains(&b)) // benchmarking 198.18/15
        || (a == 192 && b == 0 && c == 0) // IETF protocol assignments
        || a >= 240; // reserved 240/4
    !special
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    let special = ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (first & 0xfe00) == 0xfc00 // unique local fc00::/7
        || (first & 0xffc0) == 0xfe80 // link-local fe80::/10
        || (first == 0x2001 && ip.segments()[1] == 0x0db8) // documentation
        || (first == 0x2001 && ip.segments()[1] == 0) // Teredo 2001::/32
        || (first == 0x64 && ip.segments()[1..3] == [0xff9b, 1]) // local-use NAT64 64:ff9b:1::/48
        || (first == 0x0100 && ip.segments()[1..4] == [0, 0, 0]); // discard 100::/64
    !special
}

/// First and last ASN of each reserved range (documentation, private, AS_TRANS, last).
const RESERVED_ASNS: [(u32, u32); 3] = [(0, 0), (23456, 23456), (64496, 131071)];
/// Private 4-byte ASNs start here and run to the end of the range.
const PRIVATE_ASN_START: u32 = 4_200_000_000;

/// An ASN in `AS13335`, `as13335` or `13335` form; reserved and private numbers are refused.
pub fn parse_asn(s: &str) -> Result<u32, InputError> {
    let t = trimmed(s)?;
    let digits = match t.get(..2) {
        Some(p) if p.eq_ignore_ascii_case("as") => &t[2..],
        _ => t,
    };
    let n: u32 = digits.parse().map_err(|_| InputError::Malformed("ASN"))?;
    let reserved = RESERVED_ASNS
        .iter()
        .any(|(lo, hi)| (*lo..=*hi).contains(&n));
    if reserved || n >= PRIVATE_ASN_START {
        return Err(InputError::Malformed("public ASN"));
    }
    Ok(n)
}

/// Hex digits of a MAC (or a 3-byte OUI prefix) in any common spelling.
fn mac_hex(t: &str) -> Option<String> {
    let groups = |sep: char, n: usize, len: usize| {
        let parts: Vec<&str> = t.split(sep).collect();
        (parts.len() == n && parts.iter().all(|p| p.len() == len)).then(|| parts.concat())
    };
    let hex = if t.contains(':') {
        groups(':', 6, 2).or_else(|| groups(':', 3, 2))
    } else if t.contains('-') {
        groups('-', 6, 2).or_else(|| groups('-', 3, 2))
    } else if t.contains('.') {
        groups('.', 3, 4)
    } else {
        Some(t.to_string())
    }?;
    let ok_len = hex.len() == 12 || hex.len() == 6;
    (ok_len && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

/// A MAC address, or a 3-byte OUI prefix padded with zeros.
pub fn parse_mac(s: &str) -> Result<[u8; 6], InputError> {
    let hex = mac_hex(trimmed(s)?).ok_or(InputError::Malformed("MAC address"))?;
    let mut out = [0u8; 6];
    for (i, byte) in out.iter_mut().enumerate().take(hex.len() / 2) {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
            .map_err(|_| InputError::Malformed("MAC address"))?;
    }
    Ok(out)
}

/// A domain, lower-cased and without the trailing dot. IDNs must be in punycode.
pub fn parse_domain(s: &str) -> Result<String, InputError> {
    let t = trimmed(s)?;
    let name = t.strip_suffix('.').unwrap_or(t).to_ascii_lowercase();
    if is_domain(&name) {
        Ok(name)
    } else {
        Err(InputError::Malformed("domain name"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    fn ip(s: &str) -> Result<IpAddr, InputError> {
        parse_ip_target(s)
    }

    #[test]
    fn public_addresses_are_accepted() {
        assert_eq!(ip("8.8.8.8").unwrap().to_string(), "8.8.8.8");
        assert_eq!(
            ip(" 2606:4700::1111 ").unwrap().to_string(),
            "2606:4700::1111"
        );
    }

    #[test]
    fn non_public_addresses_are_refused() {
        for s in [
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "127.0.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
            "ff02::1",
        ] {
            assert_eq!(ip(s), Err(InputError::NotPublic), "{s}");
        }
    }

    #[test]
    fn malformed_addresses_are_refused() {
        for s in ["999.1.1.1", "1.2.3", "", "  ", "1.2.3.4/24", "abc"] {
            assert!(
                matches!(ip(s), Err(InputError::Empty | InputError::Malformed(_))),
                "{s}"
            );
        }
    }

    #[test]
    fn asns_parse_in_all_spellings() {
        assert_eq!(parse_asn("AS13335"), Ok(13335));
        assert_eq!(parse_asn("as13335"), Ok(13335));
        assert_eq!(parse_asn(" 13335 "), Ok(13335));
    }

    #[test]
    fn reserved_and_bad_asns_are_refused() {
        for s in [
            "AS0",
            "AS23456",
            "AS64512",
            "AS65535",
            "AS4200000000",
            "ASX",
            "AS",
            "",
            "AS99999999999",
        ] {
            assert!(parse_asn(s).is_err(), "{s}");
        }
    }

    #[test]
    fn macs_parse_in_all_spellings() {
        let want = [0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e];
        for s in [
            "00:1A:2B:3C:4D:5E",
            "00-1a-2b-3c-4d-5e",
            "001a.2b3c.4d5e",
            "001A2B3C4D5E",
        ] {
            assert_eq!(parse_mac(s), Ok(want), "{s}");
        }
        assert_eq!(parse_mac("00:1A:2B"), Ok([0x00, 0x1a, 0x2b, 0, 0, 0]));
        assert_eq!(parse_mac("001A2B"), Ok([0x00, 0x1a, 0x2b, 0, 0, 0]));
    }

    #[test]
    fn bad_macs_are_refused() {
        for s in [
            "00:1A:2B:3C:4D",
            "00:1A:2B:3C:4D:5E:6F",
            "GG:1A:2B:3C:4D:5E",
            "00:1A-2B",
            "",
        ] {
            assert!(parse_mac(s).is_err(), "{s}");
        }
    }

    #[test]
    fn domains_are_normalised() {
        assert_eq!(parse_domain("Example.COM."), Ok("example.com".to_string()));
        assert_eq!(
            parse_domain(" riteshrana.engineer "),
            Ok("riteshrana.engineer".to_string())
        );
    }

    #[test]
    fn bad_domains_are_refused() {
        let long = format!("{}.com", "a".repeat(250));
        for s in [
            "localhost",
            "-a.com",
            "a..com",
            "a_b.com",
            "",
            long.as_str(),
            "1.2.3.4",
        ] {
            assert!(parse_domain(s).is_err(), "{s}");
        }
    }

    #[test]
    fn ipv6_wrapped_private_v4_refused() {
        for ip in [
            "::10.0.0.1",
            "64:ff9b::a00:1",
            "64:ff9b:1::a00:1",
            "2002:a00:1::",
            "2001::1",
            "2002:c0a8:101::1",
        ] {
            assert_eq!(parse_ip_target(ip), Err(InputError::NotPublic), "{ip}");
        }
        for ip in [
            "64:ff9b::808:808",
            "2002:808:808::1",
            "2606:4700:4700::1111",
        ] {
            assert!(parse_ip_target(ip).is_ok(), "{ip}");
        }
    }
}
