// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The six measured privacy signals and everything derived from them. Each signal comes from
//! a check this browser ran; one that has not run is Unmeasured and never counted.

use crate::probe::fingerprint::{self, FingerprintProbe};
use crate::probe::navigator::NavFacts;
use crate::visitor::{Load, ResultsCtx, VisitorCtx, timezone_label};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::privacy::{self, Check, ChecklistInputs, Reading, Signals};
use shared::results::{LeakResult, SecuritySummary};
use shared::trackers::{Outcome, tally};
use shared::webrtc::{Exposure, exposure};

/// Tracker share that counts as "blocked" for the signal and checklist.
const TRACKERS_HIDDEN_PCT: f64 = 80.0;

fn reading(hidden: Option<bool>) -> Reading {
    match hidden {
        Some(true) => Reading::Hidden,
        Some(false) => Reading::Exposed,
        None => Reading::Unmeasured,
    }
}

/// `UTC+1` from `UTC+1 (CET)`.
fn offset(zone: &str) -> Option<String> {
    timezone_label(zone).and_then(|l| l.split(' ').next().map(str::to_string))
}

/// Hidden when the browser's time zone matches the IP's (by name or current offset).
pub fn tz_reading(ip_zone: Option<&str>, local: Option<&str>) -> Reading {
    let (Some(a), Some(b)) = (ip_zone, local) else {
        return Reading::Unmeasured;
    };
    if a == b {
        return Reading::Hidden;
    }
    match (offset(a), offset(b)) {
        (Some(x), Some(y)) => reading(Some(x == y)),
        _ => Reading::Unmeasured,
    }
}

/// Hidden only when WebRTC leaked no public address and exposed no local one.
fn webrtc_reading(leak: Option<&LeakResult>) -> Reading {
    reading(leak.and_then(exposure).map(Exposure::shielded))
}

fn trackers_reading(outcomes: Option<&Vec<Outcome>>) -> Reading {
    reading(
        outcomes
            .and_then(|o| tally(o).percent)
            .map(|p| p >= TRACKERS_HIDDEN_PCT),
    )
}

/// Derived values shared by every card on the page.
#[derive(Clone, Copy)]
pub struct Audit {
    pub signals: Memo<Signals>,
    pub score: Memo<Option<u8>>,
    pub checks: Memo<Vec<(&'static str, Check)>>,
    pub percent: Memo<Option<u8>>,
    pub fingerprint: RwSignal<Option<FingerprintProbe>>,
}

/// The six readings as they stand now (reads are tracked when called reactively).
pub fn signals_now(
    visitor: VisitorCtx,
    results: ResultsCtx,
    local: Option<&str>,
    dnt: bool,
) -> Signals {
    let ip_zone = visitor.info.with(|l| match l {
        Load::Ready(i) => i.timezone.clone(),
        _ => None,
    });
    let fp = results.fingerprint.get();
    let unmeasured = (Reading::Unmeasured, "");
    Signals([
        results.leak.with(|l| webrtc_reading(l.as_ref())),
        tz_reading(ip_zone.as_deref(), local),
        reading(Some(dnt)),
        fp.map_or(unmeasured, |f| f.canvas).0,
        fp.map_or(unmeasured, |f| f.audio).0,
        results.trackers.with(|t| trackers_reading(t.as_ref())),
    ])
}

fn signals_memo(visitor: VisitorCtx, results: ResultsCtx, nav: &NavFacts) -> Memo<Signals> {
    let (local, dnt) = (nav.timezone.clone(), nav.dnt_gpc);
    Memo::new(move |_| signals_now(visitor, results, local.as_deref(), dnt))
}

fn checks_memo(
    signals: Memo<Signals>,
    results: ResultsCtx,
    nav: &NavFacts,
) -> Memo<Vec<(&'static str, Check)>> {
    let https = nav.https;
    Memo::new(move |_| {
        use privacy::Signal as S;
        let s = signals.get();
        privacy::checklist(&ChecklistInputs {
            encrypted_dns: None,
            webrtc_shielded: s.get(S::Webrtc).passed(),
            blocklist_clean: results
                .blocklist
                .with(|b| clean_lists(b.as_ref()).map(|(c, a)| c == a)),
            dnt_gpc: s.get(S::DntGpc).passed(),
            tz_consistent: s.get(S::Timezone).passed(),
            trackers_blocked: s.get(S::Trackers).passed(),
            fingerprint_randomized: privacy::fingerprint_randomized(
                s.get(S::Canvas),
                s.get(S::Audio),
            ),
            https: Some(https),
        })
    })
}

/// (clean, answered) lists, when at least one list answered.
fn clean_lists(b: Option<&shared::api::BlocklistReport>) -> Option<(u32, u32)> {
    b.filter(|b| b.answered > 0)
        .map(|b| (b.answered.saturating_sub(b.listed), b.answered))
}

/// Runs the canvas/audio probe once when no earlier tool has.
fn probe_if_absent(fp: RwSignal<Option<FingerprintProbe>>) {
    if fp.get_untracked().is_some() {
        return;
    }
    spawn_local(async move {
        let probe = fingerprint::run().await;
        if fp.try_get_untracked() == Some(None) {
            let _ = fp.try_set(Some(probe));
        }
    });
}

impl Audit {
    pub fn new(visitor: VisitorCtx, results: ResultsCtx, nav: &NavFacts) -> Self {
        probe_if_absent(results.fingerprint);
        let signals = signals_memo(visitor, results, nav);
        let checks = checks_memo(signals, results, nav);
        let audit = Self {
            signals,
            score: Memo::new(move |_| privacy::score(&signals.get())),
            checks,
            percent: Memo::new(move |_| checks.with(|c| privacy::checklist_percent(c))),
            fingerprint: results.fingerprint,
        };
        audit.publish(results);
        audit
    }

    /// Keeps `ResultsCtx.security` in step for the Your IP Info card and the report.
    fn publish(self, results: ResultsCtx) {
        Effect::new(move |_| {
            let Some(percent) = self.percent.get() else {
                return;
            };
            let archetype = self.persona().map_or_else(
                || crate::pages::values::NA.to_string(),
                |(p, _)| p.to_string(),
            );
            let _ = results.security.try_set(Some(SecuritySummary {
                percent,
                archetype,
                blocklists: results.blocklist.with(|b| clean_lists(b.as_ref())),
            }));
        });
    }

    /// (persona, classification) when a score exists.
    pub fn persona(self) -> Option<(&'static str, &'static str)> {
        self.score.get().map(privacy::persona)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_from_optional_results() {
        assert_eq!(reading(Some(true)), Reading::Hidden);
        assert_eq!(reading(Some(false)), Reading::Exposed);
        assert_eq!(reading(None), Reading::Unmeasured);
        assert_eq!(trackers_reading(None), Reading::Unmeasured);
    }

    #[test]
    fn webrtc_hidden_only_without_public_leak_or_local_address() {
        let r = |leak: Option<bool>, local: Option<&str>| LeakResult {
            webrtc_leak: leak,
            local_ip: local.map(str::to_string),
            dns_servers: None,
            dns_leaks: None,
        };
        assert_eq!(webrtc_reading(None), Reading::Unmeasured);
        assert_eq!(webrtc_reading(Some(&r(None, None))), Reading::Unmeasured);
        assert_eq!(webrtc_reading(Some(&r(Some(false), None))), Reading::Hidden);
        assert_eq!(
            webrtc_reading(Some(&r(Some(false), Some("192.168.254.56")))),
            Reading::Exposed
        );
        assert_eq!(webrtc_reading(Some(&r(Some(true), None))), Reading::Exposed);
    }

    #[test]
    fn tz_needs_both_sides() {
        assert_eq!(tz_reading(None, Some("Europe/London")), Reading::Unmeasured);
        assert_eq!(tz_reading(Some("Europe/London"), None), Reading::Unmeasured);
        assert_eq!(
            tz_reading(Some("Europe/London"), Some("Europe/London")),
            Reading::Hidden
        );
    }
}
