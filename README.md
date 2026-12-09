**Made by:** Ritesh Rana · **Email:** contact@riteshrana.engineer\
**Version:** 0.1.7 · **Updated:** 2026-12-09\
**Copyright © 2026 Ritesh Rana. All rights reserved.** Open-source project, licensed AGPL-3.0-or-later.

# whatsmyip.riteshrana.engineer

A privacy-first network toolkit written in Rust. See your IP and what your connection reveals, from a browser or a terminal. Free, anonymous, no sign-up.

```bash
curl whatsmyip.riteshrana.engineer
```

**Status:** in development; not yet live.

## Tools

| Group | Tools |
|---|---|
| IP & network | Your IP info, connectivity test, WebRTC leak test, DNS leak test, speed test |
| Advanced | Global latency, MTR traceroute, routing test, DNS resolution, censorship check, service status, browser information, ad & tracker blocking, snapshot history |
| Security | Invisibility test, in-depth DNS leak test, IP blocklist check, persona check, security checklist |
| Utilities | Whois, ASN profile, MAC lookup, IP calculator, bulk IP lookup |

## API

Base URL `https://whatsmyip.riteshrana.engineer/api`. No key needed, 60 requests per minute per IP, formats `json · text · yaml · csv`. The speed endpoints have their own budget of 200 MB per IP per minute. Traces: at most two run at a time (a third gets `503` `busy`) and one per visitor (a second gets `429` `rate_limited`), both with `Retry-After: 15`; a trace past 60 s answers `504` `timeout`. The resolver, censorship and blocklist checks work the same way: six at a time across all visitors, one of each kind per visitor, 10 s each.

```bash
curl -H 'Accept: application/json' https://whatsmyip.riteshrana.engineer/api/ip
curl https://whatsmyip.riteshrana.engineer/api/ip/1.1.1.1
curl https://whatsmyip.riteshrana.engineer/api/dns/example.com          # records, lowest TTL per type, DNSSEC (AD flag)
curl https://whatsmyip.riteshrana.engineer/api/resolvers/example.com    # 5 public resolvers, 10 timed DoH/DoT/UDP queries each
curl https://whatsmyip.riteshrana.engineer/api/censorship/example.com   # answers from 6 server vantage points with ASNs, HTTPS reach
curl https://whatsmyip.riteshrana.engineer/api/blocklist/1.1.1.1        # 10 DNS blocklists; only lists that answered are counted
curl https://whatsmyip.riteshrana.engineer/api/headers   # the request headers your client sent
curl -o /dev/null 'https://whatsmyip.riteshrana.engineer/api/speed/down?bytes=10000000'   # speed test download, up to 25 MB
curl --data-binary @file https://whatsmyip.riteshrana.engineer/api/speed/up                 # speed test upload, up to 25 MB
curl 'https://whatsmyip.riteshrana.engineer/api/mtr/example.com?packets=10'                  # MTR trace over IPv4, 10 to 50 packets, up to 60 s
curl -X POST https://whatsmyip.riteshrana.engineer/api/leak     # DNS leak run: a token and 12 random names on our DNS zone
curl https://whatsmyip.riteshrana.engineer/api/leak/TOKEN       # after looking those names up: the resolvers that asked our DNS server
```

## Privacy

- Location and network data come from a local GeoLite2 database, not an outside API.
- Visitor IPs are not logged or sold.
- Outside services are contacted only by tools you run yourself (for example Whois or a blocklist check).
- The DNS leak test keeps the addresses of the resolvers that looked up its test names for 2 minutes, then deletes them (your own address only if you run your own resolver).
- Settings and snapshots stay in your browser.

## Built with

| Part | Stack |
|---|---|
| Website | Rust, Leptos, WebAssembly, served from GitHub Pages |
| API | Rust, Axum, Tokio |
| Edge | Cloudflare |

## Build from source

```bash
cargo test --workspace
trunk serve --config crates/web/Trunk.toml   # website on :8080
cargo run -p api                             # API on :8090
```

## Licence

AGPL-3.0-or-later. See `LICENSE`.

This product includes GeoLite2 data created by MaxMind, available from https://www.maxmind.com.
