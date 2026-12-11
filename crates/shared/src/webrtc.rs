// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! WebRTC ICE candidates: parsing, address classes and the leak verdict.

use crate::results::LeakResult;
use std::net::IpAddr;

/// ICE candidate type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Host,
    Srflx,
    Prflx,
    Relay,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Host => "host",
            Kind::Srflx => "srflx",
            Kind::Prflx => "prflx",
            Kind::Relay => "relay",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        match word {
            "host" => Some(Kind::Host),
            "srflx" => Some(Kind::Srflx),
            "prflx" => Some(Kind::Prflx),
            "relay" => Some(Kind::Relay),
            _ => None,
        }
    }
}

/// One gathered candidate: type, transport (`udp`/`tcp`), port and address (an IP, or an
/// mDNS `….local` name the browser uses to hide the local address).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Candidate {
    pub kind: Kind,
    pub proto: String,
    pub port: u16,
    pub addr: String,
}

/// An mDNS name as browsers make them: letters, digits and hyphens, then `.local`.
fn is_mdns(addr: &str) -> bool {
    addr.strip_suffix(".local").is_some_and(|name| {
        !name.is_empty()
            && name.len() <= 63
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// Parses an SDP candidate line (`candidate:…` or `a=candidate:…`); `None` if malformed.
pub fn parse(line: &str) -> Option<Candidate> {
    let body = line.trim().strip_prefix("a=").unwrap_or(line.trim());
    let mut words = body.strip_prefix("candidate:")?.split_ascii_whitespace();
    let _foundation = words.next()?;
    let _component = words.next()?;
    let proto = words.next()?.to_ascii_lowercase();
    if proto != "udp" && proto != "tcp" {
        return None;
    }
    let _priority = words.next()?;
    let addr = words.next()?;
    let port: u16 = words.next()?.parse().ok()?;
    if words.next()? != "typ" {
        return None;
    }
    let kind = Kind::from_word(words.next()?)?;
    if addr.parse::<IpAddr>().is_err() && !is_mdns(addr) {
        return None;
    }
    Some(Candidate {
        kind,
        proto,
        port,
        addr: addr.to_string(),
    })
}

/// What kind of address a candidate shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// An mDNS name: the local address is hidden.
    Mdns,
    /// RFC 1918 IPv4 or IPv6 unique-local.
    Private,
    /// Carrier-grade NAT (100.64.0.0/10).
    Cgnat,
    LinkLocal,
    /// Loopback or unspecified.
    Loopback,
    Public,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::Mdns => "mDNS (hidden)",
            Class::Private => "Private LAN",
            Class::Cgnat => "Carrier NAT",
            Class::LinkLocal => "Link-local",
            Class::Loopback => "Loopback",
            Class::Public => "Public",
        }
    }
}

fn classify_ip(ip: IpAddr) -> Class {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            if v4.is_loopback() || v4.is_unspecified() {
                Class::Loopback
            } else if v4.is_private() {
                Class::Private
            } else if o[0] == 100 && (64..128).contains(&o[1]) {
                Class::Cgnat
            } else if v4.is_link_local() {
                Class::LinkLocal
            } else {
                Class::Public
            }
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            if v6.is_loopback() || v6.is_unspecified() {
                Class::Loopback
            } else if first & 0xffc0 == 0xfe80 {
                Class::LinkLocal
            } else if first & 0xfe00 == 0xfc00 {
                Class::Private
            } else {
                Class::Public
            }
        }
    }
}

/// The class of `addr`; `None` if it is neither an IP nor an mDNS name.
pub fn classify(addr: &str) -> Option<Class> {
    if is_mdns(addr) {
        return Some(Class::Mdns);
    }
    addr.parse().ok().map(classify_ip)
}

/// The leak column for one candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Not a leak, with the reason shown beside it.
    Secure(&'static str),
    /// A host candidate showing the real local address (private, unique-local, carrier
    /// NAT or link-local): the browser is not hiding it behind an mDNS name.
    Exposed,
    /// A public address the website did not see over HTTP.
    Leak,
    /// A public address of a family the website has no HTTP address for.
    Unchecked,
}

/// Same address, or for IPv6 the same /64 (temporary addresses change the host half).
fn same_network(a: IpAddr, b: IpAddr) -> bool {
    match (a, b) {
        (IpAddr::V4(x), IpAddr::V4(y)) => x == y,
        (IpAddr::V6(x), IpAddr::V6(y)) => x.segments()[..4] == y.segments()[..4],
        _ => false,
    }
}

/// Compares a candidate with the addresses the website saw over HTTP.
pub fn status(c: &Candidate, http_ips: &[IpAddr]) -> Status {
    // A relay candidate carries the TURN server's address, never the visitor's.
    if c.kind == Kind::Relay {
        return Status::Secure("(Relay IP)");
    }
    let Ok(ip) = c.addr.parse::<IpAddr>() else {
        return Status::Secure("(Hidden by mDNS)");
    };
    match classify_ip(ip) {
        Class::Public => {}
        Class::Loopback => return Status::Secure("(Loopback)"),
        Class::Private | Class::Cgnat | Class::LinkLocal if c.kind == Kind::Host => {
            return Status::Exposed;
        }
        _ => return Status::Secure("(Private IP)"),
    }
    let same_family: Vec<IpAddr> = http_ips
        .iter()
        .copied()
        .filter(|h| h.is_ipv4() == ip.is_ipv4())
        .collect();
    if same_family.is_empty() {
        Status::Unchecked
    } else if same_family.iter().any(|h| same_network(*h, ip)) {
        Status::Secure("(Matched)")
    } else {
        Status::Leak
    }
}

/// Drops repeated candidates, keeping the first of each.
pub fn dedupe(list: Vec<Candidate>) -> Vec<Candidate> {
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .filter(|c| seen.insert(c.clone()))
        .collect()
}

/// Distinct public addresses among the candidates, in order; relays (the TURN server's
/// address) are left out.
pub fn public_ips(list: &[Candidate]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in list {
        let public = c.kind != Kind::Relay && classify(&c.addr) == Some(Class::Public);
        if public && !out.contains(&c.addr) {
            out.push(c.addr.clone());
        }
    }
    out
}

impl Candidate {
    /// `UDP` / `TCP` for the protocol column.
    pub fn proto_label(&self) -> String {
        self.proto.to_ascii_uppercase()
    }
}

/// The candidate-type column: type and where it came from (`srflx / stun`).
pub fn type_label(c: &Candidate) -> String {
    match c.kind {
        Kind::Host => format!("host / {}", c.proto),
        Kind::Srflx => "srflx / stun".into(),
        Kind::Prflx => "prflx / peer".into(),
        Kind::Relay => "relay / turn".into(),
    }
}

/// The network-classification column.
pub fn net_label(c: &Candidate, s: Status) -> &'static str {
    if c.kind == Kind::Relay {
        return "TURN Relay";
    }
    let v6 = c.addr.contains(':');
    match (classify(&c.addr), s) {
        (Some(Class::Public), Status::Secure(_)) => "Public IP (Matches HTTP)",
        (Some(Class::Public), Status::Leak) => "Public IP (Differs from HTTP)",
        (Some(Class::Public), Status::Unchecked | Status::Exposed) => "Public IP",
        (Some(Class::Mdns), _) => "Hidden (mDNS)",
        (Some(Class::Private), _) if v6 => "IPv6 Unique-Local",
        (Some(Class::Private), _) => "Local Private LAN",
        (Some(Class::Cgnat), _) => "Carrier-Grade NAT",
        (Some(Class::LinkLocal), _) if v6 => "IPv6 Link-Local",
        (Some(Class::LinkLocal), _) => "Link-Local",
        (Some(Class::Loopback), _) => "Loopback",
        (None, _) => "Unknown",
    }
}

/// How many candidates leak an address the website did not see.
pub fn leak_count(list: &[Candidate], http_ips: &[IpAddr]) -> usize {
    list.iter()
        .filter(|c| status(c, http_ips) == Status::Leak)
        .count()
}

/// The WebRTC half of a leak result; the DNS fields stay empty.
pub fn verdict(list: &[Candidate], http_ips: &[IpAddr]) -> LeakResult {
    let local = list.iter().find(|c| status(c, http_ips) == Status::Exposed);
    LeakResult {
        webrtc_leak: Some(list.iter().any(|c| status(c, http_ips) == Status::Leak)),
        local_ip: local.map(|c| c.addr.clone()),
        dns_servers: None,
        dns_leaks: None,
    }
}

/// What WebRTC gave away, worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exposure {
    /// A public address other than the one seen over HTTP.
    PublicIp,
    /// No public leak, but a host candidate showed the real local address.
    LocalIp,
    /// Neither: local addresses hidden (mDNS) and public ones matched.
    Hidden,
}

impl Exposure {
    /// No public leak and no local address exposed.
    pub fn shielded(self) -> bool {
        self == Exposure::Hidden
    }
}

/// The WebRTC exposure in a leak result; `None` until the WebRTC test ran.
pub fn exposure(l: &LeakResult) -> Option<Exposure> {
    Some(match l.webrtc_leak? {
        true => Exposure::PublicIp,
        false if l.local_ip.is_some() => Exposure::LocalIp,
        false => Exposure::Hidden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRFLX: &str = "candidate:842163049 1 udp 1677729535 81.2.69.142 53412 typ srflx raddr 0.0.0.0 rport 0 generation 0 ufrag abcd network-cost 999";
    const MDNS: &str = "a=candidate:1 1 udp 2122260223 2f1e3c4d-1a2b-4c3d-9e8f-0123456789ab.local 50000 typ host generation 0";
    const V6: &str =
        "candidate:2 1 UDP 1686052607 2001:db8:1:2::5 60001 typ srflx raddr :: rport 0";
    const HOST_TCP: &str = "candidate:3 1 tcp 1518280447 192.168.1.20 9 typ host tcptype active";

    fn ips(list: &[&str]) -> Vec<IpAddr> {
        list.iter().map(|s| s.parse().unwrap()).collect()
    }

    #[test]
    fn parses_host_srflx_mdns_and_ipv6_candidates() {
        let c = parse(SRFLX).unwrap();
        assert_eq!(
            (c.kind, c.proto.as_str(), c.port, c.addr.as_str()),
            (Kind::Srflx, "udp", 53412, "81.2.69.142")
        );
        let m = parse(MDNS).unwrap();
        assert_eq!((m.kind, m.port), (Kind::Host, 50000));
        assert!(m.addr.ends_with(".local"));
        let v6 = parse(V6).unwrap();
        assert_eq!(
            (v6.proto.as_str(), v6.addr.as_str()),
            ("udp", "2001:db8:1:2::5")
        );
        assert_eq!(parse(HOST_TCP).unwrap().proto, "tcp");
        assert_eq!(Kind::Srflx.label(), "srflx");
    }

    #[test]
    fn rejects_malformed_candidates() {
        for bad in [
            "",
            "candidate:",
            "candidate:1 1 udp 1 81.2.69.142 notaport typ host",
            "candidate:1 1 udp 1 81.2.69.142 70000 typ host",
            "candidate:1 1 sctp 1 81.2.69.142 5000 typ host",
            "candidate:1 1 udp 1 81.2.69.142 5000 typ bogus",
            "candidate:1 1 udp 1 not-an-ip 5000 typ host",
            "candidate:1 1 udp 1 <script>.local 5000 typ host",
            "hello world",
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn classifies_private_cgnat_linklocal_ula_public() {
        let cases = [
            ("abc.local", Class::Mdns),
            ("10.1.2.3", Class::Private),
            ("172.16.0.1", Class::Private),
            ("192.168.1.45", Class::Private),
            ("100.64.0.1", Class::Cgnat),
            ("169.254.1.1", Class::LinkLocal),
            ("fe80::1", Class::LinkLocal),
            ("fd00::1", Class::Private),
            ("127.0.0.1", Class::Loopback),
            ("::1", Class::Loopback),
            ("0.0.0.0", Class::Loopback),
            ("81.2.69.142", Class::Public),
            ("2001:db8::1", Class::Public),
        ];
        for (addr, want) in cases {
            assert_eq!(classify(addr), Some(want), "{addr}");
        }
        assert_eq!(classify("nonsense"), None);
    }

    #[test]
    fn leak_only_when_public_differs_from_http() {
        let c = parse(SRFLX).unwrap();
        assert_eq!(
            status(&c, &ips(&["81.2.69.142"])),
            Status::Secure("(Matched)")
        );
        assert_eq!(status(&c, &ips(&["81.2.69.160"])), Status::Leak);
        // No HTTP address of the same family: cannot compare, never a leak.
        assert_eq!(status(&c, &ips(&["2001:db8::9"])), Status::Unchecked);
        assert_eq!(status(&c, &[]), Status::Unchecked);
        // IPv6 compared by /64 (temporary addresses change the host part).
        let v6 = parse(V6).unwrap();
        assert_eq!(
            status(&v6, &ips(&["2001:db8:1:2::aaaa"])),
            Status::Secure("(Matched)")
        );
        assert_eq!(status(&v6, &ips(&["2001:db8:9:9::1"])), Status::Leak);
    }

    #[test]
    fn mdns_is_secure_but_a_real_lan_address_is_exposed() {
        let http = ips(&["81.2.69.142"]);
        assert_eq!(
            status(&parse(MDNS).unwrap(), &http),
            Status::Secure("(Hidden by mDNS)")
        );
        // mDNS hiding off: the host candidate is the real local address.
        for addr in [
            "192.168.254.56",
            "fd74::1",
            "100.64.3.4",
            "169.254.9.9",
            "fe80::1",
        ] {
            let line = format!("candidate:7 1 udp 2122260223 {addr} 50000 typ host");
            assert_eq!(
                status(&parse(&line).unwrap(), &http),
                Status::Exposed,
                "{addr}"
            );
        }
        assert_eq!(status(&parse(HOST_TCP).unwrap(), &http), Status::Exposed);
        // A relay's address is the TURN server's, never the visitor's.
        let relay = parse("candidate:9 1 udp 1 10.0.0.9 443 typ relay").unwrap();
        assert_eq!(status(&relay, &http), Status::Secure("(Relay IP)"));
        let lo = parse("candidate:9 1 udp 1 127.0.0.1 5000 typ host").unwrap();
        assert_eq!(status(&lo, &http), Status::Secure("(Loopback)"));
    }

    #[test]
    fn exposure_ranks_public_leak_over_local_address() {
        let r = |leak: Option<bool>, local: Option<&str>| LeakResult {
            webrtc_leak: leak,
            local_ip: local.map(str::to_string),
            dns_servers: None,
            dns_leaks: None,
        };
        assert_eq!(exposure(&r(None, None)), None);
        assert_eq!(exposure(&r(Some(false), None)), Some(Exposure::Hidden));
        assert_eq!(
            exposure(&r(Some(false), Some("192.168.1.2"))),
            Some(Exposure::LocalIp)
        );
        assert_eq!(
            exposure(&r(Some(true), Some("192.168.1.2"))),
            Some(Exposure::PublicIp)
        );
        assert!(Exposure::Hidden.shielded());
        assert!(!Exposure::LocalIp.shielded());
        assert!(!Exposure::PublicIp.shielded());
    }

    #[test]
    fn duplicates_collapse_in_order() {
        let list = vec![
            parse(SRFLX).unwrap(),
            parse(MDNS).unwrap(),
            parse(SRFLX).unwrap(),
        ];
        let d = dedupe(list);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].kind, Kind::Srflx);
    }

    #[test]
    fn verdict_reports_leak_and_first_local_address() {
        let list = vec![
            parse(MDNS).unwrap(),
            parse(HOST_TCP).unwrap(),
            parse(SRFLX).unwrap(),
        ];
        let v = verdict(&list, &ips(&["81.2.69.142"]));
        assert_eq!(v.webrtc_leak, Some(false));
        assert_eq!(v.local_ip.as_deref(), Some("192.168.1.20"));
        // Only a host candidate exposes the local address; a relay's never does.
        let relay = parse("candidate:9 1 udp 1 10.0.0.9 443 typ relay").unwrap();
        assert_eq!(verdict(&[relay], &[]).local_ip, None);
        assert_eq!((v.dns_servers, v.dns_leaks), (None, None));
        assert_eq!(verdict(&list, &ips(&["81.2.69.1"])).webrtc_leak, Some(true));
        assert_eq!(verdict(&[parse(MDNS).unwrap()], &[]).local_ip, None);
    }

    #[test]
    fn public_ips_lists_distinct_public_addresses() {
        let list = vec![
            parse(SRFLX).unwrap(),
            parse(HOST_TCP).unwrap(),
            parse(SRFLX).unwrap(),
        ];
        assert_eq!(public_ips(&list), vec!["81.2.69.142".to_string()]);
    }

    #[test]
    fn table_labels_follow_the_design() {
        let srflx = parse(SRFLX).unwrap();
        let host = parse(HOST_TCP).unwrap();
        let mdns = parse(MDNS).unwrap();
        let v6ll = parse("candidate:9 1 udp 1 fe80::1 5000 typ host").unwrap();
        let relay = parse("candidate:9 1 udp 1 81.2.69.1 443 typ relay").unwrap();
        assert_eq!(type_label(&srflx), "srflx / stun");
        assert_eq!(type_label(&host), "host / tcp");
        assert_eq!(type_label(&relay), "relay / turn");
        assert_eq!(srflx.proto_label(), "UDP");
        let http = ips(&["81.2.69.142"]);
        assert_eq!(
            net_label(&srflx, status(&srflx, &http)),
            "Public IP (Matches HTTP)"
        );
        assert_eq!(
            net_label(&srflx, Status::Leak),
            "Public IP (Differs from HTTP)"
        );
        assert_eq!(net_label(&srflx, Status::Unchecked), "Public IP");
        assert_eq!(net_label(&host, status(&host, &http)), "Local Private LAN");
        assert_eq!(net_label(&mdns, status(&mdns, &http)), "Hidden (mDNS)");
        assert_eq!(net_label(&v6ll, status(&v6ll, &http)), "IPv6 Link-Local");
        assert_eq!(net_label(&relay, Status::Unchecked), "TURN Relay");
    }

    #[test]
    fn leak_count_counts_leaking_candidates() {
        let list = vec![
            parse(SRFLX).unwrap(),
            parse(V6).unwrap(),
            parse(MDNS).unwrap(),
        ];
        assert_eq!(
            leak_count(&list, &ips(&["81.2.69.1", "2001:db8:1:2::1"])),
            1
        );
        assert_eq!(leak_count(&list, &ips(&["81.2.69.1", "2001:db8:7::1"])), 2);
    }

    #[test]
    fn relay_candidates_are_the_servers_address_not_a_leak() {
        let relay = parse(
            "candidate:9 1 udp 41885439 198.51.100.20 443 typ relay raddr 81.2.69.142 rport 61000",
        )
        .unwrap();
        let http = ips(&["81.2.69.142"]);
        assert_eq!(status(&relay, &http), Status::Secure("(Relay IP)"));
        assert_eq!(leak_count(std::slice::from_ref(&relay), &http), 0);
        assert!(public_ips(std::slice::from_ref(&relay)).is_empty());
        assert_eq!(verdict(&[relay], &http).webrtc_leak, Some(false));
    }
}
