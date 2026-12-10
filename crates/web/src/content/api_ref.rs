// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! API Reference content. The design's endpoint list is the API contract.

pub const API_VERSION: &str = "v0.1";
pub const BASE_URL: &str = "https://whatsmyip.riteshrana.engineer/api";
const SITE: &str = "https://whatsmyip.riteshrana.engineer";

/// `(name, type, description)`.
pub type Param = (&'static str, &'static str, &'static str);

pub struct Endpoint {
    pub method: &'static str,
    pub path: &'static str,
    pub desc: &'static str,
    pub params: &'static [Param],
    pub response: &'static str,
}

/// Summary tiles: `(label, value)`.
pub const FACTS: [(&str, &str); 4] = [
    ("Authentication", "None required"),
    ("Formats", "json · text · yaml · csv"),
    ("Rate-limit headers", "X-RateLimit-Remaining"),
    ("CORS", "Access-Control-Allow-Origin: *"),
];

pub const ENDPOINTS: [Endpoint; 8] = [
    Endpoint {
        method: "GET",
        path: "/ip",
        desc: "Your IP (plain text)",
        params: &[],
        response: "203.0.113.142",
    },
    Endpoint {
        method: "GET",
        path: "/api/ip",
        desc: "Full JSON telemetry",
        params: &[("fields", "string", "Comma list to limit output")],
        response: "{\n  \"ip\": \"203.0.113.142\",\n  \"ipv6\": \"2606:4700:4700::1111\",\n  \"asn\": \"AS13335 (Cloudflare)\",\n  \"location\": \"San Francisco, CA, US\",\n  \"lat\": 37.7749, \"lng\": -122.4194,\n  \"timezone\": \"America/Los_Angeles\",\n  \"privacy\": { \"vpn\": true, \"proxy\": false, \"tor\": false, \"hosting\": true, \"tor_list_age_h\": 0 },\n  \"latency_ms\": 4\n}",
    },
    Endpoint {
        method: "GET",
        path: "/api/ip/{ip}",
        desc: "Look up any IP",
        params: &[("ip", "path", "IPv4 or IPv6 address")],
        response: "{\n  \"ip\": \"8.8.8.8\",\n  \"asn\": \"AS15169 (Google LLC)\",\n  \"location\": \"Mountain View, CA, US\"\n}",
    },
    Endpoint {
        method: "GET",
        path: "/api/dns/{domain}",
        desc: "DNS records",
        params: &[
            ("type", "query", "A, AAAA, MX, TXT, NS"),
            ("resolver", "query", "cloudflare | google | quad9"),
        ],
        response: "{\n  \"A\": [\"185.199.108.153\"],\n  \"dnssec\": true\n}",
    },
    Endpoint {
        method: "GET",
        path: "/api/mtr/{host}",
        desc: "Traceroute + ping",
        params: &[("packets", "query", "10 – 50, default 10")],
        response: "{\n  \"hops\": 10,\n  \"loss_pct\": 0,\n  \"avg_ms\": 4.2\n}",
    },
    Endpoint {
        method: "GET",
        path: "/api/asn/{asn}",
        desc: "ASN profile",
        params: &[("asn", "path", "e.g. AS13335")],
        response: "{\n  \"name\": \"CLOUDFLARE, INC.\",\n  \"prefixes_v4\": 1842\n}",
    },
    Endpoint {
        method: "GET",
        path: "/api/whois/{domain}",
        desc: "RDAP / WHOIS",
        params: &[("domain", "path", "Domain name")],
        response: "{\n  \"registrar\": \"Cloudflare, Inc.\",\n  \"expires\": \"2027-11-14\"\n}",
    },
    Endpoint {
        method: "POST",
        path: "/api/bulk",
        desc: "Batch lookup (≤ 50)",
        params: &[("body", "text", "IPs, one per line")],
        response: "[\n  { \"ip\": \"1.1.1.1\", \"country\": \"AU\" },\n  { \"ip\": \"8.8.8.8\", \"country\": \"US\" }\n]",
    },
];

/// `(status, code, meaning, colour)`.
pub const ERRORS: [(&str, &str, &str, &str); 4] = [
    (
        "400",
        "invalid_input",
        "The path parameter could not be parsed (bad IP, domain or CIDR).",
        "var(--amber)",
    ),
    (
        "404",
        "not_found",
        "No such endpoint, or no data for that ASN/domain.",
        "var(--amber)",
    ),
    (
        "429",
        "rate_limited",
        "Too many requests. See Retry-After.",
        "var(--red)",
    ),
    (
        "503",
        "upstream_unavailable",
        "A registry (RDAP/WHOIS) timed out. Retry shortly.",
        "var(--red)",
    ),
];

/// The example curl for an endpoint (design substitutions).
pub fn example(e: &Endpoint) -> String {
    let path = e
        .path
        .replace("{ip}", "8.8.8.8")
        .replace("{domain}", "riteshrana.engineer")
        .replace("{host}", "riteshrana.engineer")
        .replace("{asn}", "AS13335");
    let prefix = if e.method == "POST" {
        "curl -X POST -d @ips.txt "
    } else {
        "curl "
    };
    format!("{prefix}{SITE}{path}")
}
