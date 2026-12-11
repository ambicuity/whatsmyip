// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Snapshot History: what one visit measured, stored in `localStorage` in the design's JSON
//! shape, and the line-by-line comparison of two snapshots.

use crate::api::IpInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::IpAddr;

/// Storage key, as in the design.
pub const KEY: &str = "wmi-snapshots-v1";
/// Most snapshots kept; the oldest unpinned ones go first.
pub const MAX: usize = 50;
const NA: &str = "not available";

/// `(source, [(field, value)])`, e.g. `("whatsmyip IPv4", [("IP", "…")])`.
pub type Group = (String, Vec<(String, String)>);

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SnapData {
    #[serde(default)]
    pub ip: Vec<Group>,
    #[serde(default)]
    pub conn: Vec<Group>,
    #[serde(default)]
    pub webrtc: Vec<Group>,
    #[serde(default)]
    pub dns: Vec<Group>,
    #[serde(default)]
    pub speed: Option<Vec<(String, String)>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    /// First and last time this data was seen, in ms since the epoch.
    pub ts: f64,
    pub ts2: f64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pinned: bool,
    pub data: SnapData,
}

/// One compared field.
#[derive(Debug, Clone, PartialEq)]
pub struct RowDiff {
    pub k: String,
    pub v: String,
    /// The base snapshot's value when it differs.
    pub old: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupDiff {
    pub src: String,
    pub rows: Vec<RowDiff>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionDiff {
    pub key: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub groups: Vec<GroupDiff>,
    pub changes: usize,
    /// The section has no data in this snapshot.
    pub not_run: bool,
}

/// The design's sections: key, title, icon.
pub const SECTIONS: [(&str, &str, &str); 5] = [
    ("ip", "IP Infos", "i-pin"),
    ("conn", "Network Connectivity", "i-radio"),
    ("webrtc", "WebRTC Leak Test", "i-monitor"),
    ("dns", "DNS Leak Test", "icon-globe"),
    ("speed", "Speed Test", "icon-speed"),
];

/// Stored snapshots; anything unreadable gives an empty list, bad entries are dropped.
pub fn from_json(text: &str) -> Vec<Snapshot> {
    let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(text) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}

pub fn to_json(list: &[Snapshot]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_string())
}

/// The IP section for `info`.
pub fn ip_group(info: &IpInfo) -> Vec<Group> {
    let family = match info.ip.parse::<IpAddr>() {
        Ok(IpAddr::V6(_)) => "whatsmyip IPv6",
        _ => "whatsmyip IPv4",
    };
    let or_na = |v: Option<String>| v.unwrap_or_else(|| NA.to_string());
    let rows = [
        ("IP", Some(info.ip.clone())),
        ("Country", info.country.clone()),
        (
            "Region",
            info.region
                .clone()
                .map(|r| crate::format::mark_if_approximate(r, info)),
        ),
        ("City", crate::format::city_label(info)),
        ("Time zone", info.timezone.clone()),
        ("ASN", info.asn_number.map(|n| format!("AS{n}"))),
        ("ISP", info.org.clone()),
    ];
    let rows = rows
        .into_iter()
        .map(|(k, v)| (k.to_string(), or_na(v)))
        .collect();
    vec![(family.to_string(), rows)]
}

/// Adds `data` seen at `now`. Unless `force`, a newest snapshot with the same data only has
/// its range extended. Returns the new list (trimmed) and the id that holds `data`.
pub fn record(list: &[Snapshot], data: SnapData, now: f64, force: bool) -> (Vec<Snapshot>, String) {
    if let Some(first) = list.first()
        && !force
        && first.data == data
    {
        let extended = Snapshot {
            ts2: now.max(first.ts2),
            ..first.clone()
        };
        let id = extended.id.clone();
        let rest = list.iter().skip(1).cloned();
        return (std::iter::once(extended).chain(rest).collect(), id);
    }
    let id = unique_id(list, now);
    let snap = Snapshot {
        id: id.clone(),
        ts: now,
        ts2: now,
        name: String::new(),
        pinned: false,
        data,
    };
    let all = std::iter::once(snap).chain(list.iter().cloned()).collect();
    (trim(all), id)
}

/// Later results of a visit whose snapshot is `id`. A snapshot made during this visit
/// (`ts >= since`) takes the new data. An older one (extended because nothing had changed
/// yet) only has its range extended while the data still matches; once it differs, a new
/// snapshot is recorded, so an earlier record is never rewritten. A deleted `id` is left alone.
pub fn update_visit(
    list: &[Snapshot],
    id: &str,
    data: SnapData,
    now: f64,
    since: f64,
) -> (Vec<Snapshot>, String) {
    let Some(target) = list.iter().find(|s| s.id == id) else {
        return (list.to_vec(), id.to_string());
    };
    let own = target.ts >= since;
    if !own && target.data != data {
        return record(list, data, now, true);
    }
    let updated = list
        .iter()
        .map(|s| match s.id == id {
            true => Snapshot {
                ts2: now.max(s.ts2),
                data: if own { data.clone() } else { s.data.clone() },
                ..s.clone()
            },
            false => s.clone(),
        })
        .collect();
    (updated, id.to_string())
}

fn unique_id(list: &[Snapshot], now: f64) -> String {
    let base = format!("s{}", now.max(0.0) as u64);
    (0..)
        .map(|n| {
            if n == 0 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|id| !list.iter().any(|s| &s.id == id))
        .unwrap_or(base)
}

/// At most `MAX` snapshots, dropping the oldest unpinned first.
pub fn trim(list: Vec<Snapshot>) -> Vec<Snapshot> {
    let excess = list.len().saturating_sub(MAX);
    // Indices of the oldest unpinned snapshots to drop (the list is newest first).
    let drop: Vec<usize> = (0..list.len())
        .rev()
        .filter(|&i| !list[i].pinned)
        .take(excess)
        .collect();
    list.into_iter()
        .enumerate()
        .filter(|(i, _)| !drop.contains(i))
        .map(|(_, s)| s)
        .collect()
}

/// Every field as `section|source|field` → value.
pub fn flat(d: &SnapData) -> BTreeMap<String, String> {
    SECTIONS
        .iter()
        .flat_map(|(key, _, _)| {
            section(d, key).into_iter().flat_map(move |(src, rows)| {
                rows.into_iter()
                    .map(move |(f, v)| (format!("{key}|{src}|{f}"), v))
            })
        })
        .collect()
}

/// A section's groups; the speed rows form one group named "Speed test", as in the design.
fn section(d: &SnapData, key: &str) -> Vec<Group> {
    match key {
        "ip" => d.ip.clone(),
        "conn" => d.conn.clone(),
        "webrtc" => d.webrtc.clone(),
        "dns" => d.dns.clone(),
        _ => d
            .speed
            .clone()
            .map(|rows| vec![("Speed test".to_string(), rows)])
            .unwrap_or_default(),
    }
}

/// `cur` compared with `base`, section by section; `only_changes` keeps changed rows only.
pub fn diff(cur: &SnapData, base: Option<&SnapData>, only_changes: bool) -> Vec<SectionDiff> {
    let fb = base.map(flat);
    SECTIONS
        .iter()
        .map(|&(key, title, icon)| {
            let raw = section(cur, key);
            let not_run = raw.is_empty();
            let groups: Vec<GroupDiff> = raw
                .into_iter()
                .map(|(src, rows)| {
                    let rows = rows
                        .into_iter()
                        .map(|(k, v)| {
                            let before =
                                fb.as_ref().and_then(|m| m.get(&format!("{key}|{src}|{k}")));
                            let old = before.filter(|o| **o != v).cloned();
                            RowDiff { k, v, old }
                        })
                        .collect();
                    GroupDiff { src, rows }
                })
                .collect();
            section_diff(key, title, icon, groups, not_run, only_changes)
        })
        .collect()
}

fn section_diff(
    key: &'static str,
    title: &'static str,
    icon: &'static str,
    groups: Vec<GroupDiff>,
    not_run: bool,
    only_changes: bool,
) -> SectionDiff {
    let changes = groups
        .iter()
        .flat_map(|g| &g.rows)
        .filter(|r| r.old.is_some())
        .count();
    let groups = groups
        .into_iter()
        .map(|g| GroupDiff {
            src: g.src,
            rows: g
                .rows
                .into_iter()
                .filter(|r| !only_changes || r.old.is_some())
                .collect(),
        })
        .filter(|g| !g.rows.is_empty())
        .collect();
    SectionDiff {
        key,
        title,
        icon,
        groups,
        changes,
        not_run,
    }
}

/// The design's summary line; `base` is the formatted time of the base snapshot.
pub fn summary(base: Option<&str>, changed: usize) -> String {
    match (base, changed) {
        (None, _) => "This is the oldest snapshot; nothing to compare with.".to_string(),
        (Some(b), 0) => format!("No differences from {b}."),
        (Some(b), 1) => format!("1 field changed since {b}."),
        (Some(b), n) => format!("{n} fields changed since {b}."),
    }
}

/// The IP and country recorded in a snapshot's first IP group.
pub fn ip_of(s: &Snapshot) -> Option<&str> {
    field_of(s, "IP")
}

pub fn country_of(s: &Snapshot) -> Option<&str> {
    field_of(s, "Country")
}

fn field_of<'a>(s: &'a Snapshot, k: &str) -> Option<&'a str> {
    let (_, rows) = s.data.ip.first()?;
    rows.iter().find(|(f, _)| f == k).map(|(_, v)| v.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(ip: &str) -> IpInfo {
        IpInfo {
            country: Some("United Kingdom".into()),
            city: Some("London".into()),
            asn_number: Some(64512),
            org: Some("Example Net".into()),
            timezone: Some("Europe/London".into()),
            ..IpInfo::new(ip.into())
        }
    }

    fn data(ip: &str) -> SnapData {
        SnapData {
            ip: ip_group(&info(ip)),
            ..SnapData::default()
        }
    }

    fn snap(id: &str, ts: f64, pinned: bool) -> Snapshot {
        Snapshot {
            id: id.into(),
            ts,
            ts2: ts,
            name: String::new(),
            pinned,
            data: data("81.2.69.142"),
        }
    }

    #[test]
    fn ip_group_rows_and_family() {
        let g = ip_group(&info("81.2.69.142"));
        assert_eq!(g[0].0, "whatsmyip IPv4");
        let keys: Vec<&str> = g[0].1.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            ["IP", "Country", "Region", "City", "Time zone", "ASN", "ISP"]
        );
        let get = |k: &str| g[0].1.iter().find(|(f, _)| f == k).unwrap().1.clone();
        assert_eq!(
            (get("ASN"), get("ISP"), get("Region")),
            ("AS64512".into(), "Example Net".into(), NA.into())
        );
        assert_eq!(ip_group(&info("2001:db8::1"))[0].0, "whatsmyip IPv6");
    }

    #[test]
    fn snapshot_bad_json_is_empty() {
        assert!(from_json("").is_empty());
        assert!(from_json("{not json").is_empty());
        assert!(from_json("{\"a\":1}").is_empty());
        let good = to_json(&[snap("s1", 1.0, false)]);
        let mixed = format!("[{}, {{\"id\":5}}]", &good[1..good.len() - 1]);
        assert_eq!(from_json(&mixed).len(), 1);
    }

    #[test]
    fn snapshot_reads_design_shape() {
        let text = r#"[{"id":"s1","ts":1,"ts2":2,"name":"","pinned":false,"data":{"ip":[["whatsmyip IPv4",[["IP","81.2.69.142"]]]],"conn":[],"webrtc":[],"dns":[],"speed":null}}]"#;
        let l = from_json(text);
        assert_eq!(ip_of(&l[0]), Some("81.2.69.142"));
    }

    #[test]
    fn snapshot_same_data_extends_range() {
        let (l, id) = record(&[], data("81.2.69.142"), 1000.0, false);
        let (l, id2) = record(&l, data("81.2.69.142"), 5000.0, false);
        assert_eq!(l.len(), 1);
        assert_eq!(id, id2);
        assert_eq!((l[0].ts, l[0].ts2), (1000.0, 5000.0));
        let (l, id3) = record(&l, data("81.2.69.143"), 6000.0, false);
        assert_eq!(l.len(), 2);
        assert_ne!(id3, id);
        assert_eq!(ip_of(&l[0]), Some("81.2.69.143"));
    }

    #[test]
    fn visit_update_keeps_an_older_snapshot_when_data_changes() {
        // Yesterday's snapshot, pinned and named; today's visit extended it (same data).
        let (l, _) = record(&[], data("81.2.69.142"), 1000.0, false);
        let l = vec![Snapshot {
            pinned: true,
            name: "Home baseline".into(),
            ..l[0].clone()
        }];
        let (l, id) = record(&l, data("81.2.69.142"), 90_000.0, false);
        // A later result in today's visit changes the data.
        let (l, id2) = update_visit(&l, &id, data("81.2.69.143"), 91_000.0, 90_000.0);
        assert_eq!(l.len(), 2);
        assert_ne!(id2, id);
        assert_eq!(ip_of(&l[0]), Some("81.2.69.143"));
        let old = l.iter().find(|s| s.id == id).unwrap();
        assert_eq!(ip_of(old), Some("81.2.69.142"));
        assert_eq!((old.name.as_str(), old.pinned), ("Home baseline", true));
    }

    #[test]
    fn visit_update_extends_an_older_snapshot_while_data_matches() {
        let (l, id) = record(&[], data("81.2.69.142"), 1000.0, false);
        let (l, id2) = update_visit(&l, &id, data("81.2.69.142"), 91_000.0, 90_000.0);
        assert_eq!((l.len(), id2.as_str()), (1, id.as_str()));
        assert_eq!(l[0].ts2, 91_000.0);
    }

    #[test]
    fn visit_update_rewrites_its_own_snapshot() {
        let (l, id) = record(&[], data("81.2.69.142"), 90_000.0, false);
        let (l, id2) = update_visit(&l, &id, data("81.2.69.143"), 91_000.0, 90_000.0);
        assert_eq!((l.len(), id2.as_str()), (1, id.as_str()));
        assert_eq!(ip_of(&l[0]), Some("81.2.69.143"));
        assert_eq!((l[0].ts, l[0].ts2), (90_000.0, 91_000.0));
    }

    #[test]
    fn visit_update_ignores_a_deleted_snapshot() {
        let (l, _) = record(&[], data("81.2.69.142"), 1000.0, false);
        let (l2, id) = update_visit(&l, "gone", data("81.2.69.143"), 91_000.0, 90_000.0);
        assert_eq!((l2, id.as_str()), (l, "gone"));
    }

    #[test]
    fn snapshot_force_prepends() {
        let (l, a) = record(&[], data("81.2.69.142"), 1000.0, false);
        let (l, b) = record(&l, data("81.2.69.142"), 1000.0, true);
        assert_eq!(l.len(), 2);
        assert_ne!(a, b, "ids stay unique within one millisecond");
    }

    #[test]
    fn snapshot_trim_keeps_pinned() {
        let mut list: Vec<Snapshot> = (0..MAX + 3)
            .map(|i| snap(&format!("s{i}"), (1000 - i) as f64, false))
            .collect();
        list[MAX + 2].pinned = true;
        let t = trim(list);
        assert_eq!(t.len(), MAX);
        assert!(t.iter().any(|s| s.id == format!("s{}", MAX + 2)));
        assert!(!t.iter().any(|s| s.id == format!("s{}", MAX + 1)));
    }

    #[test]
    fn snapshot_diff_counts_changes() {
        let a = data("81.2.69.142");
        let b = data("81.2.69.143");
        let d = diff(&a, Some(&b), false);
        assert_eq!(d.len(), 5);
        assert_eq!(d[0].title, "IP Infos");
        assert_eq!(d[0].changes, 1);
        let ip = &d[0].groups[0].rows[0];
        assert_eq!(
            (ip.v.as_str(), ip.old.as_deref()),
            ("81.2.69.142", Some("81.2.69.143"))
        );
        assert!(d[4].not_run && d[1].not_run);
        let only = diff(&a, Some(&b), true);
        assert_eq!(only[0].groups[0].rows.len(), 1);
        assert_eq!(diff(&a, None, false)[0].changes, 0);
        assert_eq!(
            flat(&a).get("ip|whatsmyip IPv4|IP").map(String::as_str),
            Some("81.2.69.142")
        );
    }

    #[test]
    fn summaries() {
        assert_eq!(
            summary(None, 0),
            "This is the oldest snapshot; nothing to compare with."
        );
        assert_eq!(
            summary(Some("Dec 8, 2026, 9:00 AM"), 0),
            "No differences from Dec 8, 2026, 9:00 AM."
        );
        assert_eq!(summary(Some("X"), 1), "1 field changed since X.");
        assert_eq!(summary(Some("X"), 3), "3 fields changed since X.");
    }
}
