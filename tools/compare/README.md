**Made by:** Ritesh Rana · **Email:** contact@riteshrana.engineer\
**Version:** 0.1.0 · **Updated:** 2026-12-10\
**Copyright © 2026 Ritesh Rana. All rights reserved.** Open-source project, licensed AGPL-3.0-or-later.

# Comparison against outside references

Measures a deployment of this site against public references, so every release is checked the same way.

```bash
tools/compare/run.sh                          # production
tools/compare/run.sh http://localhost:8090    # a local API
```

Python 3 standard library and `dig` only. Each script prints one line per metric (`ok` or `FAIL`) and `run.sh` prints `PASS` or `FAIL` per script, exiting non-zero when any fails.

| Script | Metric | Reference | Threshold |
|---|---|---|---|
| `geo.py` | ASN | RIPEstat prefix overview or ipinfo.io | 41 of 43 addresses |
| `geo.py` | Country | ipinfo.io or ipwho.is | 41 of 43 |
| `geo.py` | City present | none (our answer only) | 38 of 40 ordinary addresses |
| `geo.py` | City absent on anycast (1.1.1.1, 9.9.9.9, 2606:4700:4700::1111) | none | 3 of 3 |
| `records.py` | DNS record sets (A, AAAA, MX, NS, TXT for 8 domains) | `dig @1.1.1.1` | 34 of 40 |
| `records.py` | WHOIS created, expires, registrar for 6 domains | rdap.org | 6 of 6 |
| `records.py` | WHOIS record exists for `proton.me` and `nic.io` | none | both |
| `records.py` | MAC vendor for 8 prefixes | api.macvendors.com | 8 of 8 |
| `records.py` | Traceroute to 1.1.1.1 has no private hop | none | 0 private hops |

Be polite to the references: one request per reference per address, 0.5 s apart (1.2 s for api.macvendors.com). A reference that errors is reported as "reference unavailable" and does not fail the run. Run it once per release, not in a loop.
