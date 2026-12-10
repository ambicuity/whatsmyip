// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Diagnostic Report: completed results bundled as JSON, with IP tails masked on request.

use serde::Serialize;
use serde::ser::SerializeMap;
use serde_json::Value;
use std::net::IpAddr;

/// The design's report sections, in its order.
pub const SECTIONS: [&str; 13] = [
    "IP Infos",
    "Network Connectivity",
    "WebRTC Leak Test",
    "DNS Leak Test",
    "Speed Test",
    "Global Latency Test",
    "MTR Test",
    "Rule Test",
    "Browser Information",
    "Ad & Tracker Blocking Test",
    "Invisibility Test",
    "In-depth DNS Leak Test",
    "In-depth Persona Check",
];

pub const TOOL: &str = "whatsmyip.riteshrana.engineer";

/// `203.0.113.xxx`; `2606:4700:xxxx::xxxx`; anything else unchanged.
pub fn mask_ip(text: &str) -> String {
    match text.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            let [a, b, c, _] = v4.octets();
            format!("{a}.{b}.{c}.xxx")
        }
        Ok(IpAddr::V6(v6)) => {
            let seg = v6.segments();
            format!("{:x}:{:x}:xxxx::xxxx", seg[0], seg[1])
        }
        Err(_) => text.to_string(),
    }
}

/// One run of address characters: an address, an IPv4 address with a port, or left alone.
fn mask_token(run: &str) -> String {
    if run.parse::<IpAddr>().is_ok() {
        return mask_ip(run);
    }
    match run.rsplit_once(':') {
        Some((host, port)) if host.parse::<std::net::Ipv4Addr>().is_ok() => {
            format!("{}:{port}", mask_ip(host))
        }
        _ => run.to_string(),
    }
}

fn is_addr_char(c: char) -> bool {
    c.is_ascii_hexdigit() || c == ':' || c == '.'
}

/// `text` with every address in it masked.
fn mask_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        if is_addr_char(c) {
            run.push(c);
            continue;
        }
        out.push_str(&mask_token(&run));
        run.clear();
        out.push(c);
    }
    out.push_str(&mask_token(&run));
    out
}

/// `v` with every IP address inside any string masked.
pub fn mask_json(v: Value) -> Value {
    match v {
        Value::String(s) => Value::String(mask_text(&s)),
        Value::Array(items) => Value::Array(items.into_iter().map(mask_json).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, mask_json(v))).collect())
        }
        other => other,
    }
}

/// Sections as a JSON object that keeps the order given.
struct Results(Vec<(String, Value)>);

impl Serialize for Results {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        let mut map = ser.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
struct Report<'a> {
    generated: &'a str,
    tool: &'a str,
    expires_after: &'a str,
    results: Results,
}

/// The report JSON, pretty-printed, sections in the order given.
pub fn build(sections: Vec<(String, Value)>, mask: bool, expire: &str, generated: &str) -> String {
    let results = sections
        .into_iter()
        .map(|(k, v)| (k, if mask { mask_json(v) } else { v }))
        .collect();
    let report = Report {
        generated,
        tool: TOOL,
        expires_after: expire,
        results: Results(results),
    };
    serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
}

/// Deepest nesting of arrays and objects inside one report section.
pub const MAX_DEPTH: usize = 8;
/// Longest string a shared report may hold (a user agent fits; a page of text does not).
pub const MAX_TEXT: usize = 1024;
/// Longest `generated` or `expires_after` value.
const MAX_STAMP: usize = 40;

/// Ok only for a report shaped like `build`'s: this tool, known sections, bounded
/// nesting and text. Keeps share links from hosting arbitrary content on our domain.
pub fn check_shareable(v: &Value) -> Result<(), &'static str> {
    let top = v.as_object().ok_or("The report must be a JSON object")?;
    let allowed = ["generated", "tool", "expires_after", "results"];
    if top.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("The report has a field the site never sends");
    }
    if top.get("tool").and_then(Value::as_str) != Some(TOOL) {
        return Err("The report is not from this site");
    }
    for stamp in ["generated", "expires_after"] {
        match top.get(stamp) {
            None => {}
            Some(Value::String(t)) if t.chars().count() <= MAX_STAMP => {}
            Some(_) => return Err("The report's dates are not valid"),
        }
    }
    let results = top
        .get("results")
        .and_then(Value::as_object)
        .filter(|r| !r.is_empty())
        .ok_or("The report has no results")?;
    if results.keys().any(|k| !SECTIONS.contains(&k.as_str())) {
        return Err("The report has a section the site does not make");
    }
    if !results.values().all(|r| bounded(r, MAX_DEPTH)) {
        return Err("The report nests too deep or holds too much text");
    }
    Ok(())
}

/// True when `v` nests at most `levels` arrays/objects and every string is short.
fn bounded(v: &Value, levels: usize) -> bool {
    match v {
        Value::String(t) => t.chars().count() <= MAX_TEXT,
        Value::Array(items) => levels > 0 && items.iter().all(|i| bounded(i, levels - 1)),
        Value::Object(map) => {
            levels > 0
                && map
                    .iter()
                    .all(|(k, i)| k.chars().count() <= MAX_TEXT && bounded(i, levels - 1))
        }
        _ => true,
    }
}

/// Share-link lifetimes: the report panel's options, in seconds (30 days at most).
pub const TTLS: [(&str, u32); 5] = [
    ("15 mins", 900),
    ("1 hour", 3_600),
    ("1 day", 86_400),
    ("7 days", 604_800),
    ("30 days", 2_592_000),
];

/// Length of a share-link id.
pub const ID_LEN: usize = 10;

/// The link a visitor shares: `https://{TOOL}/r/{id}`.
pub fn share_url(id: &str) -> String {
    format!("https://{TOOL}/r/{id}")
}

pub fn ttl_of(label: &str) -> Option<u32> {
    TTLS.iter().find(|(l, _)| *l == label).map(|(_, s)| *s)
}

pub fn allowed_ttl(secs: u32) -> bool {
    TTLS.iter().any(|(_, s)| *s == secs)
}

/// A share-link id: exactly `ID_LEN` ASCII letters and digits.
pub fn parse_id(s: &str) -> Option<String> {
    (s.len() == ID_LEN && s.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn share_ttls_follow_the_panel_options() {
        let labels: Vec<&str> = TTLS.iter().map(|t| t.0).collect();
        assert_eq!(labels, ["15 mins", "1 hour", "1 day", "7 days", "30 days"]);
        assert_eq!(ttl_of("1 day"), Some(86_400));
        assert_eq!(ttl_of("30 days"), Some(30 * 86_400));
        assert_eq!(ttl_of("2 days"), None);
        assert!(allowed_ttl(900) && allowed_ttl(2_592_000) && !allowed_ttl(901));
    }

    #[test]
    fn share_urls_use_the_short_path() {
        assert_eq!(
            share_url("aZ09bY18cX"),
            "https://whatsmyip.riteshrana.engineer/r/aZ09bY18cX"
        );
    }

    #[test]
    fn share_ids_are_ten_alphanumerics() {
        assert_eq!(parse_id("aZ09bY18cX"), Some("aZ09bY18cX".to_string()));
        for bad in ["", "short", "aZ09bY18cX1", "aZ09bY18c-", "../etc/pas"] {
            assert_eq!(parse_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn mask_ip_forms() {
        assert_eq!(mask_ip("203.0.113.142"), "203.0.113.xxx");
        assert_eq!(mask_ip("2606:4700:4700::1111"), "2606:4700:xxxx::xxxx");
        assert_eq!(mask_ip("AS13335"), "AS13335");
    }

    #[test]
    fn report_masks_nested_ips() {
        let v = json!({
            "ipv4": "81.2.69.142",
            "list": ["172.68.22.14 (Cloudflare)", {"deep": "via 2001:db8:abcd:12::1 and 10.0.0.1:443"}],
            "asn": "AS13335 (Cloudflare)",
            "n": 4
        });
        let text = mask_json(v).to_string();
        for leaked in [
            "81.2.69.142",
            "172.68.22.14",
            "2001:db8:abcd:12::1",
            "10.0.0.1",
        ] {
            assert!(!text.contains(leaked), "{leaked} in {text}");
        }
        for kept in [
            "81.2.69.xxx",
            "172.68.22.xxx (Cloudflare)",
            "2001:db8:xxxx::xxxx",
            "AS13335 (Cloudflare)",
            "10.0.0.xxx",
        ] {
            assert!(text.contains(kept), "{kept} missing in {text}");
        }
    }

    #[test]
    fn report_shape_keys() {
        let text = build(
            vec![
                ("IP Infos".into(), json!({"ipv4": "81.2.69.142"})),
                ("Browser Information".into(), json!({"os": "macOS"})),
            ],
            true,
            "15 mins",
            "2026-12-08T10:14Z",
        );
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["tool"], TOOL);
        assert_eq!(v["expires_after"], "15 mins");
        assert_eq!(v["generated"], "2026-12-08T10:14Z");
        assert_eq!(v["results"]["IP Infos"]["ipv4"], "81.2.69.xxx");
        let order: Vec<usize> = [
            "\"generated\"",
            "\"tool\"",
            "\"expires_after\"",
            "\"results\"",
            "IP Infos",
            "Browser Information",
        ]
        .iter()
        .map(|k| text.find(k).unwrap())
        .collect();
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{text}");
        let plain = build(
            vec![("IP Infos".into(), json!({"ipv4": "81.2.69.142"}))],
            false,
            "1 hour",
            "x",
        );
        assert!(plain.contains("81.2.69.142"));
    }

    fn shareable() -> Value {
        serde_json::from_str(&build(
            vec![
                (
                    "IP Infos".into(),
                    json!({"ipv4": "81.2.69.142", "hops": [{"n": 1}]}),
                ),
                ("Speed Test".into(), json!({"down_mbps": 512.4})),
            ],
            true,
            "1 hour",
            "2026-12-10T10:14Z",
        ))
        .unwrap()
    }

    #[test]
    fn built_report_is_shareable() {
        assert_eq!(check_shareable(&shareable()), Ok(()));
    }

    #[test]
    fn other_json_is_not_shareable() {
        let with = |f: &dyn Fn(&mut Value)| {
            let mut v = shareable();
            f(&mut v);
            v
        };
        let cases = [
            ("not an object", json!("hi")),
            ("other tool", with(&|v| v["tool"] = json!("evil.example"))),
            ("extra key", with(&|v| v["note"] = json!("click here"))),
            ("no results", with(&|v| v["results"] = json!({}))),
            (
                "unknown section",
                with(&|v| v["results"]["Free Prize"] = json!({})),
            ),
            (
                "long text",
                with(&|v| v["results"]["IP Infos"]["isp"] = json!("x".repeat(MAX_TEXT + 1))),
            ),
            (
                "long generated",
                with(&|v| v["generated"] = json!("x".repeat(41))),
            ),
            (
                "too deep",
                with(&|v| {
                    let mut deep = json!(1);
                    for _ in 0..=MAX_DEPTH {
                        deep = json!([deep]);
                    }
                    v["results"]["Speed Test"] = deep;
                }),
            ),
        ];
        for (why, v) in cases {
            assert!(check_shareable(&v).is_err(), "{why}");
        }
    }
}
