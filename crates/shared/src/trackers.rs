// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-11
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

/// The design's rows, in its order. Each network URL is on the listed host and, where one
/// was found, answers with a script, an image or no body: a no-cors request for those is
/// handed to the page even by browsers with Opaque Response Blocking (Firefox rejects the
/// request outright when an HTML or JSON error page comes back, which would otherwise read
/// as blocked). Mixpanel has no such URL; its root is used.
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
            url: "https://googleads.g.doubleclick.net/favicon.ico",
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
            url: "https://trc.taboola.com/favicon.ico",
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
            url: "https://connect.facebook.net/en_US/fbevents.js",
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
            url: "https://region1.google-analytics.com/g/collect",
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
            url: "https://analytics.tiktok.com/i18n/pixel/events.js",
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
            url: "https://static.hotjar.com/c/hotjar-1.js",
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
            url: "https://aax-us-east.amazon-adsystem.com/e/dtb/bid",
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
    /// Network rows measured (blocked or allowed; not timed out or unmeasured).
    pub answered: usize,
    /// Blocked ÷ answered, in percent; `None` if no row was measured.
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
        answered,
        percent: (answered > 0).then(|| blocked as f64 * 100.0 / answered as f64),
    }
}

/// Fingerprinting rows in the catalogue.
fn fingerprint_rows() -> usize {
    CATALOGUE
        .iter()
        .filter(|t| matches!(t.kind, Kind::Canvas | Kind::Audio))
        .count()
}

/// `SECURE` only when every request was blocked and every fingerprint probe read protected;
/// `PARTIAL` from half of the measured requests blocked; else `EXPOSED`. `None` when no
/// request was measured.
pub fn verdict(t: &Tally) -> Option<&'static str> {
    let percent = t.percent?;
    Some(
        if t.blocked == t.network && t.fingerprint == fingerprint_rows() {
            "SECURE"
        } else if percent >= 50.0 {
            "PARTIAL"
        } else {
            "EXPOSED"
        },
    )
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
        // Each request stays on the host the design lists.
        for t in CATALOGUE {
            if let Kind::Network { url } = t.kind {
                assert!(url.starts_with(&format!("https://{}/", t.domain)), "{url}");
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
        // The percent and the "n / m" beside it share one denominator.
        assert_eq!(t.answered, 7);
        let pct = t.percent.unwrap();
        assert!((pct - t.blocked as f64 * 100.0 / t.answered as f64).abs() < 1e-9);
        assert_eq!(tally(&[Unmeasured; 10]).percent, None);
    }

    fn with(net: Outcome, fp: Outcome) -> [Outcome; 10] {
        let mut o = [net; 10];
        (o[6], o[7]) = (fp, fp);
        o
    }

    #[test]
    fn secure_only_when_everything_was_blocked_and_fingerprints_protected() {
        assert_eq!(verdict(&tally(&with(Blocked, Protected))), Some("SECURE"));
        // All requests blocked, but both fingerprint probes read EXPOSED.
        assert_eq!(verdict(&tally(&with(Blocked, Exposed))), Some("PARTIAL"));
        // One request timed out: not every request was blocked.
        let mut o = with(Blocked, Protected);
        o[0] = TimedOut;
        assert_eq!(tally(&o).percent, Some(100.0));
        assert_eq!(verdict(&tally(&o)), Some("PARTIAL"));
        let mut half = with(Allowed, Protected);
        (half[0], half[1], half[2], half[3]) = (Blocked, Blocked, Blocked, Blocked);
        assert_eq!(verdict(&tally(&half)), Some("PARTIAL"));
        half[3] = Allowed;
        assert_eq!(verdict(&tally(&half)), Some("EXPOSED"));
        assert_eq!(verdict(&tally(&[Unmeasured; 10])), None);
    }

    #[test]
    fn verdicts_and_labels() {
        assert_eq!(Unmeasured.label(), "not available");
        assert_eq!(TimedOut.label(), "TIMEOUT");
    }
}
