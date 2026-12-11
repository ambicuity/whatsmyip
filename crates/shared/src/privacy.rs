// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Privacy signals a browser really exposes, and the Security page's score, persona and
//! checklist computed from them (approved by Ritesh, 2026-12-08, in place of the design's
//! unmeasurable rows). Nothing here is estimated: an unmeasured signal stays unmeasured.

/// One signal, in radar order (clockwise from the top).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Webrtc,
    Timezone,
    DntGpc,
    Canvas,
    Audio,
    Trackers,
}

pub const SIGNALS: [Signal; 6] = [
    Signal::Webrtc,
    Signal::Timezone,
    Signal::DntGpc,
    Signal::Canvas,
    Signal::Audio,
    Signal::Trackers,
];

/// Fewest measured signals for a score.
pub const MIN_MEASURED: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reading {
    /// The browser hid or protected this.
    Hidden,
    /// The browser gave it away.
    Exposed,
    #[default]
    Unmeasured,
}

impl Reading {
    /// `Some(true)` hidden, `Some(false)` exposed, `None` unmeasured.
    pub fn passed(self) -> Option<bool> {
        match self {
            Self::Hidden => Some(true),
            Self::Exposed => Some(false),
            Self::Unmeasured => None,
        }
    }
}

/// Readings in `SIGNALS` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Signals(pub [Reading; 6]);

impl Signals {
    pub fn get(&self, s: Signal) -> Reading {
        let i = SIGNALS.iter().position(|x| *x == s).unwrap_or(0);
        self.0[i]
    }

    pub fn measured(&self) -> usize {
        self.0.iter().filter(|r| **r != Reading::Unmeasured).count()
    }

    pub fn hidden(&self) -> usize {
        self.0.iter().filter(|r| **r == Reading::Hidden).count()
    }
}

/// Signals hidden ÷ signals measured, in percent; `None` below `MIN_MEASURED`.
pub fn score(s: &Signals) -> Option<u8> {
    let measured = s.measured();
    if measured < MIN_MEASURED {
        return None;
    }
    let pct = (s.hidden() as f64 * 100.0 / measured as f64).round();
    Some(pct.clamp(0.0, 100.0) as u8)
}

/// Persona and footprint classification for a score.
pub fn persona(score: u8) -> (&'static str, &'static str) {
    match score {
        85.. => ("Privacy Guarded", "Ghost Node // Obfuscated"),
        60..=84 => ("Privacy Aware", "Shielded // Partially Masked"),
        30..=59 => ("Typical Browser", "Standard // Trackable"),
        _ => ("Open Book", "Exposed // Fully Fingerprintable"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Blue,
    Amber,
    Red,
    Neutral,
}

pub fn stealth_badge(score: Option<u8>) -> (&'static str, Tone) {
    match score {
        None => ("NOT MEASURED", Tone::Neutral),
        Some(80..) => ("STEALTH MODE ACTIVE", Tone::Blue),
        Some(50..=79) => ("PARTIALLY VISIBLE", Tone::Amber),
        Some(_) => ("FULLY VISIBLE", Tone::Red),
    }
}

pub fn footprint(score: u8) -> &'static str {
    match score {
        85.. => "Low",
        50..=84 => "Medium",
        _ => "High",
    }
}

/// Radar radius per axis, 0..1.
pub fn radar(s: &Signals) -> [f64; 6] {
    s.0.map(|r| match r {
        Reading::Hidden => 1.0,
        Reading::Exposed => 0.25,
        Reading::Unmeasured => 0.0,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Pass,
    Fail,
    NotTested,
}

/// What each checklist item is decided by; `None` until its test has run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChecklistInputs {
    pub encrypted_dns: Option<bool>,
    pub webrtc_shielded: Option<bool>,
    pub blocklist_clean: Option<bool>,
    pub dnt_gpc: Option<bool>,
    pub tz_consistent: Option<bool>,
    pub trackers_blocked: Option<bool>,
    pub fingerprint_randomized: Option<bool>,
    pub https: Option<bool>,
}

fn check(v: Option<bool>) -> Check {
    match v {
        Some(true) => Check::Pass,
        Some(false) => Check::Fail,
        None => Check::NotTested,
    }
}

/// The eight checklist items in the design's order (two relabelled, see UI-UX.md).
pub fn checklist(i: &ChecklistInputs) -> Vec<(&'static str, Check)> {
    [
        ("Encrypted DNS (DoH/DoT) Enabled", i.encrypted_dns),
        ("WebRTC Private IP Shielding Active", i.webrtc_shielded),
        ("Zero Blocklist Triggers (100% Clean)", i.blocklist_clean),
        ("Do Not Track / GPC Signal Sent", i.dnt_gpc),
        ("Time Zone Matches IP Location", i.tz_consistent),
        ("Ad & Tracker Blocker Active", i.trackers_blocked),
        (
            "Canvas & Audio Fingerprint Randomization",
            i.fingerprint_randomized,
        ),
        ("Secure Connection (HTTPS)", i.https),
    ]
    .into_iter()
    .map(|(label, v)| (label, check(v)))
    .collect()
}

pub fn checklist_percent(items: &[(&str, Check)]) -> Option<u8> {
    let tested = items.iter().filter(|(_, c)| *c != Check::NotTested).count();
    let passed = items.iter().filter(|(_, c)| *c == Check::Pass).count();
    (tested > 0).then(|| (passed as f64 * 100.0 / tested as f64).round() as u8)
}

/// The three network types the API can tell apart (spec D6). We do not claim to detect
/// VPNs: a hosting network's ASN is a fact, a VPN is not.
pub const NETWORK_TYPES: [&str; 3] = [
    "Not a known hosting network",
    "Hosting or VPN network",
    "Tor exit",
];

/// Below this age (hours) the Tor exit list is current enough to say an address is not one.
/// It is downloaded hourly, so an older list means downloads have been failing.
pub const TOR_LIST_FRESH_H: u64 = 24;

/// The network type for the API's privacy flags; `None` ("not available") when the ASN was
/// unknown, or when only a fresh exit list could tell, and there is none.
pub fn network_type(p: Option<&crate::api::Privacy>) -> Option<&'static str> {
    let [other, hosting, tor] = NETWORK_TYPES;
    let p = p?;
    let fresh = p.tor_list_age_h.is_some_and(|h| h < TOR_LIST_FRESH_H);
    if fresh && p.tor {
        Some(tor)
    } else if p.hosting {
        Some(hosting)
    } else {
        fresh.then_some(other)
    }
}

/// Canvas and audio together: pass when both are hidden, fail when either is exposed and
/// both were measured, otherwise not tested.
pub fn fingerprint_randomized(canvas: Reading, audio: Reading) -> Option<bool> {
    let (c, a) = (canvas.passed()?, audio.passed()?);
    Some(c && a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reading::{Exposed as E, Hidden as H, Unmeasured as U};

    #[test]
    fn score_needs_three_measured() {
        assert_eq!(score(&Signals([H, H, U, U, U, U])), None);
        assert_eq!(score(&Signals([H, H, E, U, U, U])), Some(67));
        assert_eq!(score(&Signals([H; 6])), Some(100));
        assert_eq!(score(&Signals([E; 6])), Some(0));
    }

    #[test]
    fn score_and_persona_thresholds() {
        assert_eq!(persona(85), ("Privacy Guarded", "Ghost Node // Obfuscated"));
        assert_eq!(
            persona(84),
            ("Privacy Aware", "Shielded // Partially Masked")
        );
        assert_eq!(persona(60).0, "Privacy Aware");
        assert_eq!(persona(59), ("Typical Browser", "Standard // Trackable"));
        assert_eq!(persona(30).0, "Typical Browser");
        assert_eq!(
            persona(29),
            ("Open Book", "Exposed // Fully Fingerprintable")
        );
        assert_eq!(stealth_badge(Some(80)), ("STEALTH MODE ACTIVE", Tone::Blue));
        assert_eq!(stealth_badge(Some(79)), ("PARTIALLY VISIBLE", Tone::Amber));
        assert_eq!(stealth_badge(Some(49)), ("FULLY VISIBLE", Tone::Red));
        assert_eq!(stealth_badge(None), ("NOT MEASURED", Tone::Neutral));
        assert_eq!(
            (footprint(85), footprint(50), footprint(49)),
            ("Low", "Medium", "High")
        );
    }

    #[test]
    fn radar_values() {
        assert_eq!(
            radar(&Signals([H, E, U, H, E, U])),
            [1.0, 0.25, 0.0, 1.0, 0.25, 0.0]
        );
    }

    #[test]
    fn checklist_untested_until_results() {
        let items = checklist(&ChecklistInputs::default());
        assert_eq!(items.len(), 8);
        assert!(items.iter().all(|(_, c)| *c == Check::NotTested));
        let labels: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
        assert_eq!(
            labels,
            [
                "Encrypted DNS (DoH/DoT) Enabled",
                "WebRTC Private IP Shielding Active",
                "Zero Blocklist Triggers (100% Clean)",
                "Do Not Track / GPC Signal Sent",
                "Time Zone Matches IP Location",
                "Ad & Tracker Blocker Active",
                "Canvas & Audio Fingerprint Randomization",
                "Secure Connection (HTTPS)",
            ]
        );
        assert_eq!(checklist_percent(&items), None);
    }

    #[test]
    fn checklist_percent_counts_tested_only() {
        let items = checklist(&ChecklistInputs {
            https: Some(true),
            dnt_gpc: Some(false),
            trackers_blocked: Some(true),
            ..ChecklistInputs::default()
        });
        assert_eq!(items[7].1, Check::Pass);
        assert_eq!(items[3].1, Check::Fail);
        assert_eq!(checklist_percent(&items), Some(67));
    }

    #[test]
    fn fingerprint_needs_both() {
        assert_eq!(fingerprint_randomized(H, H), Some(true));
        assert_eq!(fingerprint_randomized(H, E), Some(false));
        assert_eq!(fingerprint_randomized(E, U), None);
        assert_eq!(fingerprint_randomized(U, H), None);
    }

    #[test]
    fn signals_lookup() {
        let s = Signals([H, E, U, U, U, H]);
        assert_eq!(s.get(Signal::Timezone), E);
        assert_eq!(s.get(Signal::Trackers), H);
        assert_eq!((s.measured(), s.hidden()), (3, 2));
    }

    #[test]
    fn network_type_names_the_three_facts_plainly() {
        use crate::api::Privacy;
        let p = |tor, hosting, age: Option<u64>| Privacy {
            tor,
            hosting,
            tor_list_age_h: age,
            ..Privacy::default()
        };
        let fresh = Some(0);
        assert_eq!(network_type(None), None, "unknown ASN: not available");
        assert_eq!(
            network_type(Some(&p(false, false, fresh))),
            Some("Not a known hosting network")
        );
        assert_eq!(
            network_type(Some(&p(false, true, fresh))),
            Some("Hosting or VPN network")
        );
        assert_eq!(network_type(Some(&p(true, false, fresh))), Some("Tor exit"));
        assert_eq!(network_type(Some(&p(true, true, fresh))), Some("Tor exit"));
        assert_eq!(
            NETWORK_TYPES,
            [
                "Not a known hosting network",
                "Hosting or VPN network",
                "Tor exit"
            ]
        );
    }

    #[test]
    fn without_a_fresh_exit_list_only_hosting_is_known() {
        use crate::api::Privacy;
        let p = |tor, hosting, age: Option<u64>| Privacy {
            tor,
            hosting,
            tor_list_age_h: age,
            ..Privacy::default()
        };
        // Never loaded, or 24 hours or older: we cannot say it is not an exit.
        for age in [None, Some(TOR_LIST_FRESH_H), Some(72)] {
            assert_eq!(network_type(Some(&p(false, false, age))), None, "{age:?}");
            assert_eq!(network_type(Some(&p(true, false, age))), None, "{age:?}");
            assert_eq!(
                network_type(Some(&p(false, true, age))),
                Some("Hosting or VPN network"),
                "hosting does not depend on the list"
            );
        }
        assert_eq!(
            network_type(Some(&p(false, false, Some(TOR_LIST_FRESH_H - 1)))),
            Some("Not a known hosting network")
        );
    }
}
