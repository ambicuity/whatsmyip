// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! API response types, shared by the server and the site. Keys follow the API Reference;
//! a value the server cannot know is `null`, never invented, and never left out.

use serde::{Deserialize, Serialize};

/// VPN / proxy flags. GeoLite2 carries no anonymiser data, so the server sends `null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Privacy {
    pub vpn: bool,
    pub proxy: bool,
}

/// `GET /api/ip` and `GET /api/ip/{ip}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IpInfo {
    pub ip: String,
    pub ipv6: Option<String>,
    /// `AS13335 (Cloudflare, Inc.)`.
    pub asn: Option<String>,
    pub asn_number: Option<u32>,
    pub org: Option<String>,
    /// `City, Region, CC` from whichever parts are known.
    pub location: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub timezone: Option<String>,
    pub privacy: Option<Privacy>,
    pub latency_ms: Option<u32>,
}

impl IpInfo {
    /// An answer that knows only the address.
    pub fn new(ip: String) -> Self {
        Self {
            ip,
            ..Self::default()
        }
    }
}

/// One line of `POST /api/bulk`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulkItem {
    pub ip: String,
    /// ISO country code.
    pub country: Option<String>,
    pub asn: Option<String>,
    pub location: Option<String>,
    pub error: Option<String>,
    /// Network name from the ASN record.
    pub org: Option<String>,
    /// The GeoLite2 network that holds the address, e.g. `81.2.69.128/26`.
    pub network: Option<String>,
}

impl BulkItem {
    pub fn failed(ip: String, error: String) -> Self {
        Self {
            ip,
            country: None,
            asn: None,
            location: None,
            error: Some(error),
            org: None,
            network: None,
        }
    }
}

/// `GET /api/asn/{asn}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsnProfile {
    pub asn: String,
    pub name: String,
    pub prefixes_v4: u32,
    pub prefixes_v6: u32,
    /// IPv4 addresses in the announced prefixes.
    pub ipv4_addresses: u64,
}

/// `GET /api/whois/{domain}`; dates are `YYYY-MM-DD`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Whois {
    pub domain: String,
    pub registrar: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub expires: Option<String>,
    pub status: Vec<String>,
    pub nameservers: Vec<String>,
    /// RDAP `secureDNS.delegationSigned`.
    pub dnssec: Option<bool>,
    /// Registrant name, or "Redacted for privacy" when the registry hides it.
    pub registrant: Option<String>,
}

impl Whois {
    pub fn new(domain: String) -> Self {
        Self {
            domain,
            ..Self::default()
        }
    }
}

/// `GET /api/mac/{mac}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacVendor {
    pub mac: String,
    pub prefix: String,
    pub vendor: String,
    /// Organisation address from the IEEE registry.
    pub address: Option<String>,
}

/// `GET /api/headers`: request headers as received, `[name, value]` pairs in order,
/// without secrets or forwarding headers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeaderEcho {
    pub headers: Vec<(String, String)>,
}

/// `(code, message)` from the API's uniform error body
/// `{"error":{"code":"…","message":"…"}}`; `None` for anything else.
pub fn parse_error(body: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let e = v.get("error")?;
    let text = |k: &str| e.get(k)?.as_str().map(str::to_string);
    Some((text("code")?, text("message")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(v: &serde_json::Value) -> Vec<String> {
        v.as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn header_echo_shape() {
        let e = HeaderEcho {
            headers: vec![("host".into(), "example.com".into())],
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v, serde_json::json!({"headers": [["host", "example.com"]]}));
        let back: HeaderEcho = serde_json::from_value(v).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn new_fields_serialize_as_null_when_unknown() {
        let b = serde_json::to_value(BulkItem::failed("x".into(), "bad".into())).unwrap();
        assert!(b["org"].is_null() && b["network"].is_null());
        let w = serde_json::to_value(Whois::new("a.example".into())).unwrap();
        assert!(w["dnssec"].is_null() && w["registrant"].is_null());
    }

    #[test]
    fn empty_ip_info_keeps_every_reference_key() {
        let v = serde_json::to_value(IpInfo::new("203.0.113.1".into())).unwrap();
        for k in [
            "ip",
            "ipv6",
            "asn",
            "location",
            "lat",
            "lng",
            "timezone",
            "privacy",
            "latency_ms",
        ] {
            assert!(keys(&v).contains(&k.to_string()), "{k}");
        }
        assert!(v["privacy"].is_null() && v["latency_ms"].is_null());
    }

    #[test]
    fn other_shapes_keep_their_reference_keys() {
        let bulk = serde_json::to_value(BulkItem::failed("x".into(), "bad".into())).unwrap();
        assert_eq!(bulk["ip"], "x");
        assert!(bulk["country"].is_null());
        let asn = serde_json::to_value(AsnProfile {
            asn: "AS13335".into(),
            name: "CLOUDFLARENET".into(),
            prefixes_v4: 1,
            prefixes_v6: 0,
            ipv4_addresses: 256,
        })
        .unwrap();
        assert_eq!(asn["prefixes_v4"], 1);
        let whois = serde_json::to_value(Whois::new("example.com".into())).unwrap();
        for k in [
            "registrar",
            "expires",
            "created",
            "updated",
            "status",
            "nameservers",
        ] {
            assert!(keys(&whois).contains(&k.to_string()), "{k}");
        }
    }

    #[test]
    fn parse_error_reads_code_and_message() {
        let body = r#"{"error":{"code":"rate_limited","message":"Slow down"}}"#;
        assert_eq!(
            parse_error(body),
            Some(("rate_limited".into(), "Slow down".into()))
        );
    }

    #[test]
    fn parse_error_none_for_html_or_garbage() {
        for body in [
            "<html>404</html>",
            "",
            "{}",
            r#"{"error":"x"}"#,
            r#"{"error":{"code":1}}"#,
        ] {
            assert_eq!(parse_error(body), None, "{body}");
        }
    }
}

/// One hop of `GET /api/mtr/{host}`. Times are ms; all `None` when the hop never answered.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MtrHop {
    pub n: u8,
    pub ip: Option<String>,
    /// Reverse DNS name, as `mtr` resolved it.
    pub host: Option<String>,
    /// `AS13335` form.
    pub asn: Option<String>,
    pub org: Option<String>,
    pub loss_pct: f64,
    pub sent: u32,
    pub recv: u32,
    pub best_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    pub stdev_ms: Option<f64>,
    pub city: Option<String>,
    pub country_code: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

/// `GET /api/mtr/{host}`: a trace from the server. `hops`, `loss_pct` and `avg_ms` are the
/// API Reference's keys; the last two are the final hop's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MtrReport {
    pub target: String,
    /// The address that was traced (the name resolved once, by the server).
    pub ip: String,
    pub packets: u16,
    pub hops: u16,
    pub loss_pct: f64,
    pub avg_ms: Option<f64>,
    /// Whether the final hop is the target itself.
    pub reached: bool,
    pub route: Vec<MtrHop>,
}
