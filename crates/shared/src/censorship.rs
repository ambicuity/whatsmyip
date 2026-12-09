// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Censorship verdicts. Answers are compared by network (ASN), not by address: CDNs answer
//! with different addresses in different places, but from the same networks. An answer is
//! flagged when it is not public (a common block page / sinkhole), when a vantage point gets
//! NXDOMAIN while others get answers, or when none of its networks match the consensus.

use crate::api::Vantage;
use crate::validate::is_public;
use std::net::IpAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Match,
    Differs,
    Bogus,
    InjectedNx,
    NoAnswer,
}

impl Verdict {
    pub fn flagged(self) -> bool {
        matches!(self, Self::Differs | Self::Bogus | Self::InjectedNx)
    }
}

/// ASNs seen by more than half of the server vantage points that got answers.
pub fn consensus(vs: &[Vantage]) -> Vec<String> {
    let answered: Vec<&Vantage> = vs
        .iter()
        .filter(|v| v.place == "server" && v.outcome == "answers")
        .collect();
    let mut seen: Vec<String> = answered.iter().flat_map(|v| v.asns.clone()).collect();
    seen.sort();
    seen.dedup();
    seen.into_iter()
        .filter(|asn| answered.iter().filter(|v| v.asns.contains(asn)).count() * 2 > answered.len())
        .collect()
}

/// The verdict for one vantage point; `any_answers`: some vantage point got answers.
pub fn verdict(v: &Vantage, consensus: &[String], any_answers: bool) -> Verdict {
    match v.outcome.as_str() {
        "nxdomain" if any_answers => Verdict::InjectedNx,
        "nxdomain" => Verdict::Match,
        // An empty answer where others got addresses is how some censors hide a site.
        "answers" if v.answers.is_empty() && any_answers => Verdict::Differs,
        "answers" => {
            let bogus = v
                .answers
                .iter()
                .any(|a| a.parse::<IpAddr>().map_or(true, |ip| !is_public(ip)));
            if bogus {
                Verdict::Bogus
            } else if consensus.is_empty()
                || v.asns.is_empty()
                || v.asns.iter().any(|a| consensus.contains(a))
            {
                Verdict::Match
            } else {
                Verdict::Differs
            }
        }
        _ => Verdict::NoAnswer,
    }
}

/// Flagged and answered counts (`NoAnswer` is not counted) and the flagged percentage.
pub fn risk(verdicts: &[Verdict]) -> (usize, usize, f64) {
    let answered = verdicts.iter().filter(|v| **v != Verdict::NoAnswer).count();
    let flagged = verdicts.iter().filter(|v| v.flagged()).count();
    let pct = if answered == 0 {
        0.0
    } else {
        flagged as f64 * 100.0 / answered as f64
    };
    (flagged, answered, pct)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(place: &str, outcome: &str, answers: &[&str], asns: &[&str]) -> Vantage {
        Vantage {
            name: "x".into(),
            place: place.into(),
            outcome: outcome.into(),
            answers: answers.iter().map(|s| s.to_string()).collect(),
            asns: asns.iter().map(|s| s.to_string()).collect(),
            ms: Some(10.0),
        }
    }

    #[test]
    fn censorship_match_by_asn_not_ip() {
        let server = [
            v("server", "answers", &["104.16.132.229"], &["AS13335"]),
            v("server", "answers", &["104.16.133.229"], &["AS13335"]),
            v("server", "answers", &["93.184.215.14"], &["AS64500"]),
        ];
        let c = consensus(&server);
        assert_eq!(c, vec!["AS13335".to_string()]);
        let browser = v("browser", "answers", &["172.67.1.1"], &["AS13335"]);
        assert_eq!(verdict(&browser, &c, true), Verdict::Match);
        assert_eq!(verdict(&server[2], &c, true), Verdict::Differs);
    }

    #[test]
    fn censorship_private_answer_is_bogus() {
        let c = vec!["AS13335".to_string()];
        let sink = v("browser", "answers", &["10.10.34.35"], &[]);
        assert_eq!(verdict(&sink, &c, true), Verdict::Bogus);
        let zero = v("browser", "answers", &["0.0.0.0"], &["AS13335"]);
        assert_eq!(verdict(&zero, &c, true), Verdict::Bogus);
    }

    #[test]
    fn censorship_nxdomain_when_others_answer_is_injected() {
        let nx = v("browser", "nxdomain", &[], &[]);
        assert_eq!(verdict(&nx, &["AS1".into()], true), Verdict::InjectedNx);
        assert_eq!(verdict(&nx, &[], false), Verdict::Match);
    }

    #[test]
    fn censorship_empty_answer_when_others_have_addresses_differs() {
        let empty = v("browser", "answers", &[], &[]);
        assert_eq!(verdict(&empty, &["AS1".into()], true), Verdict::Differs);
        assert_eq!(verdict(&empty, &[], false), Verdict::Match);
    }

    #[test]
    fn censorship_unchecked_network_is_not_a_match() {
        let unknown = v("browser", "unchecked", &["104.16.1.1"], &[]);
        assert_eq!(
            verdict(&unknown, &["AS13335".into()], true),
            Verdict::NoAnswer
        );
    }

    #[test]
    fn censorship_failed_is_no_answer_and_not_counted() {
        let f = v("server", "failed", &[], &[]);
        assert_eq!(verdict(&f, &["AS1".into()], true), Verdict::NoAnswer);
        let (flagged, answered, pct) = risk(&[Verdict::NoAnswer, Verdict::Match]);
        assert_eq!((flagged, answered), (0, 1));
        assert_eq!(pct, 0.0);
    }

    #[test]
    fn risk_counts_flagged_of_answered() {
        let (flagged, answered, pct) = risk(&[
            Verdict::Match,
            Verdict::Bogus,
            Verdict::Differs,
            Verdict::Match,
        ]);
        assert_eq!((flagged, answered), (2, 4));
        assert_eq!(pct, 50.0);
    }

    #[test]
    fn unknown_asns_match_when_no_consensus() {
        // No ASN data at all (empty GeoIP): nothing can differ.
        let a = v("server", "answers", &["104.16.132.229"], &[]);
        assert_eq!(
            verdict(&a, &consensus(std::slice::from_ref(&a)), true),
            Verdict::Match
        );
    }
}
