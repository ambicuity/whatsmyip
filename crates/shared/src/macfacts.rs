// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Facts about a MAC address that need no registry: OUI, bits and range.

use crate::validate::parse_mac;

/// What the address itself says, before any registry lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacFacts {
    pub bytes: [u8; 6],
    /// `3C:D9:2B`.
    pub oui: String,
    /// `60:217:43`.
    pub oui_dec: String,
    /// Locally administered (randomised privacy address).
    pub local: bool,
    pub multicast: bool,
    pub range: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

impl MacFacts {
    /// `3C:D9:2B:1A:4F:02`.
    pub fn canonical(&self) -> String {
        hex(&self.bytes)
    }
}

/// A full address (12 hex digits) in any spelling the API accepts: colons, dashes,
/// Cisco dots or bare hex. A bare 3-byte OUI is refused here, unlike `parse_mac`.
pub fn facts(raw: &str) -> Option<MacFacts> {
    if raw.chars().filter(char::is_ascii_hexdigit).count() != 12 {
        return None;
    }
    let bytes = parse_mac(raw).ok()?;
    let oui = hex(&bytes[..3]);
    let oui_dec = bytes[..3]
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(":");
    Some(MacFacts {
        bytes,
        range: format!("{oui}:00:00:00 to {oui}:FF:FF:FF (~16.7M addresses)"),
        oui,
        oui_dec,
        local: bytes[0] & 0x02 != 0,
        multicast: bytes[0] & 0x01 != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_facts_spellings_agree() {
        let a = facts("3c-d9-2b-1a-4f-02").unwrap();
        for other in ["3cd9.2b1a.4f02", "3CD92B1A4F02", "3C:D9:2B:1A:4F:02"] {
            assert_eq!(facts(other).unwrap(), a, "{other}");
        }
        assert_eq!(a.canonical(), "3C:D9:2B:1A:4F:02");
        assert_eq!(
            (a.oui.as_str(), a.oui_dec.as_str()),
            ("3C:D9:2B", "60:217:43")
        );
        assert_eq!(
            a.range,
            "3C:D9:2B:00:00:00 to 3C:D9:2B:FF:FF:FF (~16.7M addresses)"
        );
        assert!(!a.local && !a.multicast);
    }

    #[test]
    fn mac_local_and_multicast_bits() {
        assert!(facts("02:00:00:00:00:01").unwrap().local);
        assert!(facts("01:00:5e:00:00:fb").unwrap().multicast);
    }

    #[test]
    fn mac_rejects_short() {
        assert!(facts("3C:D9:2B").is_none());
        assert!(facts("zz:zz:zz:zz:zz:zz").is_none());
    }
}
