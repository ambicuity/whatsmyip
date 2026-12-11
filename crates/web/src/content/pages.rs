// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.19 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Text of the general docs pages, from `Docs.dc.html`, corrected where the design claimed
//! things this build does not do (see the private UI notes).

/// Architecture diagram boxes: `(icon, title, lines)`.
pub type ArchBox = (&'static str, &'static str, &'static [&'static str]);

pub const ARCH_CLIENT: ArchBox = (
    "i-monitor",
    "CLIENT",
    &["• Browser / WebAssembly UI", "• CLI Terminal / curl"],
);
pub const ARCH_EDGE: ArchBox = (
    "i-share",
    "EDGE & ROUTING",
    &[
        "• Cloudflare Anycast Proxy",
        "• Cloudflare Worker router",
        "• CF-Connecting-IP",
    ],
);
pub const ARCH_BACKEND: ArchBox = (
    "i-cpu",
    "BACKEND (RUST + AXUM)",
    &[
        "• Async Tokio Runtime",
        "• Content Negotiation (CLI / Web)",
        "• Visitor IPs never logged",
    ],
);
pub const ARCH_FRONTEND: ArchBox = (
    "icon-globe",
    "FRONTEND (LEPTOS / WASM)",
    &[
        "• Leptos site on GitHub Pages",
        "• Dot-Matrix Canvas Globe",
        "• Route Arcs & Beacons",
    ],
);
pub const ARCH_DATABASE: ArchBox = (
    "i-layers",
    "LOCAL DATABASE",
    &[
        "• MaxMind GeoLite2-City (.mmdb)",
        "• In-Memory Lookup",
        "• No External API Calls for GeoIP",
    ],
);

pub const ABOUT_CLI: &str = "curl whatsmyip.riteshrana.engineer\n# Returns raw public IP directly\n\ncurl whatsmyip.riteshrana.engineer/api/ip\n# Returns complete JSON telemetry";

/// Sample `/api/ip` response lines: `(pre, key, mid, value, post)`. RFC 5737 / documentation values.
pub const SAMPLE_JSON: [(&str, &str, &str, &str, &str); 10] = [
    ("{", "", "", "", ""),
    ("  \"", "ip", "\": ", "\"203.0.113.142\"", ","),
    ("  \"", "ipv6", "\": ", "\"2606:4700:4700::1111\"", ","),
    ("  \"", "asn", "\": ", "\"AS13335 (Cloudflare)\"", ","),
    ("  \"", "location", "\": ", "\"San Francisco, CA, US\"", ","),
    ("  \"", "lat", "\": ", "37.7749", ", \"lng\": -122.4194,"),
    ("  \"", "timezone", "\": ", "\"America/Los_Angeles\"", ","),
    (
        "  \"",
        "privacy",
        "\": ",
        "{ \"vpn\": true, \"proxy\": false, \"tor\": false, \"hosting\": true, \"tor_list_age_h\": 0 }",
        ",",
    ),
    ("  \"", "latency_ms", "\": ", "4", ""),
    ("}", "", "", "", ""),
];

/// About page stat tiles after the tool count: `(value, label)`. Facts about the build,
/// not benchmarks.
const ABOUT_FIXED_STATS: [(&str, &str); 3] = [
    ("0", "Cookies or analytics scripts"),
    ("0", "Visitor IPs logged"),
    ("AGPL-3.0", "Open-source licence"),
];

/// About page stat tiles: the tool count, read from the catalogue, then the fixed facts.
pub fn about_stats() -> Vec<(String, &'static str)> {
    let count = shared::catalogue::tool_count().to_string();
    [(count, "Network & privacy tools")]
        .into_iter()
        .chain(ABOUT_FIXED_STATS.map(|(v, k)| (v.to_string(), k)))
        .collect()
}

/// `(name, licence, use)`.
pub type Ack = (&'static str, &'static str, &'static str);

pub const ACK_GROUPS: [(&str, &[Ack]); 3] = [
    (
        "RUNTIME & BACKEND",
        &[
            (
                "Rust",
                "MIT / Apache-2.0",
                "Language and toolchain for the site and the API.",
            ),
            ("Tokio", "MIT", "Async runtime powering every connection."),
            ("Axum", "MIT", "HTTP routing and content negotiation."),
            ("maxminddb", "ISC", "Reader for GeoLite2 .mmdb files."),
            (
                "reqwest",
                "MIT / Apache-2.0",
                "HTTPS client for RDAP domain lookups.",
            ),
            (
                "hickory-dns",
                "MIT / Apache-2.0",
                "DNS lookups against public resolvers.",
            ),
            (
                "rustls",
                "MIT / Apache-2.0",
                "TLS handshakes for the SSL / TLS Checker.",
            ),
            (
                "x509-parser",
                "MIT / Apache-2.0",
                "Reads the certificates the SSL / TLS Checker records.",
            ),
        ],
    ),
    (
        "FRONTEND & VISUALS",
        &[
            (
                "Leptos",
                "MIT",
                "Reactive interface compiled to WebAssembly.",
            ),
            ("d3-geo", "ISC", "Map projection behind the globe."),
            (
                "topojson-client",
                "ISC",
                "Decodes the land outlines for the globe.",
            ),
            (
                "Inter",
                "OFL-1.1",
                "Interface typeface by Rasmus Andersson.",
            ),
            (
                "JetBrains Mono",
                "OFL-1.1",
                "Monospace for addresses and code.",
            ),
            ("Lucide", "ISC", "Icon set used across the app."),
        ],
    ),
    (
        "DATA SOURCES",
        &[
            (
                "MaxMind GeoLite2",
                "GeoLite2 EULA",
                "City and ASN databases.",
            ),
            (
                "DB-IP City Lite",
                "CC BY 4.0",
                "City where GeoLite2 has none, shown as approximate.",
            ),
            (
                "IEEE OUI registry",
                "Public registry",
                "Vendor names for MAC address prefixes.",
            ),
            (
                "world-atlas",
                "ISC",
                "TopoJSON land outlines for the globe.",
            ),
            (
                "Natural Earth",
                "Public domain",
                "Coastlines behind world-atlas.",
            ),
        ],
    ),
];

/// The credit DB-IP's CC BY 4.0 licence asks for: `(text, link)`.
pub const DBIP_CREDIT: (&str, &str) = ("IP Geolocation by DB-IP", "https://db-ip.com");

/// The credit IPinfo Lite's CC BY-SA 4.0 licence asks for: `(text, link)`.
pub const IPINFO_CREDIT: (&str, &str) = ("IP address data powered by IPinfo", "https://ipinfo.io");

pub const ACK_NOTE: &str = "This product includes GeoLite2 data created by MaxMind, available from maxmind.com. Globe topology derived from Natural Earth public-domain datasets.";

/// The date of an entry that is built but not yet deployed; it never carries "LATEST".
pub const UNRELEASED: &str = "Unreleased";

/// `(version, date, title, [(tag, text)])`, newest first. Real releases only, plus at most
/// one entry dated `UNRELEASED` at the top.
pub type Release = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

pub const RELEASES: [Release; 5] = [
    (
        "1.1.2",
        "Dec 11, 2026",
        "Speed Test leaves out the warm-up",
        &[(
            "IMPROVED",
            "Speed Test: download and upload are averaged after the first quarter of each run, while the connection is still speeding up, as other speed tests do.",
        )],
    ),
    (
        "1.1.1",
        "Dec 11, 2026",
        "Results checked against outside references",
        &[
            (
                "FIXED",
                "WebRTC Leak Test: a visible local network address now reads exposed, not secure.",
            ),
            (
                "FIXED",
                "Censorship Check: a name every resolver answers with a private address is no longer called tampered.",
            ),
            (
                "FIXED",
                "Ad & Tracker Blocking: offline reads not available, not blocked; SECURE only when everything was blocked.",
            ),
            (
                "FIXED",
                "Email Header Analyzer: SPF, DKIM and DMARC come only from the receiving server's own header.",
            ),
            (
                "FIXED",
                "Truthful labels: Mac architecture, Chromium-based browsers, the time zone check and memory in MiB.",
            ),
        ],
    ),
    (
        "1.1.0",
        "Dec 10, 2026",
        "Live prefix counts and a country vote",
        &[
            (
                "IMPROVED",
                "ASN Profile Lookup shows the prefixes a network announces now, from RIPEstat (RIPE NCC); only the AS number is sent.",
            ),
            (
                "IMPROVED",
                "Where MaxMind, DB-IP and IPinfo Lite disagree on a country, two agreeing sources win; the place is marked approximate.",
            ),
            (
                "FIXED",
                "A home connection's policy listing (Spamhaus, SPFBL) no longer reads as listed on the IP Blocklist Check.",
            ),
        ],
    ),
    (
        "1.0.0",
        "Dec 10, 2026",
        "First public release",
        &[
            (
                "NEW",
                "29 network and privacy tools at whatsmyip.riteshrana.engineer, from curl and in the browser, with no ads, analytics or cookies.",
            ),
            (
                "NEW",
                "Ping Test: loss and round-trip times from our server to a host (IPv4).",
            ),
            (
                "NEW",
                "SSL / TLS Checker: protocol, cipher and the certificate chain of a host's TLS port.",
            ),
            (
                "NEW",
                "Port Check: which ports on your own public address accept a connection from our server.",
            ),
            (
                "NEW",
                "Email Header Analyzer: the path, delays and SPF, DKIM and DMARC results of a message, read in your browser.",
            ),
            (
                "IMPROVED",
                "A city from DB-IP City Lite where GeoLite2 has none and both agree on the country; the place is marked (approximate).",
            ),
            (
                "IMPROVED",
                "Network type on Your IP Info: Tor exit (from the Tor Project's list), Hosting or VPN network, or Not a known hosting network; not available without a current exit list.",
            ),
            (
                "IMPROVED",
                "IP Blocklist Check asks 26 lists, and shows four network-wide lists apart without counting them.",
            ),
        ],
    ),
    (
        "0.1.0",
        "Dec 8, 2026",
        "Project start",
        &[(
            "NEW",
            "Site shell: header, tool sidebar, search, keyboard shortcuts, settings and documentation.",
        )],
    ),
];

/// `(icon, title, text, colour)`.
pub const PRIVACY_TLDR: [(&str, &str, &str, &str); 4] = [
    (
        "i-eyeoff",
        "No IP logging",
        "Addresses are processed in memory and discarded after the response.",
        "var(--blue)",
    ),
    (
        "icon-shield",
        "No trackers",
        "No analytics or ad scripts. Outside services are contacted only by tools you run.",
        "var(--green-text)",
    ),
    (
        "i-layers",
        "Local by default",
        "Snapshots and settings live in your browser.",
        "var(--blue)",
    ),
    (
        "i-ban",
        "Never sold",
        "We do not sell, rent or share any data.",
        "var(--red)",
    ),
];

/// `(heading, body)`.
pub const PRIVACY_SECTIONS: [(&str, &str); 7] = [
    (
        "What we process",
        "Your IP address and standard request headers, only to answer the request you made. Diagnostic tools may also process data you type in (a domain, MAC or list of IPs).",
    ),
    (
        "What we store",
        "Nothing tied to you. The API counts its requests over the last minute and records which hours the API was running (kept 30 days), with no IPs. If you create a share link, the report you chose is stored until its link expires (15 minutes to 30 days) and then deleted; turn on Mask IP tails first to leave your full address out. The DNS leak test notes the addresses of the DNS resolvers that looked up its test names for 2 minutes, so it can list them for you; then they are deleted. These are usually your provider's or a public resolver, and your own address only if you run your own resolver.",
    ),
    (
        "Third parties",
        "The site is served by GitHub Pages through Cloudflare. Some tools contact outside services only when you run them: the WebRTC, Connectivity and Rule / Routing tests use Cloudflare STUN, the Ad & Tracker Blocking test has your browser send one request without cookies to each ad and tracker host it lists, the latency test uses AWS regional endpoints, the IP Blocklist Check has our server query DNS blocklist operators for your address, Whois queries RDAP and WHOIS servers, DNS Resolution has our server query public resolvers, Ping Test has our server ping the host you enter, SSL / TLS Checker has our server open one TLS connection to the host you enter (nothing is sent after the handshake), ASN Profile Lookup has our server ask RIPEstat (RIPE NCC) which prefixes the AS number you enter announces (only the AS number is sent), Port Check has our server try one TCP connection to each port you choose on your own address and on no other, and Censorship Check looks the domain up from your browser through Cloudflare (cloudflare-dns.com) and Google (dns.google) and from our server through public resolvers, then opens the website you check from both. Our server downloads the MaxMind GeoLite2, DB-IP City Lite and IPinfo Lite location databases on a schedule and looks addresses up locally; no visitor data is sent. Also, our server downloads the public Tor exit list from the Tor Project every hour; no visitor data is sent.",
    ),
    (
        "Your browser",
        "Settings and snapshot history are saved in localStorage on your device. Clear them anytime in Settings → Data & Reset.",
    ),
    (
        "Cookies",
        "None. Theme and preferences use localStorage, which is never sent to the server.",
    ),
    (
        "Your rights",
        "Under GDPR and CCPA you can contact us about your data at contact@riteshrana.engineer.",
    ),
    (
        "Changes",
        "Material changes are announced in the Changelog at least 14 days before they take effect.",
    ),
];

pub const PRIVACY_EFFECTIVE: &str =
    "Effective December 8, 2026 · Plain-language summary first, details below.";

/// `(group, [(keys, description)])`.
pub type KeyGroup = (
    &'static str,
    &'static [(&'static [&'static str], &'static str)],
);

pub const KEY_GROUPS: [KeyGroup; 3] = [
    (
        "NAVIGATION",
        &[
            (&["g", "h"], "Go to home"),
            (&["g", "d"], "Go to all tools"),
            (&["g", "n"], "Snapshot history"),
            (&["g", "o"], "Open docs"),
            (&["g", "s"], "Open settings"),
            (&["?"], "Show this page"),
        ],
    ),
    (
        "ACTIONS",
        &[
            (&["/"], "Search tools and docs"),
            (&["r"], "Create diagnostic report"),
            (&["b"], "Blur or show IP addresses"),
            (&["t"], "Cycle theme: light, night, system"),
        ],
    ),
    (
        "IN DIALOGS",
        &[
            (&["Esc"], "Close dialog or search"),
            (&["Enter"], "Open first search result"),
        ],
    ),
];

/// Overview cards: `(icon, title, text, call to action, target doc or "" for the dashboard)`.
pub const WAYS: [(&str, &str, &str, &str, &str); 3] = [
    (
        "i-grid",
        "Web dashboard",
        "Interactive tools, the 3D globe and visual reports in your browser.",
        "Open dashboard",
        "",
    ),
    (
        "icon-terminal",
        "Command line",
        "One-line curl commands that return plain text. No install.",
        "CLI Quickstart",
        "CLI Quickstart",
    ),
    (
        "i-code",
        "JSON API",
        "Structured endpoints for every tool. Free, no sign-up.",
        "API Reference",
        "API Reference",
    ),
];

/// CLI steps: `(title, text, command, output)`.
pub const CLI_STEPS: [(&str, &str, &str, &str); 6] = [
    (
        "Get your IP",
        "The bare domain returns only your address, perfect for scripts.",
        "curl whatsmyip.riteshrana.engineer",
        "203.0.113.142",
    ),
    (
        "Force IPv4 or IPv6",
        "Use curl’s -4 / -6 flags, or the dedicated subdomains.",
        "curl -6 whatsmyip.riteshrana.engineer",
        "2606:4700:4700::1111",
    ),
    (
        "Full JSON telemetry",
        "Pipe into jq to pick fields.",
        "curl -s whatsmyip.riteshrana.engineer/api/ip | jq .asn",
        "\"AS13335 (Cloudflare)\"",
    ),
    (
        "Run a tool",
        "Every tool has an endpoint. Hosts, domains and ASNs go in the path.",
        "curl whatsmyip.riteshrana.engineer/api/mtr/riteshrana.engineer",
        "",
    ),
    (
        "Batch lookups",
        "POST a file of IPs, one per line (up to 50).",
        "curl -X POST -d @ips.txt whatsmyip.riteshrana.engineer/api/bulk",
        "",
    ),
    (
        "Add a shell alias",
        "Put this in ~/.bashrc or ~/.zshrc.",
        "alias myip='curl -s whatsmyip.riteshrana.engineer'",
        "",
    ),
];

/// `(option, default, effect)`.
pub const CLI_FLAGS: [(&str, &str, &str); 5] = [
    ("-4 / -6", "auto", "Force IPv4 or IPv6 transport"),
    (
        "Accept: application/json",
        "text/plain",
        "Return JSON from any endpoint",
    ),
    (
        "?format=yaml",
        "json",
        "Alternative output format on /api routes",
    ),
    ("?fields=ip,asn", "all", "Limit JSON keys"),
    (
        "-H \"X-No-Color: 1\"",
        "color on TTY",
        "Disable ANSI colours in text output",
    ),
];

#[cfg(test)]
mod tests {
    use super::{ACK_GROUPS, DBIP_CREDIT, PRIVACY_SECTIONS, RELEASES, UNRELEASED, about_stats};

    #[test]
    fn the_newest_release_is_the_version_the_api_reports() {
        // /api/health reports the crate version; the changelog must not say otherwise.
        let newest = RELEASES
            .iter()
            .find(|r| r.1 != UNRELEASED)
            .expect("a release");
        assert_eq!(newest.0, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn about_counts_the_tools_from_the_catalogue() {
        let stats = about_stats();
        assert_eq!(stats[0], ("29".to_string(), "Network & privacy tools"));
        assert_eq!(stats[0].0, shared::catalogue::tool_count().to_string());
        assert_eq!(stats.len(), 4);
    }

    #[test]
    fn acknowledgements_credit_db_ip_with_a_link() {
        assert_eq!(
            DBIP_CREDIT,
            ("IP Geolocation by DB-IP", "https://db-ip.com")
        );
        let listed = ACK_GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter())
            .any(|(name, lic, _)| *name == "DB-IP City Lite" && *lic == "CC BY 4.0");
        assert!(listed, "DB-IP missing from the data sources");
    }

    #[test]
    fn acknowledgements_name_the_tls_libraries() {
        let names: Vec<&str> = ACK_GROUPS
            .iter()
            .flat_map(|(_, items)| items.iter())
            .map(|(name, _, _)| *name)
            .collect();
        for crate_name in ["rustls", "x509-parser"] {
            assert!(names.contains(&crate_name), "{crate_name}: {names:?}");
        }
    }

    #[test]
    fn third_parties_says_port_check_only_reaches_your_own_address() {
        let text = section("Third parties");
        assert!(text.contains("Port Check has our server"), "{text}");
        assert!(text.contains("your own address"), "{text}");
    }

    #[test]
    fn third_parties_names_ripestat_and_one_tls_connection() {
        let text = section("Third parties");
        assert!(
            text.contains("ASN Profile Lookup has our server ask RIPEstat (RIPE NCC) which prefixes the AS number you enter announces"),
            "{text}"
        );
        assert!(
            text.contains("SSL / TLS Checker has our server open one TLS connection"),
            "{text}"
        );
        assert!(!text.contains("two TLS connections"), "{text}");
    }

    #[test]
    fn third_parties_names_the_tor_exit_list_download() {
        let text = section("Third parties");
        assert!(
            text.contains(
                "our server downloads the public Tor exit list from the Tor Project every hour; no visitor data is sent."
            ),
            "{text}"
        );
    }

    #[test]
    fn third_parties_names_the_location_database_downloads() {
        let text = section("Third parties");
        assert!(text.contains("DB-IP City Lite"), "{text}");
        assert!(text.contains("IPinfo Lite"), "{text}");
        assert!(text.contains("no visitor data is sent"), "{text}");
    }

    fn section(heading: &str) -> &'static str {
        PRIVACY_SECTIONS
            .iter()
            .find(|(h, _)| *h == heading)
            .map(|(_, body)| *body)
            .unwrap_or_default()
    }

    #[test]
    fn third_parties_names_every_tool_that_contacts_an_outside_service() {
        let text = section("Third parties");
        for tool in [
            "WebRTC",
            "Connectivity",
            "Rule / Routing",
            "Ad & Tracker Blocking",
            "latency",
            "IP Blocklist Check",
            "Whois",
            "DNS Resolution",
            "Censorship Check",
            "Ping Test",
            "SSL / TLS Checker",
            "Port Check",
        ] {
            assert!(text.contains(tool), "{tool} missing: {text}");
        }
    }

    #[test]
    fn third_parties_says_the_tracker_test_sends_requests_to_tracker_hosts() {
        let text = section("Third parties");
        assert!(text.contains("ad and tracker host"), "{text}");
    }
}
