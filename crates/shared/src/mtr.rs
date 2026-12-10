// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `mtr --raw` output reduced to per-hop statistics, the AS path, a CSV export and the
//! Ping Test's report (the target's own row).

use crate::api::{MtrHop, MtrReport, PingReport};
use std::collections::BTreeMap;
use std::net::IpAddr;

/// One position of the raw output before statistics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawHop {
    /// 1-based hop number.
    pub n: u8,
    pub ip: Option<IpAddr>,
    pub host: Option<String>,
    pub sent: u32,
    pub rtts_ms: Vec<f64>,
}

/// `mtr` measures in µs: times keep 3 decimals of a ms, loss 2 decimals of a percent.
fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

/// Highest TTL `mtr` is run with; positions past it are ignored.
const MAX_POS: usize = 64;

#[derive(Default)]
struct Pos {
    ip: Option<IpAddr>,
    host: Option<String>,
    sent: u32,
    rtts: Vec<f64>,
}

fn apply(at: &mut BTreeMap<usize, Pos>, kind: &str, pos: usize, arg: &str) {
    if !matches!(kind, "h" | "d" | "x" | "p") {
        return;
    }
    let p = at.entry(pos).or_default();
    match kind {
        "h" if p.ip.is_none() => p.ip = arg.parse().ok(),
        "d" if p.host.is_none() && !arg.is_empty() => p.host = Some(arg.to_string()),
        "x" => p.sent += 1,
        "p" => {
            if let Some(us) = arg
                .parse::<f64>()
                .ok()
                .filter(|u| u.is_finite() && *u >= 0.0)
            {
                p.rtts.push(us / 1000.0);
            }
        }
        _ => {}
    }
}

/// The last position to report: the target's, else one past the last answer.
fn route_end(at: &BTreeMap<usize, Pos>, target: Option<IpAddr>) -> Option<usize> {
    let last = at.keys().next_back().copied()?;
    let reached = at.iter().find(|(_, p)| p.ip.is_some() && p.ip == target);
    if let Some((k, _)) = reached {
        return Some(*k);
    }
    let answered = at
        .iter()
        .filter(|(_, p)| p.ip.is_some())
        .map(|(k, _)| *k)
        .next_back();
    Some(answered.map_or(0, |k| k + 1).min(last))
}

/// Hops from `mtr --raw` lines (`h pos ip`, `d pos name`, `x pos seq`, `p pos usec seq`).
/// Without `x` lines every hop counts `cycles` probes. Positions after the one that is
/// `target` are dropped; when the target never answers the route ends one row past the
/// last hop that did (as mtr's own report does). Lines that do not parse are ignored.
pub fn parse_raw(text: &str, cycles: u16, target: Option<IpAddr>) -> Vec<RawHop> {
    let mut at: BTreeMap<usize, Pos> = BTreeMap::new();
    for line in text.lines() {
        let mut f = line.split_whitespace();
        let (Some(kind), Some(pos), arg) = (f.next(), f.next(), f.next().unwrap_or("")) else {
            continue;
        };
        if let Some(pos) = pos.parse::<usize>().ok().filter(|p| *p < MAX_POS) {
            apply(&mut at, kind, pos, arg);
        }
    }
    let saw_x = at.values().any(|p| p.sent > 0);
    let Some(end) = route_end(&at, target) else {
        return Vec::new();
    };
    (0..=end)
        .map(|pos| {
            let p = at.remove(&pos).unwrap_or_default();
            RawHop {
                n: u8::try_from(pos + 1).unwrap_or(u8::MAX),
                ip: p.ip,
                host: p.host,
                sent: if saw_x { p.sent } else { u32::from(cycles) },
                rtts_ms: p.rtts,
            }
        })
        .collect()
}

/// An address only the network it sits in can reach: RFC 1918, link-local, loopback, ULA.
fn private_use(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
    }
}

/// The route a visitor should see. The trace starts inside the server, so leading
/// private-use hops (the container bridge, the host's LAN) are not part of the path and are
/// dropped; a private hop further along stays but without the name the server's resolver
/// gave it.
pub fn public_path(route: Vec<MtrHop>) -> Vec<MtrHop> {
    let private = |h: &MtrHop| {
        h.ip.as_deref()
            .and_then(|s| s.parse::<IpAddr>().ok())
            .is_some_and(private_use)
    };
    route
        .into_iter()
        .skip_while(private)
        .enumerate()
        .map(|(i, h)| MtrHop {
            n: u8::try_from(i + 1).unwrap_or(u8::MAX),
            host: if private(&h) { None } else { h.host.clone() },
            ..h
        })
        .collect()
}

/// Loss and best/avg/worst/population stdev for one hop; geo fields are left for the API.
pub fn hop_stats(raw: &RawHop) -> MtrHop {
    let recv = u32::try_from(raw.rtts_ms.len()).unwrap_or(u32::MAX);
    let sent = raw.sent.max(recv);
    let loss_pct = if sent == 0 {
        100.0
    } else {
        100.0 * f64::from(sent - recv) / f64::from(sent)
    };
    let r = &raw.rtts_ms;
    let avg = (!r.is_empty()).then(|| r.iter().sum::<f64>() / r.len() as f64);
    let stdev =
        avg.map(|a| (r.iter().map(|v| (v - a).powi(2)).sum::<f64>() / r.len() as f64).sqrt());
    MtrHop {
        n: raw.n,
        ip: raw.ip.map(|i| i.to_string()),
        host: raw.host.clone(),
        loss_pct: round(loss_pct, 2),
        sent,
        recv,
        best_ms: r.iter().copied().reduce(f64::min).map(|v| round(v, 3)),
        avg_ms: avg.map(|v| round(v, 3)),
        worst_ms: r.iter().copied().reduce(f64::max).map(|v| round(v, 3)),
        stdev_ms: stdev.map(|v| round(v, 3)),
        ..MtrHop::default()
    }
}

/// The Ping Test's report: the row of `route` whose address is `target`. A target that never
/// answered has no row: `reached` is false, nothing was received and the timings are `None`;
/// the probes sent are the most any hop of the route counted.
pub fn ping_of(route: &[MtrHop], target: IpAddr, name: String) -> PingReport {
    let ip = target.to_string();
    let row = route
        .iter()
        .find(|h| h.ip.as_deref() == Some(ip.as_str()) && h.recv > 0);
    let Some(h) = row else {
        return PingReport {
            target: name,
            ip,
            sent: route.iter().map(|h| h.sent).max().unwrap_or(0),
            loss_pct: 100.0,
            ..PingReport::default()
        };
    };
    PingReport {
        target: name,
        ip,
        sent: h.sent,
        recv: h.recv,
        loss_pct: h.loss_pct,
        best_ms: h.best_ms,
        avg_ms: h.avg_ms,
        worst_ms: h.worst_ms,
        stdev_ms: h.stdev_ms,
        reached: true,
    }
}

/// ASNs along the route, consecutive repeats and unknown hops left out.
pub fn as_path(route: &[MtrHop]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for asn in route.iter().filter_map(|h| h.asn.as_ref()) {
        if out.last() != Some(asn) {
            out.push(asn.clone());
        }
    }
    out
}

/// One text cell. A value a spreadsheet would read as a formula (`= + - @`, tab, CR at the
/// start, e.g. from a hostile reverse-DNS name) gets a leading `'`, so it stays text.
fn cell(v: Option<&str>) -> String {
    let Some(s) = v else {
        return String::new();
    };
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn ms(v: Option<f64>) -> String {
    v.map(|v| format!("{v:.1}")).unwrap_or_default()
}

/// The report as the design's CSV export.
pub fn csv(report: &MtrReport) -> String {
    let mut out = String::from("hop,ip,host,asn,loss,sent,recv,best,avg,worst,stdev,geo\n");
    for h in &report.route {
        let row = [
            h.n.to_string(),
            cell(h.ip.as_deref()),
            cell(h.host.as_deref()),
            cell(h.asn.as_deref()),
            format!("{:.1}%", h.loss_pct),
            h.sent.to_string(),
            h.recv.to_string(),
            ms(h.best_ms),
            ms(h.avg_ms),
            ms(h.worst_ms),
            ms(h.stdev_ms),
            cell(h.city.as_deref()),
        ];
        out += &row.join(",");
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3 hops, 10 probes each; hop 2 answers 8 of them.
    fn fixture() -> String {
        let mut s = String::new();
        for pos in 0..3 {
            s += &format!("h {pos} 198.51.100.{}\n", pos + 1);
            s += &format!("d {pos} hop{pos}.example\n");
        }
        for seq in 0..10 {
            for pos in 0..3 {
                s += &format!("x {pos} {seq}\n");
                if !(pos == 1 && seq >= 8) {
                    s += &format!("p {pos} {} {seq}\n", 1000 * (pos + 1));
                }
            }
        }
        s
    }

    #[test]
    fn raw_parse_counts_sent_and_replies() {
        let hops = parse_raw(&fixture(), 10, "198.51.100.3".parse().ok());
        assert_eq!(hops.len(), 3);
        let h = hop_stats(&hops[1]);
        assert_eq!((h.n, h.sent, h.recv), (2, 10, 8));
        assert_eq!(h.loss_pct, 20.0);
        assert_eq!(h.ip.as_deref(), Some("198.51.100.2"));
        assert_eq!(h.host.as_deref(), Some("hop1.example"));
        assert_eq!(h.avg_ms, Some(2.0));
    }

    #[test]
    fn stats_best_avg_worst_stdev() {
        let raw = RawHop {
            n: 1,
            ip: None,
            host: None,
            sent: 3,
            rtts_ms: vec![1.0, 2.0, 3.0],
        };
        let h = hop_stats(&raw);
        assert_eq!(
            (h.best_ms, h.avg_ms, h.worst_ms),
            (Some(1.0), Some(2.0), Some(3.0))
        );
        assert!((h.stdev_ms.unwrap() - 0.816).abs() < 0.001);
        assert_eq!(h.loss_pct, 0.0);
    }

    #[test]
    fn times_round_to_microseconds() {
        let raw = RawHop {
            n: 1,
            ip: None,
            host: None,
            sent: 3,
            rtts_ms: vec![4.1, 4.3],
        };
        let h = hop_stats(&raw);
        assert_eq!(h.avg_ms, Some(4.2));
        assert_eq!(h.loss_pct, 33.33);
    }

    #[test]
    fn lost_hop_reads_none() {
        let raw = RawHop {
            n: 4,
            ip: None,
            host: None,
            sent: 10,
            rtts_ms: vec![],
        };
        let h = hop_stats(&raw);
        assert_eq!(h.loss_pct, 100.0);
        assert_eq!(
            (h.best_ms, h.avg_ms, h.worst_ms, h.stdev_ms),
            (None, None, None, None)
        );
        assert_eq!(h.ip, None);
    }

    #[test]
    fn raw_parse_survives_odd_output() {
        assert!(parse_raw("", 10, None).is_empty());
        // No x lines (older mtr): sent = cycles. Hop 2 never answered (no h line).
        // Two h lines for hop 1 (ECMP): the first wins. Garbage is ignored.
        let text = "h 0 192.0.2.1\nh 0 192.0.2.99\np 0 1500 0\ngarbage\np x y z\n                    h 2 192.0.2.3\np 2 3000 0\np 2 -5 1\nh 3 192.0.2.4\np 3 4000 0\n";
        let hops = parse_raw(text, 5, "192.0.2.3".parse().ok());
        assert_eq!(hops.len(), 3, "positions after the target are dropped");
        let first = hop_stats(&hops[0]);
        assert_eq!(first.ip.as_deref(), Some("192.0.2.1"));
        assert_eq!((first.sent, first.recv), (5, 1));
        let lost = hop_stats(&hops[1]);
        assert_eq!((lost.n, lost.ip.clone(), lost.recv), (2, None, 0));
        assert_eq!(lost.loss_pct, 100.0);
        let last = hop_stats(&hops[2]);
        assert_eq!(last.recv, 1, "negative rtt ignored");
        for h in [first, lost, last] {
            assert!(h.loss_pct.is_finite());
        }
    }

    fn hop(asn: Option<&str>) -> MtrHop {
        MtrHop {
            asn: asn.map(String::from),
            ..MtrHop::default()
        }
    }

    #[test]
    fn as_path_dedupes_consecutive() {
        let route = [
            hop(Some("AS1")),
            hop(Some("AS1")),
            hop(None),
            hop(Some("AS2")),
            hop(Some("AS1")),
        ];
        assert_eq!(as_path(&route), ["AS1", "AS2", "AS1"]);
    }

    #[test]
    fn csv_header_and_quoting() {
        let report = MtrReport {
            route: vec![
                MtrHop {
                    n: 1,
                    ip: Some("192.0.2.1".into()),
                    host: Some("a,b\"c".into()),
                    asn: Some("AS1".into()),
                    loss_pct: 12.5,
                    sent: 8,
                    recv: 7,
                    best_ms: Some(1.0),
                    avg_ms: Some(2.26),
                    worst_ms: Some(3.0),
                    stdev_ms: Some(0.5),
                    city: Some("Paris".into()),
                    ..MtrHop::default()
                },
                MtrHop {
                    n: 2,
                    loss_pct: 100.0,
                    sent: 8,
                    ..MtrHop::default()
                },
            ],
            ..MtrReport::default()
        };
        let text = csv(&report);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "hop,ip,host,asn,loss,sent,recv,best,avg,worst,stdev,geo"
        );
        assert_eq!(
            lines[1],
            "1,192.0.2.1,\"a,b\"\"c\",AS1,12.5%,8,7,1.0,2.3,3.0,0.5,Paris"
        );
        assert_eq!(lines[2], "2,,,,100.0%,8,0,,,,,");
    }

    #[test]
    fn unreached_target_ends_one_past_last_answer() {
        // Hops 0-1 answer; mtr keeps probing positions 2-13 that never answer.
        let mut text =
            String::from("h 0 192.0.2.1\nx 0 1\np 0 1000 1\nh 1 192.0.2.2\nx 1 2\np 1 2000 2\n");
        for pos in 2..14 {
            text.push_str(&format!("x {pos} {}\n", pos + 1));
        }
        let hops = parse_raw(&text, 10, "198.51.100.9".parse().ok());
        assert_eq!(hops.len(), 3, "two answering hops and one silent row");
        assert_eq!(hops[2].ip, None);
        assert_eq!(hops[2].sent, 1);
    }

    #[test]
    fn nothing_answered_gives_one_silent_row() {
        let hops = parse_raw("x 0 1\nx 1 2\nx 2 3\n", 10, None);
        assert_eq!(hops.len(), 1);
        assert_eq!(hops[0].ip, None);
    }

    #[test]
    fn csv_cells_cannot_start_a_formula() {
        let hop = MtrHop {
            n: 1,
            host: Some("=HYPERLINK(\"http://x\")".into()),
            asn: Some("+1".into()),
            city: Some("@SUM(A1)".into()),
            ip: Some("-2".into()),
            ..MtrHop::default()
        };
        let report = MtrReport {
            route: vec![hop],
            ..MtrReport::default()
        };
        let row = csv(&report).lines().nth(1).unwrap_or_default().to_string();
        for bad in [",=", ",+", ",@", ",-"] {
            assert!(!row.contains(bad), "formula cell in {row}");
        }
        assert!(row.contains("'=HYPERLINK"), "{row}");
    }

    #[test]
    fn unknown_line_kinds_add_no_hops() {
        let hops = parse_raw(
            "h 0 192.0.2.1\nx 0 1\np 0 1000 1\nz 40 junk\nq 9 junk\n",
            1,
            None,
        );
        assert_eq!(hops.len(), 1, "{hops:?}");
    }
    fn named(n: u8, ip: &str, host: &str) -> MtrHop {
        MtrHop {
            n,
            ip: Some(ip.into()),
            host: Some(host.into()),
            ..MtrHop::default()
        }
    }

    #[test]
    fn the_servers_own_private_gateway_is_not_part_of_the_path() {
        // Seen live: hop 1 was the container bridge, named after the server itself.
        let route = vec![
            named(1, "172.21.0.1", "personal-copy"),
            named(2, "38.46.222.81", "38.46.222.81"),
            named(3, "10.9.8.7", "core1.internal.example"),
            named(4, "1.1.1.1", "one.one.one.one"),
        ];
        let shown = public_path(route);
        let ips: Vec<_> = shown.iter().map(|h| h.ip.as_deref().unwrap()).collect();
        assert_eq!(ips, ["38.46.222.81", "10.9.8.7", "1.1.1.1"]);
        assert_eq!(shown.iter().map(|h| h.n).collect::<Vec<_>>(), [1, 2, 3]);
        // A private hop inside the path stays (it is a real hop) but its name is not shown.
        assert_eq!(shown[1].host, None);
        assert_eq!(shown[2].host.as_deref(), Some("one.one.one.one"));
    }

    #[test]
    fn a_path_with_no_private_lead_is_unchanged() {
        let route = vec![
            named(1, "192.0.2.1", "a"),
            MtrHop {
                n: 2,
                ..MtrHop::default()
            },
            named(3, "1.1.1.1", "b"),
        ];
        assert_eq!(public_path(route.clone()), route);
        assert!(public_path(vec![named(1, "192.168.1.1", "gw")]).is_empty());
        let v6 = public_path(vec![
            named(1, "fd00::1", "gw"),
            named(2, "2606:4700:4700::1111", "x"),
        ]);
        assert_eq!(v6.len(), 1);
        assert_eq!(v6[0].n, 1);
    }

    #[test]
    fn ping_of_reports_the_target_row() {
        let route = parse_raw(&fixture(), 10, None)
            .iter()
            .map(hop_stats)
            .collect::<Vec<_>>();
        let target: IpAddr = "198.51.100.2".parse().unwrap();
        let p = ping_of(&route, target, "two.example".into());
        assert_eq!(p.target, "two.example");
        assert_eq!(p.ip, "198.51.100.2");
        assert_eq!((p.sent, p.recv), (10, 8));
        assert_eq!(p.loss_pct, 20.0);
        assert_eq!(p.best_ms, Some(2.0));
        assert_eq!(p.avg_ms, Some(2.0));
        assert_eq!(p.worst_ms, Some(2.0));
        assert_eq!(p.stdev_ms, Some(0.0));
        assert!(p.reached);
    }

    #[test]
    fn ping_of_a_silent_target_has_no_timings() {
        let route = parse_raw(&fixture(), 10, None)
            .iter()
            .map(hop_stats)
            .collect::<Vec<_>>();
        let target: IpAddr = "203.0.113.9".parse().unwrap();
        let p = ping_of(&route, target, "203.0.113.9".into());
        assert!(!p.reached);
        assert_eq!(p.ip, "203.0.113.9");
        assert_eq!((p.sent, p.recv), (10, 0), "probes sent are the route's");
        assert_eq!(p.loss_pct, 100.0);
        assert_eq!(
            (p.best_ms, p.avg_ms, p.worst_ms, p.stdev_ms),
            (None, None, None, None)
        );
        let empty = ping_of(&[], target, "x".into());
        assert!(!empty.reached && empty.sent == 0 && empty.loss_pct == 100.0);
    }
}
