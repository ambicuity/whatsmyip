**Made by:** Ritesh Rana · **Email:** contact@riteshrana.engineer\
**Version:** 0.1.18 · **Updated:** 2026-12-11
**Copyright © 2026 Ritesh Rana. All rights reserved.** Open-source project, licensed AGPL-3.0-or-later.

# whatsmyip.riteshrana.engineer

A privacy-first network toolkit written in Rust. See your IP and what your connection reveals, from a browser or a terminal. Free, anonymous, no sign-up.

```bash
curl whatsmyip.riteshrana.engineer
```

**Status:** live at https://whatsmyip.riteshrana.engineer (1.1.2).

## Sponsors

whatsmyip is free, with no sign-up and no trackers. These partners support it:

<table>
  <tr>
    <td align="center" valign="top" width="25%">
      <a href="https://jobs.riteshrana.engineer/"><img src="crates/web/public/partners/new-grad-jobs.png" alt="New Grad Jobs logo" width="64" height="64"></a><br>
      <a href="https://jobs.riteshrana.engineer/"><b>New Grad Jobs</b></a><br>
      <sub>New grad and entry-level jobs, updated every 30 minutes.</sub>
    </td>
    <td align="center" valign="top" width="25%">
      <a href="https://utilio.riteshrana.engineer/"><img src="crates/web/public/partners/utilio.png" alt="Utilio logo" width="64" height="64"></a><br>
      <a href="https://utilio.riteshrana.engineer/"><b>Utilio</b></a><br>
      <sub>546 free online tools that run in your browser.</sub>
    </td>
    <td align="center" valign="top" width="25%">
      <a href="https://www.expertedge.org/roles/devops-engineer?utm_source=riteshrana&utm_medium=newsletter&utm_campaign=team-partner"><img src="crates/web/public/partners/expertedge.png" alt="ExpertEdge logo" width="64" height="64"></a><br>
      <a href="https://www.expertedge.org/roles/devops-engineer?utm_source=riteshrana&utm_medium=newsletter&utm_campaign=team-partner"><b>ExpertEdge</b></a><br>
      <sub>DevOps courses: Kubernetes, Terraform, Argo CD and OpenTelemetry.</sub>
    </td>
    <td align="center" valign="top" width="25%">
      <a href="https://tailr.uk/"><img src="crates/web/public/partners/tailr.png" alt="Tailr logo" width="64" height="64"></a><br>
      <a href="https://tailr.uk/"><b>Tailr</b></a><br>
      <sub>Truthful, ATS-ready resumes tailored to every job.</sub>
    </td>
  </tr>
</table>

**Want to sponsor whatsmyip?** [Email contact@riteshrana.engineer](mailto:contact@riteshrana.engineer?subject=Sponsoring%20whatsmyip) with the subject "Sponsoring whatsmyip". Sponsors get a card with their logo, name and link in the site's sponsor strip and in this README.

## Tools

29 tools in four groups:

| Group | Tools |
|---|---|
| IP & network | Your IP info, connectivity test, WebRTC leak test, DNS leak test, speed test |
| Advanced | Global latency, MTR traceroute, ping test, routing test, DNS resolution, censorship check, service status, browser information, ad & tracker blocking, snapshot history |
| Security | Invisibility test, in-depth DNS leak test, IP blocklist check, SSL / TLS checker, port check, persona check, security checklist |
| Utilities | Whois, ASN profile, MAC lookup, email header analyzer, IP calculator, bulk IP lookup |

The Email Header Analyzer runs entirely in your browser: pasted headers are never sent anywhere. The only request it can make is an optional lookup of the originating IP, when you click "Look up".

## API

Base URL `https://whatsmyip.riteshrana.engineer/api`. No key needed, 60 requests per minute per IP, formats `json · text · yaml · csv`. The speed endpoints have their own budget of 200 MB per IP per minute. Traces: at most two run at a time (a third gets `503` `busy`) and one per visitor (a second gets `429` `rate_limited`), both with `Retry-After: 15`; a trace past 60 s answers `504` `timeout`. The resolver, censorship and blocklist checks work the same way: six at a time across all visitors, one of each kind per visitor, 10 s each. A visitor may hold four DNS leak runs at a time (each lasts 2 minutes); a fifth gets `429` `rate_limited` with `Retry-After` set to when the oldest ends. Ping shares the trace limits; the TLS check shares the six check slots, one per visitor, 8 s; the port check runs one at a time per visitor, 2 s per port.

```bash
curl -H 'Accept: application/json' https://whatsmyip.riteshrana.engineer/api/ip
curl https://whatsmyip.riteshrana.engineer/api/ip/1.1.1.1
curl https://whatsmyip.riteshrana.engineer/api/dns/example.com          # records, lowest TTL per type, DNSSEC (AD flag)
curl https://whatsmyip.riteshrana.engineer/api/resolvers/example.com    # 5 public resolvers, 10 timed DoH/DoT/UDP queries each
curl https://whatsmyip.riteshrana.engineer/api/censorship/example.com   # answers from 6 server vantage points with ASNs, HTTPS reach
curl https://whatsmyip.riteshrana.engineer/api/blocklist/1.1.1.1        # 26 DNS blocklists counted (only those that answered), 4 network-wide lists shown apart
curl 'https://whatsmyip.riteshrana.engineer/api/ping/1.1.1.1?count=5'   # ping from our server over IPv4, 4 to 20 probes: loss, best/avg/worst/stdev
curl 'https://whatsmyip.riteshrana.engineer/api/tls/example.com?port=443'  # TLS protocol, cipher, trust and certificate chain; ports 443 465 636 853 993 995 8443
curl 'https://whatsmyip.riteshrana.engineer/api/port?ports=22,80,443'   # 1 to 10 ports on YOUR OWN public IPv4 address only (main address only): open, closed, filtered or unknown
curl https://whatsmyip.riteshrana.engineer/api/headers   # the request headers your client sent
curl -o /dev/null 'https://whatsmyip.riteshrana.engineer/api/speed/down?bytes=10000000'   # speed test download, up to 25 MB
curl --data-binary @file https://whatsmyip.riteshrana.engineer/api/speed/up                 # speed test upload, up to 25 MB
curl 'https://whatsmyip.riteshrana.engineer/api/mtr/example.com?packets=10'                  # MTR trace over IPv4, 10 to 50 packets, up to 60 s
curl -X POST https://whatsmyip.riteshrana.engineer/api/leak     # DNS leak run: a token and 12 random names on our DNS zone
curl https://whatsmyip.riteshrana.engineer/api/leak/TOKEN       # after looking those names up: the resolvers that asked our DNS server
curl https://whatsmyip.riteshrana.engineer/api/status            # hours the API ran in the last 30 days, request rate, memory
curl -X POST --data '{"ttl_s":3600,"report":{"tool":"whatsmyip.riteshrana.engineer","results":{"IP Infos":{"ipv4":"203.0.113.xxx"}}}}' \
  https://whatsmyip.riteshrana.engineer/api/report   # store a report shaped like the site's: {"id", "expires"}
curl https://whatsmyip.riteshrana.engineer/r/ID                  # a shared report as JSON (browsers open it on the site)
```

The Global Latency Test has no API call: it times AWS regions from your own browser.

## Privacy

- Location and network data come from local GeoLite2 and DB-IP City Lite databases, not an outside API. A city from DB-IP, used only where GeoLite2 has none and both agree on the country, comes with DB-IP's region and coordinates; the whole place is marked "(approximate)" and `city_source: dbip`.
- Visitor IPs are not logged or sold.
- Outside services are contacted only by tools you run yourself (for example Whois or a blocklist check).
- Your IP Info shows a network type from two facts we can check: the address is in the Tor Project's public exit list (our server downloads it every hour; no visitor data is sent), or its network is a known hosting or VPN provider. We never claim to detect a VPN.
- The Port Check takes no target: it only connects to the address you visit from.
- The DNS leak test keeps the addresses of the resolvers that looked up its test names for 2 minutes, then deletes them (your own address only if you run your own resolver).
- A share link stores only the report you chose to share, until the expiry you picked (15 minutes to 30 days); mask IP tails first to leave your full address out.
- Settings and snapshots stay in your browser.

## Built with

| Part | Stack |
|---|---|
| Website | Rust, Leptos, WebAssembly, served from GitHub Pages |
| API | Rust, Axum, Tokio |
| Edge | Cloudflare, with a Rust Worker that sends API paths and terminal clients to the API |

## Build from source

```bash
cargo test --workspace
trunk serve --config crates/web/Trunk.toml   # website on :8080
cargo run -p api                             # API on :8090
cargo test --manifest-path crates/worker/Cargo.toml   # the Worker builds on its own
tools/compare/run.sh [base-url]              # compares a deployment's location and DNS answers with outside references (Python 3, standard library)
```

## Licence

AGPL-3.0-or-later. See `LICENSE`.

This product includes GeoLite2 data created by MaxMind, available from https://www.maxmind.com.

IP Geolocation by DB-IP (https://db-ip.com), DB-IP City Lite, licensed CC BY 4.0.

IP address data powered by IPinfo (https://ipinfo.io), IPinfo Lite, licensed CC BY-SA 4.0: a third country source that breaks ties between GeoLite2 and DB-IP.
