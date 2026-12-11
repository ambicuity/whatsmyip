// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Docs for the four tools added in phase 6, which the design's `TD` table does not have:
//! Ping Test, Email Header Analyzer, SSL / TLS Checker and Port Check. Each entry describes
//! only what the tool does.

use super::tools::ToolDoc;
use shared::catalogue::{EMAIL_HEADERS, PING, PORT_CHECK, TLS_CHECK};

/// The added tools' docs pages; [`super::tools::find`] looks here after the design's table.
pub const NEW_TOOL_DOCS: &[ToolDoc] = &[
    ToolDoc {
        name: PING,
        summary: "Sends ICMP echo probes from our server to a host and reports loss and round-trip times.",
        how: &[
            "Our server resolves the name once and refuses private, loopback, reserved and link-local addresses.",
            "It sends the number of probes you choose, 4 to 20 (default 5), one per second, with the same tracer as the MTR test.",
            "Only the target's own replies are counted: sent, received, loss, and best, average and worst time with the standard deviation.",
            "One run per visitor at a time; a run stops after 60 seconds.",
        ],
        endpoint: "ping/{host}",
        fields: &[
            ("ip", "string", "The address that was pinged"),
            ("sent", "number", "Probes sent"),
            ("recv", "number", "Replies received"),
            ("loss_pct", "number", "Share of probes without a reply"),
            (
                "avg_ms",
                "number",
                "Average round trip, null without replies",
            ),
            ("stdev_ms", "number", "Standard deviation of the round trip"),
            ("reached", "boolean", "Whether the target replied at all"),
        ],
        tips: &[
            "Many hosts and firewalls drop ping, so no reply does not mean a site is down.",
            "Times are measured from our server, not from your connection.",
            "IPv4 only: the server has no IPv6 address.",
        ],
        related: &[
            "MTR Test (Traceroute)",
            "Connectivity Test",
            "Global Latency Test",
        ],
    },
    ToolDoc {
        name: EMAIL_HEADERS,
        summary: "Reads a pasted email header to show the path the message took, the delay at each hop and the SPF, DKIM and DMARC results.",
        how: &[
            "Everything is parsed in your browser; the pasted headers are not sent anywhere.",
            "Received lines are read oldest first, giving each hop's sender, receiver, protocol, time and the delay since the previous hop (\"clock skew\" when a hop's clock runs behind the one before).",
            "Total delay is the newest hop's time minus the oldest hop's; it reads not available when either time is missing or the clocks put the newest hop first.",
            "The originating address is the first public address in the oldest Received line; if that line has none, it reads not available.",
            "SPF, DKIM and DMARC are read only from the topmost Authentication-Results header, the one your provider added last; one the sender wrote lower down is ignored. Results that disagree for one mechanism (two DKIM signatures, one good and one bad) read \"mixed\".",
            "Look up sends only the originating address to our IP lookup, and only when you click it.",
        ],
        endpoint: "",
        fields: &[
            ("hops", "array", "Received lines, oldest first"),
            ("delay_s", "number", "Seconds since the previous hop"),
            (
                "origin_ip",
                "string",
                "First public address in the oldest hop",
            ),
            ("auth", "object", "SPF, DKIM and DMARC results"),
        ],
        tips: &[
            "Use your mail app's \"show original\" or \"view source\" option to copy the full header.",
            "Lines added before the message reached your provider can be forged; the ones your provider added are the reliable part.",
            "Headers up to 256 KiB are read.",
        ],
        related: &["IP Blocklist Check", "Whois Search", "IP Infos & Network"],
    },
    ToolDoc {
        name: TLS_CHECK,
        summary: "Connects to a host's TLS port from our server and describes its certificate chain, protocol and cipher.",
        how: &[
            "Our server resolves the name and connects only to a public address; bare IP addresses are not accepted.",
            "One handshake: the chain the server presents is recorded and checked against trusted roots, and the handshake is allowed to finish either way, so an expired or self-signed certificate can still be described.",
            "It reports whether the certificate is trusted, whether it matches the name, and how many days the leaf certificate has left.",
            "Ports 443, 465, 636, 853, 993, 995 and 8443; the whole check stops after 8 seconds.",
        ],
        endpoint: "tls/{host}",
        fields: &[
            ("protocol", "string", "TLS version negotiated"),
            ("cipher", "string", "Cipher suite negotiated"),
            ("trusted", "boolean", "Chain verified against trusted roots"),
            ("trust_error", "string", "Why it is not trusted, or null"),
            (
                "name_matches",
                "boolean",
                "Leaf certificate covers the host name",
            ),
            (
                "days_left",
                "number",
                "Days until the leaf expires, negative once expired; null when the certificate could not be read",
            ),
            ("chain", "array", "Certificates, leaf first"),
        ],
        tips: &[
            "14 days or fewer left is shown as a warning.",
            "A name mismatch often means the server sent a default certificate for another site.",
            "Mail ports 465, 993 and 995 use TLS from the first byte; STARTTLS ports are not checked.",
        ],
        related: &["Port Check", "DNS Resolution", "Whois Search"],
    },
    ToolDoc {
        name: PORT_CHECK,
        summary: "Checks from our server which TCP ports on your own public address accept a connection.",
        how: &[
            "There is no target field: only the address you are visiting from is checked.",
            "Up to 10 ports, one TCP connection attempt each from our server, all at the same time, 2 seconds each.",
            "open means the connection was made, closed means it was refused, filtered means no answer within 2 seconds or the host was unreachable; a failure on our side reads not available.",
            "It works on the main site address only, where our edge vouches for your address; asked any other way it refuses without connecting.",
            "It needs a public IPv4 address, and one run per visitor at a time.",
        ],
        endpoint: "port?ports=22,80,443",
        fields: &[
            ("ip", "string", "Your public address, the only one checked"),
            ("port", "number", "Port number"),
            ("state", "string", "open, closed or filtered"),
            ("service", "string", "What usually listens there, or null"),
        ],
        tips: &[
            "Most home routers drop unasked incoming connections, so filtered is normal.",
            "An open port you did not expect is worth closing in your router.",
            "Behind carrier-grade NAT the address is shared with other customers, so your own ports are not reachable.",
        ],
        related: &[
            "SSL / TLS Checker",
            "IP Blocklist Check",
            "Connectivity Test",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::NEW_TOOL_DOCS;
    use crate::content::tools::{api_line, find};
    use shared::api::{PingReport, PortReport, PortState, TlsCert, TlsReport};
    use shared::catalogue::{DOC_TOOL_GROUPS, EMAIL_HEADERS, PING, PORT_CHECK, TLS_CHECK};

    fn keys_of(v: &serde_json::Value, out: &mut Vec<String>) {
        if let Some(map) = v.as_object() {
            for (k, inner) in map {
                out.push(k.clone());
                keys_of(inner, out);
            }
        }
        if let Some(items) = v.as_array() {
            items.iter().for_each(|i| keys_of(i, out));
        }
    }

    #[test]
    fn every_docs_tool_has_an_entry() {
        for item in DOC_TOOL_GROUPS.iter().flat_map(|g| g.items) {
            assert!(find(item.name).is_some(), "{} has no docs", item.name);
        }
        assert_eq!(NEW_TOOL_DOCS.len(), 4);
    }

    #[test]
    fn documented_fields_are_keys_the_api_returns() {
        let tls = TlsReport {
            chain: vec![TlsCert::default()],
            ..Default::default()
        };
        let port = PortReport {
            ports: vec![PortState::default()],
            ..Default::default()
        };
        let cases = [
            (PING, serde_json::to_value(PingReport::default())),
            (TLS_CHECK, serde_json::to_value(tls)),
            (PORT_CHECK, serde_json::to_value(port)),
        ];
        for (tool, sample) in cases {
            let doc = find(tool).expect("doc");
            let mut keys = Vec::new();
            keys_of(&sample.expect("json"), &mut keys);
            for f in doc.fields {
                assert!(
                    keys.iter().any(|k| k == f.0),
                    "{tool}: {} not returned",
                    f.0
                );
            }
        }
    }

    #[test]
    fn endpoints_match_the_spec() {
        let path = |t: &str| api_line(find(t).expect("doc")).map(|(m, p)| format!("{m} {p}"));
        assert_eq!(path(PING).as_deref(), Some("GET /api/ping/{host}"));
        assert_eq!(path(TLS_CHECK).as_deref(), Some("GET /api/tls/{host}"));
        assert_eq!(
            path(PORT_CHECK).as_deref(),
            Some("GET /api/port?ports=22,80,443")
        );
        assert_eq!(path(EMAIL_HEADERS), None, "parsed in the browser only");
    }

    #[test]
    fn docs_say_what_the_tools_keep_to() {
        let all = |t: &str| {
            let d = find(t).expect("doc");
            format!("{} {:?} {:?}", d.summary, d.how, d.tips)
        };
        assert!(
            all(EMAIL_HEADERS).contains("not sent"),
            "{}",
            all(EMAIL_HEADERS)
        );
        assert!(all(PORT_CHECK).contains("only the address you are visiting from"));
        assert!(all(PING).contains("4 to 20"));
        assert!(all(TLS_CHECK).contains("8 seconds"));
        for t in [PING, EMAIL_HEADERS, TLS_CHECK, PORT_CHECK] {
            let vpn = ["VPN", "detected"].join(" ");
            for claim in [vpn.as_str(), "any host's ports", "scan"] {
                assert!(!all(t).contains(claim), "{t} claims {claim}");
            }
        }
    }
}
