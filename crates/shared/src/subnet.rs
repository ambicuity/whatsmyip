// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! IPv4 subnet maths for the IP Calculator, as the design computes it.

use std::net::Ipv4Addr;

/// An IPv4 address with its prefix; addresses are big-endian `u32`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subnet {
    pub ip: u32,
    pub prefix: u8,
    pub mask: u32,
    pub network: u32,
    pub broadcast: u32,
}

impl Subnet {
    /// `None` when `prefix` is over 32.
    pub fn new(ip: Ipv4Addr, prefix: u8) -> Option<Subnet> {
        if prefix > 32 {
            return None;
        }
        let (ip, mask) = (u32::from(ip), mask_of(prefix));
        let network = ip & mask;
        Some(Subnet {
            ip,
            prefix,
            mask,
            network,
            broadcast: network | !mask,
        })
    }

    /// Usable hosts: /32 → 1, /31 → 2 (point-to-point), else all but network and broadcast.
    pub fn hosts(&self) -> u64 {
        match self.prefix {
            32 => 1,
            31 => 2,
            p => (1u64 << (32 - u32::from(p))) - 2,
        }
    }

    pub fn first(&self) -> u32 {
        if self.prefix >= 31 {
            self.network
        } else {
            self.network + 1
        }
    }

    pub fn last(&self) -> u32 {
        if self.prefix >= 31 {
            self.broadcast
        } else {
            self.broadcast - 1
        }
    }

    pub fn wildcard(&self) -> u32 {
        !self.mask
    }

    /// Classful label by first octet, as the design shows it.
    pub fn class(&self) -> &'static str {
        match self.ip >> 24 {
            0..=127 => "Class A",
            128..=191 => "Class B",
            192..=223 => "Class C",
            224..=239 => "Class D",
            _ => "Class E",
        }
    }
}

pub fn mask_of(prefix: u8) -> u32 {
    match prefix {
        0 => 0,
        p => u32::MAX << (32 - u32::from(p.min(32))),
    }
}

pub fn fmt_ip(n: u32) -> String {
    Ipv4Addr::from(n).to_string()
}

/// `/24 (255.255.255.0)`.
pub fn mask_label(prefix: u8) -> String {
    format!("/{prefix} ({})", fmt_ip(mask_of(prefix)))
}

/// Four dot-separated decimal octets of up to three digits, each at most 255.
pub fn parse_ipv4_strict(s: &str) -> Option<Ipv4Addr> {
    let parts: Vec<&str> = s.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (slot, part) in octets.iter_mut().zip(&parts) {
        let digits =
            !part.is_empty() && part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit());
        *slot = if digits {
            part.parse::<u8>().ok()?
        } else {
            return None;
        };
    }
    Some(Ipv4Addr::from(octets))
}

/// One octet in binary and how many of its bits belong to the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OctetBits {
    pub bits: String,
    pub net_bits: u8,
}

pub fn octets(n: u32, prefix: u8) -> [OctetBits; 4] {
    std::array::from_fn(|i| {
        let byte = (n >> (24 - 8 * i)) & 0xFF;
        let before = 8 * i as u8;
        OctetBits {
            bits: format!("{byte:08b}"),
            net_bits: prefix.saturating_sub(before).min(8),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str, p: u8) -> Subnet {
        Subnet::new(parse_ipv4_strict(s).unwrap(), p).unwrap()
    }

    #[test]
    fn subnet_slash24_matches_design_maths() {
        let s = at("192.168.1.77", 24);
        assert_eq!(fmt_ip(s.mask), "255.255.255.0");
        assert_eq!(fmt_ip(s.network), "192.168.1.0");
        assert_eq!(fmt_ip(s.broadcast), "192.168.1.255");
        assert_eq!(
            (fmt_ip(s.first()), fmt_ip(s.last())),
            ("192.168.1.1".into(), "192.168.1.254".into())
        );
        assert_eq!(s.hosts(), 254);
        assert_eq!(s.class(), "Class C");
        assert_eq!(fmt_ip(s.wildcard()), "0.0.0.255");
        assert_eq!(mask_label(24), "/24 (255.255.255.0)");
    }

    #[test]
    fn subnet_edges_0_31_32() {
        assert_eq!(at("8.8.8.8", 0).hosts(), 4_294_967_294);
        assert_eq!(fmt_ip(at("8.8.8.8", 0).mask), "0.0.0.0");
        let s31 = at("10.0.0.5", 31);
        assert_eq!(
            (s31.hosts(), s31.first(), s31.last()),
            (2, s31.network, s31.broadcast)
        );
        let s32 = at("10.0.0.5", 32);
        assert_eq!((s32.hosts(), fmt_ip(s32.first())), (1, "10.0.0.5".into()));
        assert!(Subnet::new(std::net::Ipv4Addr::LOCALHOST, 33).is_none());
        assert_eq!(at("240.0.0.1", 8).class(), "Class E");
    }

    #[test]
    fn strict_ipv4_rejects_bad() {
        for bad in [
            "256.1.1.1",
            "1.2.3",
            "a.b.c.d",
            "",
            "1.2.3.4.5",
            "1..2.3",
            "1234.1.1.1",
        ] {
            assert!(parse_ipv4_strict(bad).is_none(), "{bad}");
        }
        assert_eq!(
            parse_ipv4_strict(" 010.1.1.1 ").map(|a| a.to_string()),
            Some("10.1.1.1".into())
        );
    }

    #[test]
    fn octet_bits_split_at_prefix() {
        let o = octets(0xC0A8_0101, 20);
        assert_eq!(o[0].bits, "11000000");
        assert_eq!(
            [o[0].net_bits, o[1].net_bits, o[2].net_bits, o[3].net_bits],
            [8, 8, 4, 0]
        );
    }
}
