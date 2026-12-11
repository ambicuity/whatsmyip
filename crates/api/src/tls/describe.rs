// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Describes a recorded chain with `x509-parser`. Pure: the caller gives today's date. Every
//! text field comes from the remote server, so control characters are replaced and each
//! field is cut to [`MAX_TEXT`] characters; the chain and the SAN list are capped.

use super::{MAX_CHAIN, MAX_SANS, TlsRaw};
use shared::api::{TlsCert, TlsReport};
use std::net::IpAddr;
use x509_parser::prelude::*;
use x509_parser::public_key::PublicKey;

/// Longest certificate text field returned, in characters.
const MAX_TEXT: usize = 512;
const NA: &str = "not available";
const SECS_PER_DAY: i64 = 86_400;

/// One certificate, plus what the report needs from the leaf.
struct Parsed {
    cert: TlsCert,
    not_after_day: Option<i64>,
    dns_names: Vec<String>,
}

/// Untrusted text as a plain, bounded string.
fn clean(s: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .take(MAX_TEXT)
        .collect();
    if s.chars().nth(MAX_TEXT).is_some() {
        out.push('…');
    }
    out
}

/// `YYYY-MM-DD` in UTC.
fn date(t: &ASN1Time) -> String {
    let d = t.to_datetime().date();
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

/// Bits in a big-endian unsigned integer, leading zero bytes ignored.
fn bits(n: &[u8]) -> usize {
    let n: Vec<u8> = n.iter().copied().skip_while(|b| *b == 0).collect();
    n.first()
        .map_or(0, |b| n.len() * 8 - b.leading_zeros() as usize)
}

fn curve(spki: &SubjectPublicKeyInfo<'_>) -> String {
    let oid = spki
        .algorithm
        .parameters
        .as_ref()
        .and_then(|p| p.as_oid().ok())
        .map(|o| o.to_id_string());
    match oid.as_deref() {
        Some("1.2.840.10045.3.1.7") => "P-256".into(),
        Some("1.3.132.0.34") => "P-384".into(),
        Some("1.3.132.0.35") => "P-521".into(),
        Some(other) => other.to_string(),
        None => NA.into(),
    }
}

fn key(spki: &SubjectPublicKeyInfo<'_>) -> String {
    match spki.parsed() {
        Ok(PublicKey::RSA(rsa)) => format!("RSA {}", bits(rsa.modulus)),
        Ok(PublicKey::EC(_)) => format!("EC {}", curve(spki)),
        _ => match spki.algorithm.algorithm.to_id_string().as_str() {
            "1.3.101.112" => "Ed25519".into(),
            "1.3.101.113" => "Ed448".into(),
            other => other.to_string(),
        },
    }
}

fn signature(alg: &AlgorithmIdentifier<'_>) -> String {
    x509_parser::objects::oid2sn(&alg.algorithm, x509_parser::objects::oid_registry())
        .map_or_else(|_| alg.algorithm.to_id_string(), str::to_string)
}

/// DNS names and IP addresses from the SAN extension, every one (the list shown is capped).
fn alt_names(c: &X509Certificate<'_>) -> (Vec<String>, Vec<String>) {
    let Ok(Some(ext)) = c.subject_alternative_name() else {
        return (Vec::new(), Vec::new());
    };
    let (mut shown, mut dns) = (Vec::new(), Vec::new());
    for name in &ext.value.general_names {
        match name {
            GeneralName::DNSName(d) => {
                dns.push(d.to_ascii_lowercase());
                shown.push(clean(d));
            }
            GeneralName::IPAddress(b) => {
                let ip = <[u8; 4]>::try_from(*b)
                    .map(IpAddr::from)
                    .or_else(|_| <[u8; 16]>::try_from(*b).map(IpAddr::from));
                if let Ok(ip) = ip {
                    shown.push(ip.to_string());
                }
            }
            _ => {}
        }
    }
    shown.truncate(MAX_SANS);
    (shown, dns)
}

fn parse(der: &[u8], leaf: bool) -> Parsed {
    let Ok((_, c)) = X509Certificate::from_der(der) else {
        let na = || NA.to_string();
        return Parsed {
            cert: TlsCert {
                subject: na(),
                issuer: na(),
                not_before: na(),
                not_after: na(),
                serial: na(),
                signature: na(),
                key: na(),
                sans: Vec::new(),
            },
            not_after_day: None,
            dns_names: Vec::new(),
        };
    };
    let (sans, dns_names) = if leaf {
        alt_names(&c)
    } else {
        (Vec::new(), Vec::new())
    };
    let validity = c.validity();
    Parsed {
        cert: TlsCert {
            subject: clean(&c.subject().to_string()),
            issuer: clean(&c.issuer().to_string()),
            sans,
            not_before: date(&validity.not_before),
            not_after: date(&validity.not_after),
            serial: clean(&c.raw_serial_as_string()),
            signature: signature(&c.signature_algorithm),
            key: key(c.public_key()),
        },
        not_after_day: Some(validity.not_after.timestamp().div_euclid(SECS_PER_DAY)),
        dns_names,
    }
}

/// Whether a SAN DNS pattern covers `host`; a wildcard stands for exactly one left-most label.
fn covers(pattern: &str, host: &str) -> bool {
    let pattern = pattern.strip_suffix('.').unwrap_or(pattern);
    match pattern.strip_prefix("*.") {
        Some(base) if base.contains('.') => host
            .split_once('.')
            .is_some_and(|(first, rest)| !first.is_empty() && rest == base),
        Some(_) => false,
        None => pattern == host,
    }
}

/// The report for `host` from what the handshakes recorded. `today` is days since 1970-01-01.
pub fn describe(host: &str, ip: IpAddr, port: u16, raw: &TlsRaw, today: i64) -> TlsReport {
    let parsed: Vec<Parsed> = raw
        .chain_der
        .iter()
        .take(MAX_CHAIN)
        .enumerate()
        .map(|(i, der)| parse(der, i == 0))
        .collect();
    let host = host.to_ascii_lowercase();
    let leaf = parsed.first();
    let name_matches = leaf.is_some_and(|l| l.dns_names.iter().any(|p| covers(p, &host)));
    // No readable leaf, no expiry: no day count and never trusted.
    let days_left = leaf.and_then(|l| l.not_after_day).map(|day| day - today);
    TlsReport {
        ip: ip.to_string(),
        port,
        protocol: raw.protocol.clone(),
        cipher: raw.cipher.clone(),
        alpn: raw.alpn.as_deref().map(clean),
        trusted: raw.trust_error.is_none() && days_left.is_some(),
        trust_error: raw.trust_error.clone(),
        name_matches,
        days_left,
        chain: parsed.into_iter().map(|p| p.cert).collect(),
        host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cleaned_and_capped() {
        assert_eq!(clean("a\nb\u{0}"), "a\u{fffd}b\u{fffd}");
        let long = "x".repeat(MAX_TEXT + 5);
        let c = clean(&long);
        assert_eq!(c.chars().count(), MAX_TEXT + 1);
        assert!(c.ends_with('…'));
        assert_eq!(clean(&"y".repeat(MAX_TEXT)).chars().count(), MAX_TEXT);
    }

    #[test]
    fn bit_count_ignores_leading_zeros() {
        assert_eq!(bits(&[0, 0x80, 0]), 16);
        assert_eq!(bits(&[0x01, 0]), 9);
        assert_eq!(bits(&[]), 0);
    }

    #[test]
    fn wildcards_need_two_labels_after_the_star() {
        assert!(covers("*.example.test", "a.example.test"));
        assert!(!covers("*.test", "example.test"));
        assert!(!covers("*.example.test", ".example.test"));
        assert!(covers("example.test.", "example.test"));
    }
}
