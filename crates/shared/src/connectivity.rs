// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Connectivity summary: stack label, the IPv4-only host and snapshot rows.

use crate::results::ConnResult;
use crate::snapshot::Group;
use crate::webrtc::Candidate;

const NA: &str = "not available";
/// The production site; only it has a separate IPv4-only host.
const SITE_HOST: &str = "whatsmyip.riteshrana.engineer";
/// The only STUN server the site uses.
pub const STUN_HOST: &str = "stun.cloudflare.com";

/// The header label for which address families answered.
pub fn stack_label(v4: bool, v6: bool) -> &'static str {
    match (v4, v6) {
        (true, true) => "DUAL-STACK ACTIVE",
        (true, false) => "IPv4 ONLY",
        (false, true) => "IPv6 ONLY",
        (false, false) => NA,
    }
}

/// The IPv4-only origin for the page's host, or `None` (local runs use the same origin).
pub fn ipv4_origin(page_host: &str) -> Option<String> {
    (page_host == SITE_HOST).then(|| format!("https://ipv4.{SITE_HOST}"))
}

/// The visitor's IPv4 and IPv6 addresses: what the main host saw, then the IPv4-only
/// host, then public addresses STUN reported.
pub fn addresses(
    main: Option<&str>,
    v4_host: Option<&str>,
    stun_public: &[String],
) -> (Option<String>, Option<String>) {
    let parsed = |s: &str| s.parse::<std::net::IpAddr>().ok();
    let main = main.and_then(parsed);
    let pick = |want_v4: bool| {
        main.filter(|ip| ip.is_ipv4() == want_v4)
            .or_else(|| {
                v4_host
                    .and_then(parsed)
                    .filter(|ip| want_v4 && ip.is_ipv4())
            })
            .or_else(|| {
                stun_public
                    .iter()
                    .filter_map(|s| parsed(s))
                    .find(|ip| ip.is_ipv4() == want_v4)
            })
            .map(|ip| ip.to_string())
    };
    (pick(true), pick(false))
}

/// (answered, tried) over the main host, the IPv4-only host and STUN; `None` = not tried.
pub fn reachability(main: Option<bool>, v4_host: Option<bool>, stun: Option<bool>) -> (u8, u8) {
    [main, v4_host, stun]
        .iter()
        .flatten()
        .fold((0, 0), |(ok, n), r| (ok + u8::from(*r), n + 1))
}

/// A Resource Timing `nextHopProtocol` as people write it.
pub fn protocol_name(alpn: Option<&str>) -> &'static str {
    match alpn.map(str::to_ascii_lowercase).as_deref() {
        Some("h3") | Some("h3-29") => "HTTP/3",
        Some("h2") => "HTTP/2",
        Some("http/1.1") => "HTTP/1.1",
        Some("http/1.0") => "HTTP/1.0",
        _ => NA,
    }
}

fn ms(v: Option<f64>, digits: usize) -> String {
    v.map_or_else(|| NA.to_string(), |v| format!("{v:.digits$} ms"))
}

/// Snapshot rows for a connectivity run.
pub fn conn_rows(r: &ConnResult) -> Vec<Group> {
    let udp = match r.udp {
        Some(true) => "Reachable",
        Some(false) => "Blocked",
        None => NA,
    };
    let rows = [
        (
            "IPv4",
            r.v4.clone().unwrap_or_else(|| "not detected".into()),
        ),
        (
            "IPv6",
            r.v6.clone().unwrap_or_else(|| "not detected".into()),
        ),
        ("Latency", ms(r.rtt.median, 1)),
        ("Jitter", ms(r.rtt.jitter, 1)),
        (
            "Request loss",
            r.rtt
                .loss_pct
                .map_or_else(|| NA.into(), |p| format!("{p:.0}%")),
        ),
        ("Handshake", ms(r.handshake_ms, 1)),
        ("DNS lookup", ms(r.dns_ms, 1)),
        ("Protocol", protocol_name(r.protocol.as_deref()).to_string()),
        ("UDP (STUN)", udp.to_string()),
        (
            "Reachability",
            format!("{}/{} endpoints", r.reachable.0, r.reachable.1),
        ),
    ];
    let rows = rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    vec![("whatsmyip".to_string(), rows)]
}

/// Snapshot rows for a WebRTC run: one row per candidate, then the STUN timing.
pub fn webrtc_rows(cands: &[Candidate], stun_rtt_ms: Option<f64>) -> Vec<Group> {
    let mut rows: Vec<(String, String)> = cands
        .iter()
        .map(|c| (format!("{} {}", c.kind.label(), c.proto), c.addr.clone()))
        .collect();
    if rows.is_empty() {
        rows.push(("Candidates".into(), "none".into()));
    }
    rows.push(("STUN RTT".into(), ms(stun_rtt_ms, 0)));
    rows.push(("NAT type".into(), NA.into()));
    vec![(STUN_HOST.to_string(), rows)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netstats::LatencyStats;

    #[test]
    fn stack_labels() {
        assert_eq!(stack_label(true, true), "DUAL-STACK ACTIVE");
        assert_eq!(stack_label(true, false), "IPv4 ONLY");
        assert_eq!(stack_label(false, true), "IPv6 ONLY");
        assert_eq!(stack_label(false, false), NA);
    }

    #[test]
    fn ipv4_origin_production_only() {
        assert_eq!(
            ipv4_origin("whatsmyip.riteshrana.engineer").as_deref(),
            Some("https://ipv4.whatsmyip.riteshrana.engineer")
        );
        assert_eq!(ipv4_origin("localhost"), None);
        assert_eq!(ipv4_origin("127.0.0.1"), None);
        assert_eq!(
            ipv4_origin("evil.whatsmyip.riteshrana.engineer.example"),
            None
        );
    }

    fn sample() -> ConnResult {
        ConnResult {
            v4: Some("81.2.69.142".into()),
            v6: None,
            rtt: LatencyStats {
                median: Some(12.4),
                min: Some(10.0),
                jitter: Some(1.26),
                loss_pct: Some(0.0),
            },
            handshake_ms: Some(8.0),
            dns_ms: None,
            protocol: Some("h2".into()),
            udp: Some(true),
            reachable: (2, 3),
        }
    }

    #[test]
    fn protocol_names() {
        assert_eq!(protocol_name(Some("h3")), "HTTP/3");
        assert_eq!(protocol_name(Some("h2")), "HTTP/2");
        assert_eq!(protocol_name(Some("http/1.1")), "HTTP/1.1");
        assert_eq!(protocol_name(Some("")), NA);
        assert_eq!(protocol_name(None), NA);
    }

    #[test]
    fn conn_rows_use_measured_values_and_na() {
        let rows = conn_rows(&sample());
        let get = |k: &str| {
            rows[0]
                .1
                .iter()
                .find(|(a, _)| a == k)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(rows[0].0, "whatsmyip");
        assert_eq!(get("IPv4").as_deref(), Some("81.2.69.142"));
        assert_eq!(get("IPv6").as_deref(), Some("not detected"));
        assert_eq!(get("Latency").as_deref(), Some("12.4 ms"));
        assert_eq!(get("Jitter").as_deref(), Some("1.3 ms"));
        assert_eq!(get("DNS lookup").as_deref(), Some(NA));
        assert_eq!(get("Protocol").as_deref(), Some("HTTP/2"));
        assert_eq!(get("UDP (STUN)").as_deref(), Some("Reachable"));
        assert_eq!(get("Reachability").as_deref(), Some("2/3 endpoints"));
    }

    #[test]
    fn webrtc_rows_per_candidate() {
        let c = crate::webrtc::parse("candidate:1 1 udp 1 81.2.69.142 5000 typ srflx").unwrap();
        let rows = webrtc_rows(&[c], Some(23.6));
        assert_eq!(rows[0].0, "stun.cloudflare.com");
        let v: Vec<(&str, &str)> = rows[0]
            .1
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        assert!(v.contains(&("srflx udp", "81.2.69.142")));
        assert!(v.contains(&("STUN RTT", "24 ms")));
        assert!(v.contains(&("NAT type", NA)));
        assert!(
            webrtc_rows(&[], None)[0]
                .1
                .contains(&("Candidates".into(), "none".into()))
        );
    }

    #[test]
    fn addresses_from_main_host_ipv4_host_and_stun() {
        let stun = vec!["2001:db8::5".to_string(), "81.2.69.200".to_string()];
        // Main host saw IPv6, the IPv4 host saw IPv4.
        assert_eq!(
            addresses(Some("2001:db8::1"), Some("81.2.69.142"), &stun),
            (Some("81.2.69.142".into()), Some("2001:db8::1".into()))
        );
        // Main host saw IPv4; IPv6 only from STUN.
        assert_eq!(
            addresses(Some("81.2.69.142"), None, &stun),
            (Some("81.2.69.142".into()), Some("2001:db8::5".into()))
        );
        assert_eq!(addresses(None, None, &[]), (None, None));
        assert_eq!(addresses(Some("junk"), None, &[]), (None, None));
    }

    #[test]
    fn reachability_counts_only_what_was_tried() {
        assert_eq!(reachability(Some(true), None, Some(false)), (1, 2));
        assert_eq!(reachability(Some(true), Some(true), Some(true)), (3, 3));
        assert_eq!(reachability(None, None, None), (0, 0));
    }
}
