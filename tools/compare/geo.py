# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-10
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
"""IP lookups of a deployed site against outside references.

Usage: python3 -I tools/compare/geo.py <base-url>

Prints one line per metric and exits 1 when a threshold fails. A reference that does
not answer is reported as "reference unavailable" and never fails the run.
Standard library only; one request per reference per address, 0.5 s apart.
"""

import json
import sys
import time
import urllib.request

USER_AGENT = "whatsmyip-compare/1"
TIMEOUT_S = 25
SPACING_S = 0.5

# Non-anycast public infrastructure across the five registries: universities, NTP,
# IXPs, ccTLD registries, ISPs' own sites.
ORDINARY = (
    "193.0.6.139 200.160.2.3 196.216.2.6 129.250.35.250 168.126.63.1 139.130.4.5 "
    "151.101.1.140 13.107.42.14 128.112.128.15 18.9.22.69 171.67.215.200 131.111.150.25 "
    "130.59.31.80 141.2.1.1 133.11.114.194 202.12.27.33 203.178.141.194 163.7.134.123 "
    "200.3.14.10 201.159.221.68 190.93.176.11 196.1.0.14 41.220.238.2 154.0.168.1 "
    "102.130.49.144 62.40.96.11 194.0.0.53 195.66.241.170 80.249.208.1 91.198.174.192 "
    "185.199.108.153 5.9.1.1 46.4.0.1 51.15.0.1 163.172.0.1 82.94.168.1 213.248.64.1 "
    "212.58.244.20 77.72.224.1 89.16.167.134"
).split()
# Anycast resolvers: no single place of use, so no city may be shown.
ANYCAST = ["1.1.1.1", "9.9.9.9", "2606:4700:4700::1111"]

# (minimum, out of) per metric.
ASN_MIN = 41
COUNTRY_MIN = 41
CITY_MIN = 38


class Unavailable(Exception):
    """A request that did not give a usable answer."""


def get(url):
    """JSON from `url`, or `Unavailable` with a short reason."""
    req = urllib.request.Request(
        url, headers={"Accept": "application/json", "User-Agent": USER_AGENT}
    )
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT_S) as resp:
            return json.loads(resp.read())
    except Exception as exc:  # any network, HTTP or JSON failure
        raise Unavailable(str(exc)[:80]) from exc


def polite(url):
    """`get` followed by the fixed pause; `None` when the reference is unavailable."""
    try:
        return get(url)
    except Unavailable:
        return None
    finally:
        time.sleep(SPACING_S)


def ipinfo_asn(doc):
    try:
        return int(doc["org"].split()[0][2:])
    except (KeyError, TypeError, ValueError, IndexError):
        return None


def ripe_asn(doc):
    try:
        return int(doc["data"]["asns"][0]["asn"])
    except (KeyError, TypeError, ValueError, IndexError):
        return None


def ipwho_cc(doc):
    if not doc or doc.get("success") is False:
        return None
    return doc.get("country_code")


def row_for(base, ip):
    """Our answer and the references' for one address."""
    ours = polite(f"{base}/api/ip/{ip}") or {"_err": True}
    ipinfo = polite(f"https://ipinfo.io/{ip}/json") or {}
    ipwho = polite(f"https://ipwho.is/{ip}") or {}
    ripe = polite(f"https://stat.ripe.net/data/prefix-overview/data.json?resource={ip}") or {}
    return {
        "ip": ip,
        "ours_err": "_err" in ours,
        "asn": ours.get("asn_number"),
        "cc": ours.get("country_code"),
        "city": ours.get("city"),
        "asn_refs": [a for a in (ripe_asn(ripe), ipinfo_asn(ipinfo)) if a is not None],
        "cc_refs": [c for c in (ipinfo.get("country"), ipwho_cc(ipwho)) if c],
    }


def agreement(rows, ours_key, refs_key, minimum):
    """(passed, line): ours equals one of the references, misses within the allowance."""
    allowed = len(rows) - minimum
    compared = [r for r in rows if r[refs_key]]
    misses = [r["ip"] for r in compared if r[ours_key] not in r[refs_key]]
    skipped = len(rows) - len(compared)
    note = f", reference unavailable for {skipped}" if skipped else ""
    line = f"{len(compared) - len(misses)}/{len(compared)} (need >= {minimum}/{len(rows)}{note})"
    if misses:
        line += f"; differs: {' '.join(misses)}"
    return len(misses) <= allowed, line


def report(name, passed, line):
    print(f"{'ok  ' if passed else 'FAIL'} {name}: {line}")
    return passed


def main(argv):
    if len(argv) != 2 or not argv[1].startswith(("http://", "https://")):
        print("usage: geo.py <base-url>", file=sys.stderr)
        return 2
    base = argv[1].rstrip("/")
    rows = [row_for(base, ip) for ip in ORDINARY + ANYCAST]
    ordinary = rows[: len(ORDINARY)]
    anycast = rows[len(ORDINARY):]
    results = [
        report("ASN equals RIPEstat or ipinfo", *agreement(rows, "asn", "asn_refs", ASN_MIN)),
        report("country equals ipinfo or ipwho", *agreement(rows, "cc", "cc_refs", COUNTRY_MIN)),
    ]
    with_city = [r for r in ordinary if r["city"]]
    without = " ".join(r["ip"] for r in ordinary if not r["city"])
    line = f"{len(with_city)}/{len(ordinary)} (need >= {CITY_MIN})"
    results.append(report("city present", len(with_city) >= CITY_MIN,
                          line + (f"; missing: {without}" if without else "")))
    shown = [f"{r['ip']}={r['city']}" for r in anycast if r["city"]]
    results.append(report("city absent on anycast", not shown,
                          f"{len(anycast) - len(shown)}/{len(anycast)}"
                          + (f"; shown: {' '.join(shown)}" if shown else "")))
    errors = [r["ip"] for r in rows if r["ours_err"]]
    if errors:
        print(f"note: our API did not answer for {' '.join(errors)}")
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
