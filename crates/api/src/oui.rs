// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! MAC vendor names from the IEEE MA-L registry (`oui.csv`:
//! `Registry,Assignment,Organization Name,Organization Address`).

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum OuiError {
    #[error("cannot read {0}: {1}")]
    Read(String, std::io::Error),
}

/// Prefix → (organisation name, organisation address).
pub struct OuiTable(HashMap<[u8; 3], (String, Option<String>)>);

/// Splits one CSV line into fields (RFC 4180 quotes, `""` for a quote).
fn fields(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            (other, _) => cur.push(other),
        }
    }
    out.push(cur);
    out
}

fn prefix(hex: &str) -> Option<[u8; 3]> {
    if hex.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

impl OuiTable {
    pub fn load(path: &Path) -> Result<OuiTable, OuiError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| OuiError::Read(path.display().to_string(), e))?;
        let table = text
            .lines()
            .skip(1)
            .filter_map(|line| {
                let f = fields(line);
                let (key, name) = (prefix(f.get(1)?.trim())?, f.get(2)?.trim());
                let address = f
                    .get(3)
                    .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
                    .filter(|a| !a.is_empty());
                (!name.is_empty()).then(|| (key, (name.to_string(), address)))
            })
            .collect();
        Ok(OuiTable(table))
    }

    pub fn empty() -> OuiTable {
        OuiTable(HashMap::new())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Vendor name and address for the MAC's prefix.
    pub fn vendor(&self, mac: [u8; 6]) -> Option<(&str, Option<&str>)> {
        self.0
            .get(&[mac[0], mac[1], mac[2]])
            .map(|(name, address)| (name.as_str(), address.as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields_handle_quotes() {
        assert_eq!(
            fields(r#"MA-L,388A21,"UAB ""T""",x"#),
            ["MA-L", "388A21", "UAB \"T\"", "x"]
        );
        assert_eq!(fields("a,,b"), ["a", "", "b"]);
        assert_eq!(prefix("00000C"), Some([0, 0, 0x0c]));
        assert_eq!(prefix("0000"), None);
        assert_eq!(prefix("GG000C"), None);
    }
}
