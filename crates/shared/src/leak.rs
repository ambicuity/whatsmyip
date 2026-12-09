// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DNS leak test: the random names the browser looks up on our zone, and how each resolver
//! that asked for them is classified against the visitor's own network.

/// Hex characters in a token.
pub const TOKEN_LEN: usize = 16;
/// Names looked up per run.
pub const LOOKUPS: usize = 12;

/// Networks of public resolvers, by AS number.
pub const PUBLIC_RESOLVERS: [(u32, &str); 7] = [
    (13335, "Cloudflare"),
    (15169, "Google"),
    (19281, "Quad9"),
    // Much of Quad9's recursive traffic leaves from Packet Clearing House's network.
    (42, "Quad9"),
    (36692, "OpenDNS"),
    (34939, "NextDNS"),
    (212772, "AdGuard"),
];

/// Where a resolver sits relative to the visitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    SameNetwork,
    Public(&'static str),
    Other,
    Unknown,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::SameNetwork => "same_network",
            Kind::Public(_) => "public",
            Kind::Other => "other",
            Kind::Unknown => "unknown",
        }
    }
}

/// A well-formed token in lower case, or `None`.
pub fn parse_token(s: &str) -> Option<String> {
    let ok = s.len() == TOKEN_LEN && s.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| s.to_ascii_lowercase())
}

/// The `n`th name of a run.
pub fn lookup_name(n: usize, token: &str, zone: &str) -> String {
    format!("{n}-{token}.{zone}")
}

/// The token in a queried name, when it is exactly `{digits}-{token}.{zone}`.
pub fn token_of(qname: &str, zone: &str) -> Option<String> {
    let name = qname
        .strip_suffix('.')
        .unwrap_or(qname)
        .to_ascii_lowercase();
    let zone = zone.strip_suffix('.').unwrap_or(zone).to_ascii_lowercase();
    let label = name.strip_suffix(&zone)?.strip_suffix('.')?;
    let (n, token) = label.split_once('-')?;
    let numbered = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    if !numbered || label.contains('.') {
        return None;
    }
    parse_token(token)
}

pub fn classify(resolver_asn: Option<u32>, visitor_asn: Option<u32>) -> Kind {
    let Some(r) = resolver_asn else {
        return Kind::Unknown;
    };
    if let Some((_, name)) = PUBLIC_RESOLVERS.iter().find(|(asn, _)| *asn == r) {
        return Kind::Public(name);
    }
    match visitor_asn {
        Some(v) if v == r => Kind::SameNetwork,
        Some(_) => Kind::Other,
        None => Kind::Unknown,
    }
}

/// Resolvers in another network. `None` when there is nothing to judge, or when none is
/// in another network but some could not be identified (that one may be the leak).
pub fn leaks(kinds: &[Kind]) -> Option<u32> {
    let other = kinds.iter().filter(|k| **k == Kind::Other).count();
    let unknown = kinds.contains(&Kind::Unknown);
    if kinds.is_empty() || (other == 0 && unknown) {
        return None;
    }
    Some(u32::try_from(other).unwrap_or(u32::MAX))
}

/// Percent of classified resolvers in another network; `None` whenever [`leaks`] is.
pub fn score(kinds: &[Kind]) -> Option<u8> {
    let known = kinds.iter().filter(|k| **k != Kind::Unknown).count();
    let other = kinds.iter().filter(|k| **k == Kind::Other).count();
    if known == 0 || leaks(kinds).is_none() {
        return None;
    }
    u8::try_from((other * 100 + known / 2) / known).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: &str = "leak.example.net";
    const TOKEN: &str = "0123456789abcdef";

    #[test]
    fn token_must_be_sixteen_hex() {
        assert_eq!(parse_token(TOKEN).as_deref(), Some(TOKEN));
        assert_eq!(parse_token("0123456789ABCDEF").as_deref(), Some(TOKEN));
        assert_eq!(parse_token(&TOKEN[1..]), None);
        assert_eq!(parse_token(&format!("{TOKEN}0")), None);
        assert_eq!(parse_token("0123456789abcdeg"), None);
        assert_eq!(parse_token(""), None);
    }

    #[test]
    fn token_found_in_lookup_names_only() {
        let name = lookup_name(3, TOKEN, ZONE);
        assert_eq!(name, "3-0123456789abcdef.leak.example.net");
        assert_eq!(token_of(&name, ZONE).as_deref(), Some(TOKEN));
        assert_eq!(token_of(&format!("{name}."), ZONE).as_deref(), Some(TOKEN));
        let mixed = "3-0123456789AbCdEf.LEAK.example.NET.";
        assert_eq!(token_of(mixed, ZONE).as_deref(), Some(TOKEN));
        for bad in [
            ZONE.to_string(),
            format!("x.{name}"),
            format!("{TOKEN}.{ZONE}"),
            format!("a-{TOKEN}.{ZONE}"),
            format!("3-{TOKEN}.other.net"),
            format!("3-{TOKEN}x.{ZONE}"),
            format!("3-{TOKEN}.evilleak.example.net"),
        ] {
            assert_eq!(token_of(&bad, ZONE), None, "{bad}");
        }
    }

    #[test]
    fn resolvers_classified_against_visitor_network() {
        assert_eq!(
            classify(Some(13335), Some(3320)),
            Kind::Public("Cloudflare")
        );
        assert_eq!(
            classify(Some(13335), Some(13335)),
            Kind::Public("Cloudflare")
        );
        assert_eq!(classify(Some(3320), Some(3320)), Kind::SameNetwork);
        assert_eq!(classify(Some(3320), Some(9009)), Kind::Other);
        assert_eq!(classify(None, Some(3320)), Kind::Unknown);
        assert_eq!(classify(Some(3320), None), Kind::Unknown);
        assert_eq!(classify(Some(15169), None), Kind::Public("Google"));
    }

    #[test]
    fn quad9_egress_network_counts_as_public() {
        assert_eq!(classify(Some(42), Some(1221)), Kind::Public("Quad9"));
        assert_eq!(classify(Some(19281), Some(1221)), Kind::Public("Quad9"));
    }

    #[test]
    fn score_counts_other_networks_of_classified() {
        assert_eq!(score(&[]), None);
        assert_eq!(score(&[Kind::Unknown]), None);
        assert_eq!(score(&[Kind::SameNetwork, Kind::Public("Google")]), Some(0));
        assert_eq!(
            score(&[Kind::Other, Kind::SameNetwork, Kind::Unknown]),
            Some(50)
        );
        assert_eq!(score(&[Kind::Other]), Some(100));
        // An unidentified resolver may be the leak: nothing reads Safe then.
        assert_eq!(score(&[Kind::Public("Google"), Kind::Unknown]), None);
        assert_eq!(leaks(&[Kind::Public("Google"), Kind::Unknown]), None);
        assert_eq!(leaks(&[Kind::Other, Kind::Unknown]), Some(1));
        assert_eq!(leaks(&[Kind::SameNetwork, Kind::Public("Google")]), Some(0));
        assert_eq!(leaks(&[]), None);
        assert_eq!(
            score(&[Kind::Other, Kind::SameNetwork, Kind::SameNetwork]),
            Some(33)
        );
    }
}
