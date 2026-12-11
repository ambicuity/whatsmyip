// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.18 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Per-tool documentation, ported from the design's `TD` table (`Docs.dc.html`).
//! Generated once from the design; edit here from now on. MTR runs 10 cycles by default.

/// One tool's docs page.
pub struct ToolDoc {
    /// Doc page name, as listed in the sidebar.
    pub name: &'static str,
    pub summary: &'static str,
    pub how: &'static [&'static str],
    /// Endpoint path after `/api/`, with `{placeholders}`.
    pub endpoint: &'static str,
    /// `(field, type, meaning)`.
    pub fields: &'static [(&'static str, &'static str, &'static str)],
    pub tips: &'static [&'static str],
    pub related: &'static [&'static str],
}

/// Example values the CLI line substitutes for each placeholder (design values).
pub const EXAMPLES: [(&str, &str); 6] = [
    ("{host}", "riteshrana.engineer"),
    ("{domain}", "riteshrana.engineer"),
    ("{asn}", "AS13335"),
    ("{mac}", "3C:D9:2B:1A:4F:02"),
    ("{cidr}", "203.0.113.0/24"),
    ("{ip}", "203.0.113.142"),
];

/// Endpoints that start something and so take POST (`/api/leak` issues a DNS leak run).
const POST_ENDPOINTS: [&str; 1] = ["leak"];

/// Every tool's docs page, in no particular order; look up by name with [`find`].
pub const TOOL_DOCS: &[ToolDoc] = &[
    ToolDoc {
        name: "IP Infos & Network",
        summary: "See your public IPv4 and IPv6 addresses, ISP, ASN and approximate location in one view.",
        how: &[
            "The edge reads your address from the CF-Connecting-IP header. Nothing runs in your browser to find it.",
            "The Rust backend looks the address up in a local MaxMind database held in memory.",
            "Where MaxMind has no city, a city from a local DB-IP City Lite database is used only if both name the same country; that city, its region and its coordinates are shown as \"(approximate)\". When IPinfo Lite is also loaded and it agrees with DB-IP on a country MaxMind does not, two of three sources win: that country is shown, with DB-IP's city, and the time zone reads not available. Anycast addresses get no city.",
            "ASN, ISP, city and timezone are returned in under a millisecond, with no third-party calls.",
            "Network type reads \"Tor exit\" (the address is in the Tor Project's public exit list, downloaded hourly), \"Hosting or VPN network\" (its ASN is on our list of hosting, cloud and VPN providers) or \"Not a known hosting network\". With no exit list under 24 hours old, only a hosting network can be named; otherwise it reads \"not available\". It does not detect a VPN on its own.",
        ],
        endpoint: "ip",
        fields: &[
            ("ip", "string", "Public IPv4 address"),
            ("ipv6", "string", "Public IPv6 address, if dual-stack"),
            ("asn", "string", "Autonomous system number and name"),
            ("location", "object", "City, region, country, lat/lng"),
            (
                "city_source",
                "string",
                "geolite2, or dbip when city, region and coordinates are approximate",
            ),
            (
                "privacy",
                "object",
                "tor, hosting, and vpn/proxy repeating them for older clients; tor_list_age_h is the exit list's age; null when the ASN is unknown",
            ),
        ],
        tips: &[
            "Location is approximate, usually city-level, sometimes only country.",
            "If IPv6 is missing, your network or VPN is IPv4-only.",
            "A datacenter ASN on a home connection usually means a VPN or proxy.",
        ],
        related: &[
            "Connectivity Test",
            "ASN Profile Lookup",
            "WebRTC Leak Test",
        ],
    },
    ToolDoc {
        name: "Connectivity Test",
        summary: "Checks TCP, UDP/QUIC and ICMP reachability, handshake time and dual-stack status.",
        how: &[
            "Opens parallel probes over IPv4 and IPv6 to the nearest edge.",
            "Measures TCP handshake, QUIC setup and ICMP jitter.",
            "Reports which protocols and ports are reachable.",
        ],
        endpoint: "connectivity",
        fields: &[
            (
                "tcp.handshake_ms",
                "number",
                "Time to complete the TCP handshake",
            ),
            ("quic", "boolean", "Whether HTTP/3 over QUIC succeeded"),
            ("icmp.jitter_ms", "number", "Variance in ping round-trip"),
            ("loss_pct", "number", "Packet loss percentage"),
        ],
        tips: &[
            "Handshake under 20ms is excellent for a nearby edge.",
            "QUIC blocked usually means a corporate firewall.",
            "Any packet loss above 1% will be felt in calls and games.",
        ],
        related: &["Speed Test", "MTR Test (Traceroute)", "IP Infos & Network"],
    },
    ToolDoc {
        name: "WebRTC Leak Test",
        summary: "Detects whether your browser exposes local or real public IPs through WebRTC, even behind a VPN.",
        how: &[
            "Creates an RTCPeerConnection with public STUN servers.",
            "Collects every ICE candidate (host, srflx, relay) the browser offers.",
            "Compares candidate IPs to your visible public IP.",
        ],
        endpoint: "webrtc",
        fields: &[
            ("candidates", "array", "Every ICE candidate gathered"),
            ("type", "string", "host, srflx or relay"),
            (
                "leak",
                "boolean",
                "True if an IP differs from your public one",
            ),
            (
                "mdns",
                "boolean",
                "Whether local IPs are obfuscated with .local",
            ),
        ],
        tips: &[
            "A srflx candidate that differs from your VPN IP is a real leak.",
            "A host candidate with your real LAN address (no .local name) reads EXPOSED (Local IP): not a public leak, but it identifies your network.",
            "Disable WebRTC or use a browser extension if a leak appears.",
        ],
        related: &["DNS Leak Test", "Invisibility Test", "Browser Information"],
    },
    ToolDoc {
        name: "DNS Leak Test",
        summary: "Finds out which DNS resolvers look up names for you, revealing ISP resolvers behind a VPN.",
        how: &[
            "Our server issues 12 random names on a zone only it answers for.",
            "Your browser asks for each name; your resolvers then query our DNS server, which notes their addresses for 2 minutes.",
            "Each resolver is matched to its network (ASN) and compared with the network of your IP.",
            "One address may hold four runs at a time, each kept 2 minutes; a fifth answers 429 rate_limited with Retry-After saying when the oldest one ends.",
        ],
        endpoint: "leak",
        fields: &[
            ("resolvers", "array", "Resolvers that queried us"),
            ("org", "string", "Owner of each resolver"),
            ("kind", "string", "same_network, public, other or unknown"),
            ("leaks", "number", "Resolvers in another network"),
        ],
        tips: &[
            "Seeing your home ISP here while on a VPN is a leak.",
            "Several resolvers from one public provider are normal.",
            "Switching your browser to secure DNS sends lookups to that provider instead.",
        ],
        related: &[
            "WebRTC Leak Test",
            "DNS Resolution",
            "In-depth DNS Leak Test",
        ],
    },
    ToolDoc {
        name: "Speed Test",
        summary: "Measures download, upload, latency, jitter and bufferbloat against the nearest edge.",
        how: &[
            "Picks the closest anycast edge by latency.",
            "Saturates the link with parallel streams for download, then upload.",
            "Measures latency under load to grade bufferbloat.",
        ],
        endpoint: "speed",
        fields: &[
            ("down_mbps", "number", "Download throughput"),
            ("up_mbps", "number", "Upload throughput"),
            ("ping_ms", "number", "Idle latency"),
            ("bufferbloat", "string", "Grade A+ to F"),
        ],
        tips: &[
            "Wi-Fi often caps results. Test wired for your real line speed.",
            "Bufferbloat B or worse causes lag during uploads.",
            "Run three tests and take the median.",
        ],
        related: &[
            "Global Latency Test",
            "Connectivity Test",
            "MTR Test (Traceroute)",
        ],
    },
    ToolDoc {
        name: "Global Latency Test",
        summary: "Times requests from your browser to five AWS regions to map round-trip time from your connection.",
        how: &[
            "Your browser sends requests to AWS's public DynamoDB endpoint in IAD (N. Virginia), SFO (N. California), LHR (London), FRA (Frankfurt) and NRT (Tokyo), one region at a time.",
            "One request opens the connection, then three are timed; the median is shown, jitter is the mean change between them and loss counts the ones that failed or took over 4 seconds.",
            "Nothing readable comes back and no cookies are sent; a region that never answers reads \"not available\".",
            "Measured regions get an arc on the globe.",
        ],
        endpoint: "",
        fields: &[
            ("code", "string", "Region code"),
            ("city", "string", "Where the region is"),
            ("ms", "number", "Median round-trip"),
            ("jitter_ms", "number", "Mean change between timings"),
            ("loss_pct", "number", "Requests that failed, in percent"),
        ],
        tips: &[
            "Latency grows roughly 1ms per 100km of fibre.",
            "Sudden spikes on one region suggest a routing issue.",
            "Compare with MTR to locate the slow hop.",
        ],
        related: &["Speed Test", "MTR Test (Traceroute)", "Rule / Routing Test"],
    },
    ToolDoc {
        name: "MTR Test (Traceroute)",
        summary: "Combines traceroute and ping to show every hop to a target and where loss or delay begins.",
        how: &[
            "Runs mtr on our server towards the target's IPv4 address with ICMP probes.",
            "Repeats 10 cycles by default (10 to 50 with ?packets=) to gather loss and latency per hop.",
            "Resolves reverse DNS, ASN and location for each public hop.",
        ],
        endpoint: "mtr/{host}",
        fields: &[
            ("route", "array", "Ordered list of hops"),
            ("loss_pct", "number", "Loss at that hop"),
            ("avg_ms", "number", "Mean latency"),
            ("asn", "string", "Network owning the hop"),
        ],
        tips: &[
            "Loss at one middle hop only is usually ICMP rate-limiting, not a problem.",
            "Loss that continues to the final hop is real.",
            "A jump in latency between two hops shows the slow link.",
        ],
        related: &[
            "Global Latency Test",
            "Rule / Routing Test",
            "ASN Profile Lookup",
        ],
    },
    ToolDoc {
        name: "Rule / Routing Test",
        summary: "Checks whether your traffic leaves through the same public address on every path, and which AS path a trace crosses.",
        how: &[
            "Your browser reads your exit address through Cloudflare, straight from our IPv4 host and over STUN (UDP); this comparison has no API endpoint.",
            "Reports MATCHED when they agree and names the path that differs when they do not.",
            "Shows the Cloudflare data centre that served you and the AS path of the last MTR trace.",
        ],
        endpoint: "mtr/{host}",
        fields: &[
            (
                "route",
                "array",
                "Hops of the trace; their asn values give the AS path",
            ),
            ("asn", "string", "Network owning a hop"),
            ("reached", "boolean", "Whether the trace reached the target"),
        ],
        tips: &[
            "A single AS hop means direct peering, the best case.",
            "Long AS paths add latency and points of failure.",
            "Use this with MTR to explain slow routes.",
        ],
        related: &[
            "MTR Test (Traceroute)",
            "ASN Profile Lookup",
            "Global Latency Test",
        ],
    },
    ToolDoc {
        name: "DNS Resolution",
        summary: "Looks up A, AAAA, CNAME, MX, TXT and NS records and compares public DoH/DoT resolvers.",
        how: &[
            "Our server asks the resolver chosen in Settings (Cloudflare by default) for each record type.",
            "DNSSEC status is the resolver's own verdict (the AD flag): validated, or not signed.",
            "Cloudflare, Google, Quad9, NextDNS and OpenDNS each answer ten timed queries from our server over DoH, DoT or UDP (/api/resolvers/{domain}).",
        ],
        endpoint: "dns/{domain}",
        fields: &[
            (
                "A",
                "array",
                "IPv4 addresses (also AAAA, CNAME, MX, TXT, NS)",
            ),
            (
                "ttl",
                "object",
                "Lowest TTL in seconds per type; null when the type has no records",
            ),
            (
                "dnssec",
                "boolean",
                "Validated by the resolver; null when not known",
            ),
            ("resolver", "string", "Resolver that answered"),
        ],
        tips: &[
            "Different answers between resolvers may mean geo-DNS or tampering.",
            "Low TTLs make changes propagate fast but cost more queries.",
            "DNSSEC valid means a validating resolver checked the signatures.",
        ],
        related: &["Censorship Check", "DNS Leak Test", "Whois Search"],
    },
    ToolDoc {
        name: "Censorship Check",
        summary: "Compares a domain's DNS answers from our server and from your own browser, and checks the site answers HTTPS.",
        how: &[
            "Our server asks five public resolvers over DoH and Cloudflare over plain DNS.",
            "Your browser asks Cloudflare and Google over DoH; each answer is matched to its network (ASN).",
            "An answer is flagged when it is a private address the other vantage points did not agree on, an NXDOMAIN others did not get, or from networks no other vantage point saw. A name that resolves to the same private address everywhere is a match, and the page says so.",
        ],
        endpoint: "censorship/{domain}",
        fields: &[
            ("server", "array", "Our server's vantage points"),
            ("outcome", "string", "answers, nxdomain or failed"),
            ("asns", "array", "Networks of the answers"),
            ("reach", "object", "HTTPS reach from our server"),
        ],
        tips: &[
            "Tampering seen only from your browser points at your network or ISP.",
            "CDNs answer with different addresses in different places; networks should still match.",
            "Use encrypted DNS + ECH where supported to bypass.",
        ],
        related: &["DNS Resolution", "DNS Leak Test", "Rule / Routing Test"],
    },
    ToolDoc {
        name: "Service Status",
        summary: "Health of our Rust API and its GeoIP data, with a 30-day record of the hours it was running.",
        how: &[
            "The page reads /api/health for the API version and GeoIP build, and times it every 5 seconds from your browser for the average latency.",
            "The API records each UTC hour it runs (no addresses, no requests) and keeps 30 days; /api/status turns that into 60 bars of 12 hours.",
            "Uptime counts the hours recorded since the first record; an hour with no record means the API was not there to write it.",
            "Throughput is the API's requests per second over the last full minute; memory is its resident size, in MiB.",
        ],
        endpoint: "status",
        fields: &[
            (
                "uptime_pct",
                "number",
                "Hours up since the first record, in percent",
            ),
            ("hours_up", "number", "Hours recorded in the last 30 days"),
            (
                "requests_per_s",
                "number",
                "Requests per second, last full minute",
            ),
            ("memory_bytes", "number", "Resident memory"),
            ("bars", "array", "60 bars of 12 hours, oldest first"),
        ],
        tips: &[
            "Green bars are fully up, amber bars had hours with no record, grey bars have no data yet.",
            "A new server starts with no history: the record begins at its first hour.",
            "Check this page after any outage you notice.",
        ],
        related: &["Browser Information", "Connectivity Test", "Speed Test"],
    },
    ToolDoc {
        name: "Browser Information",
        summary: "Shows what your browser reveals: user agent, platform, screen, WebGL renderer, TLS fingerprint and headers.",
        how: &[
            "Reads navigator, screen and WebGL properties locally.",
            "Edge, Opera, Vivaldi and Samsung Internet name themselves in the User-Agent; any other Chromium browser (Brave, Arc, …) reads \"Chrome or Chromium-based\". Architecture reads not available on a Mac: Apple Silicon Macs report Intel too.",
            "The server echoes your request headers and TLS JA3/JA4 hashes.",
            "Nothing is stored; everything is computed per request.",
        ],
        endpoint: "headers",
        fields: &[
            ("user_agent", "string", "Raw User-Agent header"),
            ("ja4", "string", "TLS client fingerprint"),
            ("webgl.renderer", "string", "Unmasked GPU string"),
            ("headers", "object", "Full request headers"),
        ],
        tips: &[
            "A unique GPU string makes you easier to track.",
            "JA4 mismatched with your user agent suggests a spoofed browser.",
            "Accept-Language reveals your preferred languages.",
        ],
        related: &[
            "In-depth Persona Check",
            "Ad & Tracker Blocking",
            "WebRTC Leak Test",
        ],
    },
    ToolDoc {
        name: "Ad & Tracker Blocking",
        summary: "Sends one request to each of 8 known ad, analytics and tracking hosts, and runs canvas and audio fingerprint probes, to see what your setup blocks.",
        how: &[
            "First asks this site's own /api/health; if that fails (for example, you are offline), the result reads not available.",
            "Then sends one request without cookies to each tracker host listed; a request that cannot connect (as DNS and sinkhole blockers make it) counts as blocked, one that gets any answer as allowed.",
            "Runs canvas and audio fingerprint probes in your browser.",
            "SECURE only when every request was blocked and both probes read protected; PARTIAL from half the requests blocked.",
        ],
        endpoint: "trackers",
        fields: &[
            ("blocked", "number", "Requests that could not connect"),
            ("total", "number", "Requests measured (not timed out)"),
            ("fingerprinting", "object", "Probe results"),
            ("score", "number", "Requests blocked, in percent"),
        ],
        tips: &[
            "Above 90% means your blocker covers the big networks.",
            "Fingerprint probes need a privacy browser, not just an ad blocker.",
            "Results vary by filter list, so update yours regularly.",
        ],
        related: &[
            "In-depth Persona Check",
            "Browser Information",
            "Security Checklist",
        ],
    },
    ToolDoc {
        name: "Snapshot History",
        summary: "A local timeline of your IP, ISP and location over time, useful for spotting changes and VPN drops.",
        how: &[
            "Each snapshot stores IP, ISP, location and latency in your browser.",
            "Auto-snapshot runs on each visit when enabled.",
            "Changes are highlighted; export to CSV anytime.",
        ],
        endpoint: "snapshot",
        fields: &[
            ("taken_at", "string", "ISO timestamp"),
            ("ip", "string", "IP at that time"),
            ("isp", "string", "Provider"),
            ("changed", "boolean", "Differs from previous"),
        ],
        tips: &[
            "Snapshots never leave your device.",
            "Frequent ISP changes on a fixed line suggest failover.",
            "Disable in Settings → Privacy to stop recording.",
        ],
        related: &["IP Infos & Network", "Bulk IP Lookup", "Service Status"],
    },
    ToolDoc {
        name: "Whois Search",
        summary: "Queries RDAP and WHOIS registries for domain registrar, dates, nameservers and status.",
        how: &[
            "Finds the authoritative RDAP server via IANA bootstrap.",
            "Fetches the structured RDAP record, falling back to WHOIS.",
            "Normalises dates, status codes and contacts.",
        ],
        endpoint: "whois/{domain}",
        fields: &[
            ("registrar", "string", "Sponsoring registrar"),
            ("created", "string", "Registration date"),
            ("expires", "string", "Expiry date"),
            ("nameservers", "array", "Delegated NS"),
        ],
        tips: &[
            "Redacted contacts are normal under GDPR.",
            "clientTransferProhibited protects against hijacking.",
            "Expiry within 30 days is flagged.",
        ],
        related: &["DNS Resolution", "ASN Profile Lookup", "IP Calculator"],
    },
    ToolDoc {
        name: "ASN Profile Lookup",
        summary: "Profiles an autonomous system: owner, the prefixes it announces and its address space.",
        how: &[
            "The name, address blocks and IPv4 address space come from the local GeoLite2 ASN database.",
            "Announced prefixes come from RIPEstat (RIPE NCC) for the current hour, asked only when you run the lookup; only the AS number is sent.",
            "Answers are kept for an hour. When RIPEstat is slow the row reads not available, and the next lookup has it.",
            "Registry, headquarters, peering and transit are not measured here and read not available.",
        ],
        endpoint: "asn/{asn}",
        fields: &[
            ("name", "string", "Organisation"),
            (
                "announced_v4",
                "number",
                "IPv4 prefixes announced now (RIPEstat), null if unknown",
            ),
            (
                "announced_v6",
                "number",
                "IPv6 prefixes announced now (RIPEstat), null if unknown",
            ),
            (
                "prefixes_v4",
                "number",
                "IPv4 blocks GeoLite2 maps to the AS (not the BGP count)",
            ),
            ("ipv4_addresses", "number", "IPv4 addresses in those blocks"),
        ],
        tips: &[
            "Announced prefixes change as networks reroute; the count is for the current hour.",
            "A large network can take several seconds to count; run it again if it reads not available.",
            "Use with MTR to identify who owns a slow hop.",
        ],
        related: &[
            "MTR Test (Traceroute)",
            "Whois Search",
            "IP Infos & Network",
        ],
    },
    ToolDoc {
        name: "MAC Lookup",
        summary: "Identifies a network card manufacturer from a MAC address using the IEEE OUI registry.",
        how: &[
            "Normalises the address to 12 hex digits.",
            "Checks the locally-administered bit for randomised MACs.",
            "Matches the first 24 bits against the IEEE registry.",
        ],
        endpoint: "mac/{mac}",
        fields: &[
            ("vendor", "string", "Registered manufacturer"),
            ("oui", "string", "First three octets"),
            ("private", "boolean", "Randomised address"),
            ("block", "string", "MA-L, MA-M or MA-S"),
        ],
        tips: &[
            "Phones randomise MACs per network, so the vendor will be unknown.",
            "Only the first half identifies the vendor.",
            "MACs never cross routers, so this is for local devices.",
        ],
        related: &["IP Calculator", "Browser Information", "Bulk IP Lookup"],
    },
    ToolDoc {
        name: "IP Calculator",
        summary: "CIDR subnet calculator with masks, ranges, host counts and a bit-level breakdown.",
        how: &[
            "Parses the address and prefix length.",
            "Applies the mask to derive network and broadcast addresses.",
            "Shows network vs host bits in binary.",
        ],
        endpoint: "calc/{cidr}",
        fields: &[
            ("network", "string", "Network address"),
            ("broadcast", "string", "Broadcast address"),
            ("hosts", "number", "Usable hosts"),
            ("wildcard", "string", "Inverse mask"),
        ],
        tips: &[
            "/31 and /32 have no broadcast; they are for point-to-point and single hosts.",
            "Wildcard masks are used in ACLs.",
            "Each prefix step halves the number of hosts.",
        ],
        related: &["Bulk IP Lookup", "ASN Profile Lookup", "MAC Lookup"],
    },
    ToolDoc {
        name: "Bulk IP Lookup",
        summary: "Analyse up to 50 IPs at once for location, ASN, subnet and latency, with CSV/JSON export.",
        how: &[
            "Parses IPs from lines or commas and drops duplicates.",
            "Looks each up in the local GeoIP database.",
            "Exports results as CSV or JSON.",
        ],
        endpoint: "bulk",
        fields: &[
            ("ip", "string", "Input address"),
            ("country", "string", "ISO country"),
            ("asn", "string", "Network"),
            ("subnet", "string", "Covering /24"),
        ],
        tips: &[
            "Invalid lines are flagged, not dropped.",
            "Split larger lists into batches of 50.",
            "Results are not stored server-side.",
        ],
        related: &["IP Calculator", "IP Infos & Network", "IP Blocklist Check"],
    },
    ToolDoc {
        name: "Invisibility Test",
        summary: "Checks how visible your IP is to scanners: ICMP echo, open ports, OS fingerprint and UPnP.",
        how: &[
            "Sends ICMP echo and a 1,000-port TCP SYN scan to your IP.",
            "Attempts passive OS fingerprinting from TCP options.",
            "Checks UPnP/NAT-PMP exposure.",
        ],
        endpoint: "invisibility",
        fields: &[
            ("icmp", "string", "Stealth or responding"),
            ("open_ports", "array", "Reachable ports"),
            ("os_guess", "string", "Passive OS fingerprint"),
            ("score", "number", "Invisibility percentage"),
        ],
        tips: &[
            "Stealth means no response at all, the best result.",
            "Any open port should be one you intended to expose.",
            "Disable UPnP on your router if it is open.",
        ],
        related: &[
            "IP Blocklist Check",
            "Security Checklist",
            "In-depth Persona Check",
        ],
    },
    ToolDoc {
        name: "In-depth DNS Leak Test",
        summary: "Counts every query your resolvers sent our DNS server and names each resolver behind them.",
        how: &[
            "Looks up 12 random names on our zone, four at a time.",
            "Counts the queries our DNS server received for them, retries included.",
            "Lists each resolver with its owner, country and whether it sits in your network.",
        ],
        endpoint: "leak",
        fields: &[
            ("queries", "number", "Queries our server received"),
            ("resolvers", "array", "Resolvers that queried us"),
            ("score", "number", "Share of resolvers in another network"),
            ("leaks", "number", "Resolvers in another network"),
        ],
        tips: &[
            "Run it again after changing VPN or DNS settings.",
            "A resolver in another network than your VPN is a leak.",
            "Many queries from one resolver are retries, not extra leaks.",
        ],
        related: &["DNS Leak Test", "WebRTC Leak Test", "Invisibility Test"],
    },
    ToolDoc {
        name: "IP Blocklist Check",
        summary: "Checks your IP against 26 public DNS blocklists such as Spamhaus, SpamCop and Barracuda.",
        how: &[
            "Our server queries each list through its own resolver.",
            "A list counts only if it reports its test entry (127.0.0.2); lists that refuse or time out are left out.",
            "Summarises listed versus the lists that answered.",
            "Four network-wide lists, which list whole provider networks at once, are shown apart and never change the result.",
        ],
        endpoint: "blocklist/{ip}",
        fields: &[
            ("listed", "number", "Lists including the IP"),
            ("answered", "number", "Lists that answered"),
            ("lists", "array", "Per-list result"),
            ("state", "string", "listed, clean or no_answer"),
            (
                "tier",
                "string",
                "listing (counted) or network (never counted)",
            ),
        ],
        tips: &[
            "Shared VPN IPs are often listed, and not necessarily your fault.",
            "Listings block email delivery and trigger captchas.",
            "Most lists offer a delisting form.",
        ],
        related: &["Invisibility Test", "Bulk IP Lookup", "Security Checklist"],
    },
    ToolDoc {
        name: "In-depth Persona Check",
        summary: "Builds your digital footprint profile from fingerprint entropy, canvas, audio and UA consistency.",
        how: &[
            "Collects fingerprint signals locally in the browser.",
            "Estimates entropy in bits against a reference population.",
            "Classifies your profile into a privacy persona.",
        ],
        endpoint: "persona",
        fields: &[
            ("entropy_bits", "number", "Fingerprint uniqueness"),
            ("canvas", "string", "Randomized or stable"),
            ("persona", "string", "Assigned archetype"),
            ("ua_match", "boolean", "UA consistent with signals"),
        ],
        tips: &[
            "Higher entropy means more unique and more trackable.",
            "Randomised canvas is a strong privacy signal.",
            "A UA mismatch can itself make you stand out.",
        ],
        related: &[
            "Cyber Archetype Atlas",
            "Browser Information",
            "Ad & Tracker Blocking",
        ],
    },
    ToolDoc {
        name: "Cyber Archetype Atlas",
        summary: "Visualises your privacy persona on a 3D particle atlas alongside anonymity, footprint and entropy scores.",
        how: &[
            "Combines persona, blocklist and invisibility results.",
            "Places your profile among archetype clusters.",
            "Animates data flow between your node and peers.",
        ],
        endpoint: "atlas",
        fields: &[
            ("persona", "string", "Archetype name"),
            ("anonymity", "number", "Anonymity index"),
            ("footprint", "string", "Low, medium or high"),
            ("entropy", "number", "Behavioral entropy"),
        ],
        tips: &[
            "Ghost Node is the most private archetype.",
            "Scores update when you re-run the underlying tests.",
            "Pause rotation to read labels.",
        ],
        related: &[
            "In-depth Persona Check",
            "Security Checklist",
            "IP Blocklist Check",
        ],
    },
    ToolDoc {
        name: "Security Checklist",
        summary: "An eight-point checklist summarising your DNS, WebRTC, blocklist, ICMP and fingerprint protections.",
        how: &[
            "Pulls results from every security tool.",
            "Marks each control as passing or needing attention.",
            "Computes a single secured percentage.",
        ],
        endpoint: "checklist",
        fields: &[
            ("items", "array", "Each control and state"),
            ("secured_pct", "number", "Overall score"),
            ("failing", "array", "Controls to fix"),
            ("updated", "string", "Last evaluation"),
        ],
        tips: &[
            "Fix failing items top to bottom; they are ordered by impact.",
            "You can tick items manually after fixing them.",
            "Re-run tests to refresh the score.",
        ],
        related: &[
            "Invisibility Test",
            "In-depth DNS Leak Test",
            "Ad & Tracker Blocking",
        ],
    },
];

/// The docs entry for a tool page.
pub fn find(name: &str) -> Option<&'static ToolDoc> {
    TOOL_DOCS
        .iter()
        .chain(super::new_tools::NEW_TOOL_DOCS)
        .find(|d| d.name == name)
}

/// The terminal command shown on a tool page (`curl whatsmyip…/api/<endpoint>` with examples).
/// The HTTP method and path the docs show; `None` for a tool that runs only in the browser.
pub fn api_line(doc: &ToolDoc) -> Option<(&'static str, String)> {
    if doc.endpoint.is_empty() {
        return None;
    }
    let method = if POST_ENDPOINTS.contains(&doc.endpoint) {
        "POST"
    } else {
        "GET"
    };
    Some((method, format!("/api/{}", doc.endpoint)))
}

/// The terminal example; a browser-only tool gets a note instead of a command.
pub fn cli_line(doc: &ToolDoc) -> String {
    if doc.endpoint.is_empty() {
        return "# Runs in your browser only: there is no API call for it.".into();
    }
    let path = EXAMPLES
        .iter()
        .fold(doc.endpoint.to_string(), |p, (k, v)| p.replace(k, v));
    let post = if POST_ENDPOINTS.contains(&doc.endpoint) {
        "-X POST "
    } else {
        ""
    };
    format!("curl {post}whatsmyip.riteshrana.engineer/api/{path}")
}

#[cfg(test)]
mod tests {
    use super::find;
    use shared::dnsbl::{LISTS, Tier};

    #[test]
    fn tracker_docs_say_what_the_test_does() {
        use shared::trackers::{CATALOGUE, Kind};
        let hosts = CATALOGUE
            .iter()
            .filter(|t| matches!(t.kind, Kind::Network { .. }))
            .count();
        let doc = find("Ad & Tracker Blocking").unwrap();
        assert!(
            doc.summary.contains(&format!(" {hosts} known ")),
            "{}",
            doc.summary
        );
        let all = [doc.summary]
            .iter()
            .chain(doc.how)
            .copied()
            .collect::<String>();
        assert!(!all.contains("font") && !all.contains("120"), "{all}");
        assert!(all.contains("canvas and audio"), "{all}");
    }

    #[test]
    fn blocklist_docs_count_the_lists_that_are_asked() {
        let counted = LISTS.iter().filter(|l| l.tier == Tier::Listing).count();
        let doc = find("IP Blocklist Check").unwrap();
        assert!(
            doc.summary
                .contains(&format!(" {counted} public DNS blocklists")),
            "{}",
            doc.summary
        );
        assert!(doc.fields.iter().any(|f| f.0 == "tier"));
    }

    #[test]
    fn ip_info_docs_use_the_network_type_words_the_page_shows() {
        let d = find("IP Infos & Network").expect("doc");
        let how = d.how.join(" ");
        for phrase in shared::privacy::NETWORK_TYPES {
            assert!(how.contains(phrase), "{phrase}: {how}");
        }
        assert!(how.contains("not available"), "{how}");
        assert!(!how.to_lowercase().contains("residential"), "{how}");
    }

    #[test]
    fn asn_docs_claim_only_what_the_lookup_measures() {
        let d = find("ASN Profile Lookup").expect("doc");
        let all = format!("{} {:?} {:?} {:?}", d.summary, d.how, d.fields, d.tips);
        for claim in ["PeeringDB", "RouteViews", "IXPs", "upstreams", "Upstream"] {
            assert!(!all.contains(claim), "{claim}: {all}");
        }
        assert!(
            all.contains("RIPEstat") && all.contains("announced_v4"),
            "{all}"
        );
    }
}
