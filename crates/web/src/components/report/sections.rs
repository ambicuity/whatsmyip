// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What each report section contains: only results this browser has. A section with no
//! result is left out and its chip reads "(not tested)".

use crate::pages::security::signals_now;
use crate::probe::navigator::{self, NavFacts};
use crate::visitor::{Load, ResultsCtx, VisitorCtx};
use leptos::prelude::*;
use serde_json::{Value, json};
use shared::api::IpInfo;
use shared::privacy::{self, Reading, SIGNALS};
use shared::trackers::{CATALOGUE, Outcome, tally};
use shared::{browser, labels};

fn ip_infos(i: &IpInfo) -> Value {
    let family = if labels::family(&i.ip) == "IPv6" {
        "ipv6"
    } else {
        "ipv4"
    };
    let mut v = json!({ family: i.ip });
    if let (Some(v6), Some(map)) = (&i.ipv6, v.as_object_mut()) {
        map.insert("ipv6".into(), json!(v6));
    }
    if let Some(map) = v.as_object_mut() {
        map.insert("asn".into(), json!(labels::asn_short(i)));
        map.insert("location".into(), json!(labels::place(i)));
        map.insert("isp".into(), json!(i.org));
    }
    v
}

fn browser_info(nav: &NavFacts) -> Value {
    let f = browser::facts(&nav.ua, &nav.platform);
    let g = navigator::geometry();
    json!({
        "os": f.os, "architecture": f.arch, "browser": f.browser,
        "languages": nav.languages, "user_agent": nav.ua,
        "screen": format!("{} × {}", g.sw, g.sh), "device_pixel_ratio": g.dpr,
    })
}

fn trackers(o: &[Outcome]) -> Value {
    let t = tally(o);
    let rows: serde_json::Map<String, Value> = CATALOGUE
        .iter()
        .zip(o)
        .map(|(c, o)| (c.name.to_string(), json!(o.label())))
        .collect();
    json!({ "blocked": t.blocked, "network": t.network, "protection_pct": t.percent, "results": rows })
}

fn reading_text(r: Reading) -> &'static str {
    match r {
        Reading::Hidden => "Hidden",
        Reading::Exposed => "Exposed",
        Reading::Unmeasured => "not tested",
    }
}

/// Invisibility and Persona, when enough signals were measured to score.
fn privacy_sections(
    visitor: VisitorCtx,
    results: ResultsCtx,
    nav: &NavFacts,
) -> Vec<(&'static str, Value)> {
    let s = signals_now(visitor, results, nav.timezone.as_deref(), nav.dnt_gpc);
    let Some(score) = privacy::score(&s) else {
        return Vec::new();
    };
    let signals: serde_json::Map<String, Value> = SIGNALS
        .iter()
        .map(|&g| (format!("{g:?}"), json!(reading_text(s.get(g)))))
        .collect();
    let (persona, class) = privacy::persona(score);
    vec![
        (
            "Invisibility Test",
            json!({ "score_pct": score, "verdict": privacy::stealth_badge(Some(score)).0, "signals": signals }),
        ),
        (
            "In-depth Persona Check",
            json!({ "persona": persona, "classification": class, "anonymity_score_pct": score, "signals_measured": s.measured() }),
        ),
    ]
}

fn result_sections(r: ResultsCtx) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    if let Some(s) = r.speed.get() {
        out.push((
            "Speed Test",
            json!({ "download_mbps": s.down_mbps, "upload_mbps": s.up_mbps, "ping_ms": s.ping_ms }),
        ));
    }
    if let Some(l) = r.leak.get() {
        out.push((
            "WebRTC Leak Test",
            json!({ "leak": l.webrtc_leak, "local_ip": l.local_ip }),
        ));
        if let Some(n) = l.dns_leaks {
            let resolvers = l
                .dns_servers
                .map(|(c, d)| json!({ "count": c, "summary": d }));
            out.push((
                "DNS Leak Test",
                json!({ "leaks": n, "resolvers": resolvers }),
            ));
        }
    }
    if let Some(edges) = r.latency.get() {
        let rows: Vec<Value> = edges
            .iter()
            .map(|e| json!({ "edge": e.code, "ms": e.ms }))
            .collect();
        out.push(("Global Latency Test", Value::Array(rows)));
    }
    if let Some(t) = r.trackers.get() {
        out.push(("Ad & Tracker Blocking Test", trackers(&t)));
    }
    out
}

/// Every section with a result, in the report's order.
pub fn available(
    visitor: Option<VisitorCtx>,
    results: Option<ResultsCtx>,
    nav: &NavFacts,
) -> Vec<(&'static str, Value)> {
    let mut found: Vec<(&'static str, Value)> = vec![("Browser Information", browser_info(nav))];
    if let Some(v) = visitor {
        let ready = v.info.with(|l| match l {
            Load::Ready(i) => Some(ip_infos(i)),
            _ => None,
        });
        found.extend(ready.map(|j| ("IP Infos", j)));
    }
    if let Some(r) = results {
        found.extend(result_sections(r));
        if let Some(v) = visitor {
            found.extend(privacy_sections(v, r, nav));
        }
    }
    shared::report::SECTIONS
        .iter()
        .filter_map(|name| found.iter().find(|(n, _)| n == name).cloned())
        .collect()
}
