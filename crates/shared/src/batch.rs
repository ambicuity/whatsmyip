// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bulk lookup: batch parsing and CSV/JSON export of the result rows.

use serde::Serialize;

/// Most addresses one batch may hold (the API's limit).
pub const MAX_BATCH: usize = 50;

/// Entries split on whitespace, commas and semicolons; blanks dropped; first 50 kept.
pub fn parse(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|s| !s.is_empty())
        .take(MAX_BATCH)
        .map(str::to_string)
        .collect()
}

/// One result row as shown; unknown parts read "not available".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BulkRow {
    pub ip: String,
    pub cc: String,
    pub loc: String,
    pub asn: String,
    pub isp: String,
    pub subnet: String,
    pub lat: String,
    pub ok: bool,
}

/// RFC 4180 cell; a leading `= + - @` is neutralised so spreadsheets do not run it.
fn cell(s: &str) -> String {
    let guarded = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

pub fn csv(rows: &[BulkRow]) -> String {
    let header = "ip,country,location,asn,isp,subnet,latency".to_string();
    let body = rows.iter().map(|r| {
        [&r.ip, &r.cc, &r.loc, &r.asn, &r.isp, &r.subnet, &r.lat]
            .map(|c| cell(c))
            .join(",")
    });
    std::iter::once(header)
        .chain(body)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

pub fn json(rows: &[BulkRow]) -> String {
    serde_json::to_string_pretty(rows).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(isp: &str) -> BulkRow {
        BulkRow {
            ip: "1.1.1.1".into(),
            cc: "AU".into(),
            loc: "Sydney".into(),
            asn: "AS13335".into(),
            isp: isp.into(),
            subnet: "1.1.1.0/24".into(),
            lat: "not available".into(),
            ok: true,
        }
    }

    #[test]
    fn batch_parse_splits_and_caps() {
        assert_eq!(
            parse("1.1.1.1, 8.8.8.8;9.9.9.9\n\n"),
            ["1.1.1.1", "8.8.8.8", "9.9.9.9"]
        );
        assert_eq!(parse(&vec!["1.1.1.1"; 51].join("\n")).len(), MAX_BATCH);
        assert!(parse("  \n ,; ").is_empty());
    }

    #[test]
    fn csv_quotes_and_guards() {
        let text = csv(&[row("Foo, \"Inc\""), row("=cmd")]);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "ip,country,location,asn,isp,subnet,latency");
        assert_eq!(
            lines[1],
            "1.1.1.1,AU,Sydney,AS13335,\"Foo, \"\"Inc\"\"\",1.1.1.0/24,not available"
        );
        assert!(lines[2].contains(",\x27=cmd,"), "{}", lines[2]);
    }

    #[test]
    fn json_lists_rows() {
        let v: serde_json::Value = serde_json::from_str(&json(&[row("X")])).unwrap();
        assert_eq!(v[0]["isp"], "X");
        assert_eq!(v[0]["ok"], true);
    }
}
