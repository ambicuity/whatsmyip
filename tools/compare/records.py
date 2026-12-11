# Made by: Ritesh Rana · Email: contact@riteshrana.engineer
# Version: 0.1.0 · Updated: 2026-12-10
# Copyright © 2026 Ritesh Rana. All rights reserved.
# SPDX-License-Identifier: AGPL-3.0-or-later
"""DNS, WHOIS, MAC vendor and traceroute of a deployed site against outside references.

Usage: python3 -I tools/compare/records.py <base-url>

Prints one line per metric and exits 1 when a threshold fails. A reference that does
not answer is reported as "reference unavailable" and never fails the run.
Standard library plus the `dig` command; requests to a reference are 0.5 s apart
(1.2 s for api.macvendors.com, which allows one request a second).
"""

import ipaddress
import json
import re
import subprocess
import sys
import time
import urllib.parse
import urllib.request

USER_AGENT = "whatsmyip-compare/1"
TIMEOUT_S = 40
SPACING_S = 0.5
MAC_SPACING_S = 1.2

DNS_DOMAINS = ["example.com", "github.com", "wikipedia.org", "cloudflare.com",
               "bbc.co.uk", "gov.uk", "riteshrana.engineer", "proton.me"]
DNS_TYPES = ["A", "AAAA", "MX", "NS", "TXT"]
DNS_MIN = 34
WHOIS_EQUAL = ["example.com", "github.com", "wikipedia.org", "cloudflare.com",
               "bbc.co.uk", "riteshrana.engineer"]
WHOIS_PRESENT = ["proton.me", "nic.io"]
MACS = ["00:1A:2B:00:00:00", "F4:5C:89:00:00:01", "3C:5A:B4:00:00:01", "B8:27:EB:00:00:01",
        "00:50:56:00:00:01", "FC:FB:FB:00:00:01", "DC:A6:32:00:00:01", "00:00:5E:00:01:01"]
MTR_TARGET = "1.1.1.1"


class Unavailable(Exception):
    """A request that did not give a usable answer."""


def fetch(url, raw=False, spacing=SPACING_S):
    """JSON (or text when `raw`) from `url`, then the fixed pause. Raises `Unavailable`."""
    req = urllib.request.Request(
        url, headers={"Accept": "application/json", "User-Agent": USER_AGENT}
    )
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT_S) as resp:
            body = resp.read()
            return body.decode() if raw else json.loads(body)
    except Exception as exc:  # any network, HTTP or JSON failure
        raise Unavailable(str(exc)[:80]) from exc
    finally:
        time.sleep(spacing)


def ours(base, path):
    """Our API's JSON, or `{}` when it did not answer (counted against us)."""
    try:
        return fetch(f"{base}{path}")
    except Unavailable:
        return {}


def report(name, passed, line):
    print(f"{'ok  ' if passed else 'FAIL'} {name}: {line}")
    return passed


def norm_records(values):
    return sorted(v.strip().strip('"').lower().rstrip(".") for v in values if v.strip())


def dig(name, rtype):
    """Records from `dig @1.1.1.1`. The name is one of ours, passed as an argument."""
    try:
        out = subprocess.run(["dig", "+short", "+time=4", "+tries=1", "@1.1.1.1", name, rtype],
                             capture_output=True, text=True, timeout=20, check=True).stdout
    except (OSError, subprocess.SubprocessError) as exc:
        raise Unavailable(str(exc)[:80]) from exc
    # CNAME chain lines precede the answer for A/AAAA; the API reports only final records.
    lines = out.splitlines()
    if rtype in ("A", "AAAA"):
        lines = [x for x in lines if _is_ip(x.strip())]
    return norm_records(lines)


def _is_ip(text):
    try:
        ipaddress.ip_address(text)
        return True
    except ValueError:
        return False


def check_dns(base):
    same = total = 0
    unavailable, diffs = 0, []
    for domain in DNS_DOMAINS:
        doc = ours(base, f"/api/dns/{domain}")
        for rtype in DNS_TYPES:
            try:
                ref = dig(domain, rtype)
            except Unavailable:
                unavailable += 1
                continue
            total += 1
            if norm_records(doc.get(rtype) or []) == ref:
                same += 1
            else:
                diffs.append(f"{domain}/{rtype}")
    allowed = len(DNS_DOMAINS) * len(DNS_TYPES) - DNS_MIN
    note = f", reference unavailable for {unavailable}" if unavailable else ""
    line = f"{same}/{total} identical (need >= {DNS_MIN}/40{note})"
    if diffs:
        line += f"; differs: {' '.join(diffs)}"
    return report("DNS record sets equal dig @1.1.1.1", total - same <= allowed, line)


def rdap_facts(doc):
    """(created, expires, registrar) from an RDAP domain object."""
    events = {e.get("eventAction"): (e.get("eventDate") or "")[:10]
              for e in doc.get("events", [])}
    registrar = None
    for entity in doc.get("entities", []):
        if "registrar" in entity.get("roles", []):
            for item in (entity.get("vcardArray") or [None, []])[1]:
                if item and item[0] == "fn":
                    registrar = item[3]
    return events.get("registration"), events.get("expiration"), registrar


def same_name(a, b):
    """Registrar names equal after case and punctuation, or one contains the other."""
    clean = lambda s: re.sub(r"[^a-z0-9]+", " ", (s or "").lower()).strip()
    a, b = clean(a), clean(b)
    return bool(a and b) and (a == b or a in b or b in a)


def whois_line(base, domain):
    """(state, text): state is True (equal), False (differs) or None (reference down)."""
    doc = ours(base, f"/api/whois/{domain}")
    try:
        ref = fetch(f"https://rdap.org/domain/{urllib.parse.quote(domain)}")
    except Unavailable:
        return None, f"{domain} reference unavailable"
    created, expires, registrar = rdap_facts(ref)
    equal = (doc.get("created") == created and doc.get("expires") == expires
             and same_name(doc.get("registrar"), registrar))
    text = (f"{domain} created {doc.get('created')}|{created} expires "
            f"{doc.get('expires')}|{expires} registrar '{doc.get('registrar')}'|'{registrar}'")
    return equal, text


def check_whois(base):
    states = [whois_line(base, d) for d in WHOIS_EQUAL]
    differs = [text for state, text in states if state is False]
    down = [text for state, text in states if state is None]
    equal = sum(1 for state, _ in states if state)
    line = f"{equal}/{len(states) - len(down)} equal to rdap.org"
    line += "".join(f"; {t}" for t in differs + down)
    results = [report("WHOIS equals rdap.org", not differs, line)]
    for domain in WHOIS_PRESENT:
        doc = ours(base, f"/api/whois/{domain}")
        found = bool(doc.get("created") or doc.get("expires") or doc.get("registrar"))
        results.append(report(f"WHOIS record for {domain}", found,
                              f"created {doc.get('created')} expires {doc.get('expires')}"
                              + ("" if doc else " (no answer)")))
    return all(results)


def check_mac(base):
    equal, compared, notes = 0, 0, []
    for mac in MACS:
        vendor = ours(base, f"/api/mac/{mac}").get("vendor")
        try:
            ref = fetch(f"https://api.macvendors.com/{mac}", raw=True, spacing=MAC_SPACING_S)
        except Unavailable:
            notes.append(f"{mac} reference unavailable")
            continue
        compared += 1
        if same_name(vendor, ref):
            equal += 1
        else:
            notes.append(f"{mac} '{vendor}'|'{ref.strip()}'")
    line = f"{equal}/{compared}" + "".join(f"; {n}" for n in notes)
    return report("MAC vendor equals api.macvendors.com", equal == compared, line)


def is_private(text):
    try:
        return not ipaddress.ip_address(text).is_global
    except ValueError:
        return False


def check_mtr(base):
    doc = ours(base, f"/api/mtr/{MTR_TARGET}")
    route = doc.get("route")
    if not isinstance(route, list):
        return report(f"traceroute to {MTR_TARGET} has no private hop", False,
                      f"no route in the answer: {str(doc.get('error') or doc)[:80]}")
    private = [f"#{h.get('n')} {h.get('ip')}" for h in route if is_private(h.get("ip") or "")]
    line = f"{len(route)} hops" + (f"; private: {' '.join(private)}" if private else "")
    return report(f"traceroute to {MTR_TARGET} has no private hop", not private, line)


def main(argv):
    if len(argv) != 2 or not argv[1].startswith(("http://", "https://")):
        print("usage: records.py <base-url>", file=sys.stderr)
        return 2
    base = argv[1].rstrip("/")
    results = [check_dns(base), check_whois(base), check_mac(base), check_mtr(base)]
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
