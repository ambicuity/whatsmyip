// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Ad & Tracker Blocking test: the design's ten rows and how their outcomes add up.
//! Network rows are tested by a browser request to the host, only when the visitor runs it.

/// How a row is tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A request to this URL; failing to connect means something blocked it.
    Network {
        url: &'static str,
    },
    Canvas,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracker {
    pub name: &'static str,
    pub kind_label: &'static str,
    pub domain: &'static str,
    pub risk: &'static str,
    pub logo: &'static str,
    pub initial: &'static str,
    pub kind: Kind,
    /// The host serves a tracking script (counted under "Scripts Blocked").
    pub script: bool,
}

/// Name, type, domain, risk, logo colour and initial, as the design lists them.
type Row = [&'static str; 6];

const fn row(r: Row, kind: Kind, script: bool) -> Tracker {
    let [name, kind_label, domain, risk, logo, initial] = r;
    Tracker {
        name,
        kind_label,
        domain,
        risk,
        logo,
        initial,
        kind,
        script,
    }
}

/// The design's rows, in its order. Network URLs are the host's root.
pub const CATALOGUE: [Tracker; 10] = [
    row(
        [
            "Google Ads / DoubleClick",
            "Ad Network",
            "googleads.g.doubleclick.net",
            "High",
            "#4285F4",
            "G",
        ],
        Kind::Network {
            url: "https://googleads.g.doubleclick.net/",
        },
        false,
    ),
    row(
        [
            "Taboola / Outbrain",
            "Native Ads",
            "trc.taboola.com",
            "Medium",
            "#1E3A8A",
            "T",
        ],
        Kind::Network {
            url: "https://trc.taboola.com/",
        },
        false,
    ),
    row(
        [
            "Facebook Meta Pixel",
            "Tracking Pixel",
            "connect.facebook.net",
            "Critical",
            "#1877F2",
            "f",
        ],
        Kind::Network {
            url: "https://connect.facebook.net/",
        },
        true,
    ),
    row(
        [
            "Google Analytics 4",
            "Telemetry",
            "region1.google-analytics.com",
            "Medium",
            "#F59E0B",
            "A",
        ],
        Kind::Network {
            url: "https://region1.google-analytics.com/",
        },
        false,
    ),
    row(
        [
            "TikTok Analytics",
            "Tracker",
            "analytics.tiktok.com",
            "High",
            "#111827",
            "T",
        ],
        Kind::Network {
            url: "https://analytics.tiktok.com/",
        },
        true,
    ),
    row(
        [
            "Hotjar & Clarity",
            "Session Recording",
            "static.hotjar.com",
            "High",
            "#FD3A5C",
            "H",
        ],
        Kind::Network {
            url: "https://static.hotjar.com/",
        },
        true,
    ),
    row(
        [
            "Canvas Fingerprinting",
            "Fingerprinting",
            "client-side canvas-hash",
            "High",
            "#E11D48",
            "◎",
        ],
        Kind::Canvas,
        false,
    ),
    row(
        [
            "AudioContext / Font Enumeration",
            "Fingerprinting",
            "audio-fingerprint-test",
            "Medium",
            "#64748B",
            "♪",
        ],
        Kind::Audio,
        false,
    ),
    row(
        [
            "Amazon Ad System",
            "Ad Network",
            "aax-us-east.amazon-adsystem.com",
            "High",
            "#111827",
            "a",
        ],
        Kind::Network {
            url: "https://aax-us-east.amazon-adsystem.com/",
        },
        false,
    ),
    row(
        [
            "Mixpanel",
            "Telemetry",
            "api.mixpanel.com",
            "Medium",
            "#7856FF",
            "M",
        ],
        Kind::Network {
            url: "https://api.mixpanel.com/",
        },
        false,
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Outcome {
    Blocked,
    Allowed,
    TimedOut,
    Protected,
    Exposed,
    #[default]
    Unmeasured,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Blocked => "BLOCKED",
            Self::Allowed => "ALLOWED",
            Self::TimedOut => "TIMEOUT",
            Self::Protected => "PROTECTED",
            Self::Exposed => "EXPOSED",
            Self::Unmeasured => "not available",
        }
    }
}

/// Totals for the header and the side tiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tally {
    /// Network rows blocked.
    pub blocked: usize,
    /// Network rows in the catalogue.
    pub network: usize,
    /// Blocked rows whose host serves a tracking script.
    pub scripts: usize,
    /// Fingerprinting rows protected.
    pub fingerprint: usize,
    /// Blocked ÷ network rows that answered (not timed out), in percent; `None` if none did.
    pub percent: Option<f64>,
}

/// Adds up `outcomes`, given in catalogue order.
pub fn tally(outcomes: &[Outcome]) -> Tally {
    let rows = || CATALOGUE.iter().zip(outcomes.iter().copied());
    let is_net = |t: &Tracker| matches!(t.kind, Kind::Network { .. });
    let blocked = rows()
        .filter(|(t, o)| is_net(t) && *o == Outcome::Blocked)
        .count();
    let answered = rows()
        .filter(|(t, o)| is_net(t) && matches!(o, Outcome::Blocked | Outcome::Allowed))
        .count();
    Tally {
        blocked,
        network: CATALOGUE.iter().filter(|t| is_net(t)).count(),
        scripts: rows()
            .filter(|(t, o)| t.script && *o == Outcome::Blocked)
            .count(),
        fingerprint: rows().filter(|(_, o)| *o == Outcome::Protected).count(),
        percent: (answered > 0).then(|| blocked as f64 * 100.0 / answered as f64),
    }
}

/// `SECURE` (≥ 80 %), `PARTIAL` (≥ 50 %) or `EXPOSED`.
pub fn verdict(percent: f64) -> &'static str {
    if percent >= 80.0 {
        "SECURE"
    } else if percent >= 50.0 {
        "PARTIAL"
    } else {
        "EXPOSED"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Outcome::*;

    #[test]
    fn tracker_catalogue_matches_design() {
        let names: Vec<&str> = CATALOGUE.iter().map(|t| t.name).collect();
        assert_eq!(
            names,
            [
                "Google Ads / DoubleClick",
                "Taboola / Outbrain",
                "Facebook Meta Pixel",
                "Google Analytics 4",
                "TikTok Analytics",
                "Hotjar & Clarity",
                "Canvas Fingerprinting",
                "AudioContext / Font Enumeration",
                "Amazon Ad System",
                "Mixpanel",
            ]
        );
        for t in CATALOGUE {
            if let Kind::Network { url } = t.kind {
                assert_eq!(url, format!("https://{}/", t.domain));
            }
        }
        let network = CATALOGUE
            .iter()
            .filter(|t| matches!(t.kind, Kind::Network { .. }))
            .count();
        assert_eq!(network, 8);
    }

    #[test]
    fn tally_excludes_timeouts() {
        let o = [
            Blocked, Blocked, Blocked, Allowed, TimedOut, Blocked, Protected, Exposed, Blocked,
            Allowed,
        ];
        let t = tally(&o);
        assert_eq!((t.blocked, t.network, t.fingerprint), (5, 8, 1));
        // Blocked script hosts: Meta Pixel and Hotjar (TikTok timed out).
        assert_eq!(t.scripts, 2);
        let pct = t.percent.unwrap();
        assert!((pct - 5.0 * 100.0 / 7.0).abs() < 1e-9);
        assert_eq!(tally(&[Unmeasured; 10]).percent, None);
    }

    #[test]
    fn verdicts_and_labels() {
        assert_eq!(
            (verdict(80.0), verdict(79.9), verdict(50.0), verdict(49.9)),
            ("SECURE", "PARTIAL", "PARTIAL", "EXPOSED")
        );
        assert_eq!(Unmeasured.label(), "not available");
        assert_eq!(TimedOut.label(), "TIMEOUT");
    }
}
