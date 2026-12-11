// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.15 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! API response types, shared by the server and the site. Keys follow the API Reference;
//! a value the server cannot know is `null`, never invented, and never left out.

use serde::{Deserialize, Serialize};

/// Anonymiser flags. `tor` (a Tor exit) and `hosting` (a hosting or VPN network's ASN) are
/// the facts the server can check; `proxy` and `vpn` repeat them for older clients.
/// `tor_list_age_h` is the age in hours of the Tor exit list used, `None` when it never
/// loaded (then `tor` is `false` because nothing was checked).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Privacy {
    pub vpn: bool,
    pub proxy: bool,
    #[serde(default)]
    pub tor: bool,
    #[serde(default)]
    pub hosting: bool,
    #[serde(default)]
    pub tor_list_age_h: Option<u64>,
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
    /// Where the city came from: `"geolite2"`, or `"dbip"`, in which case the region and
    /// coordinates came from DB-IP too and the whole place is shown as approximate; `None`
    /// when there is no city.
    #[serde(default)]
    pub city_source: Option<String>,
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
    /// As `IpInfo.city_source`: `"dbip"` marks the whole `location` as approximate.
    #[serde(default)]
    pub city_source: Option<String>,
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
            city_source: None,
        }
    }
}

/// `GET /api/asn/{asn}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsnProfile {
    pub asn: String,
    pub name: String,
    /// Blocks the GeoLite2 ASN database maps to this AS. Not the number of prefixes the
    /// AS announces in BGP: the database splits and merges ranges its own way.
    pub prefixes_v4: u32,
    pub prefixes_v6: u32,
    /// IPv4 addresses in those blocks.
    pub ipv4_addresses: u64,
    /// Prefixes the AS announces in BGP now, from RIPEstat; `None` when RIPEstat did not
    /// answer in time.
    #[serde(default)]
    pub announced_v4: Option<u32>,
    #[serde(default)]
    pub announced_v6: Option<u32>,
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

/// `GET /api/dns/{domain}`: records by type (only asked types are present), the lowest
/// TTL per type, and whether the resolver validated the answer with DNSSEC (AD bit).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DnsReport {
    pub domain: String,
    pub resolver: String,
    #[serde(rename = "A", default)]
    pub a: Vec<String>,
    #[serde(rename = "AAAA", default)]
    pub aaaa: Vec<String>,
    #[serde(rename = "CNAME", default)]
    pub cname: Vec<String>,
    #[serde(rename = "MX", default)]
    pub mx: Vec<String>,
    #[serde(rename = "TXT", default)]
    pub txt: Vec<String>,
    #[serde(rename = "NS", default)]
    pub ns: Vec<String>,
    #[serde(default)]
    /// Lowest TTL per asked type; `None` when the type has no records.
    pub ttl: std::collections::BTreeMap<String, Option<u32>>,
    pub dnssec: Option<bool>,
}

/// One row of `GET /api/resolvers/{domain}`: timed queries from our server.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResolverRow {
    pub name: String,
    pub ip: Option<String>,
    /// Protocols queried, e.g. `["DoH", "DoT"]`.
    pub protocols: Vec<String>,
    /// Each timed query in order; a failed query is `None`.
    pub samples_ms: Vec<Option<f64>>,
    /// Median of the answered samples.
    pub ms: Option<f64>,
    pub answered: bool,
    /// Refuses a name with broken DNSSEC (`dnssec-failed.org`): it validates.
    pub validates: Option<bool>,
    pub answers: Vec<String>,
}

/// One place a domain was resolved from, for the censorship check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Vantage {
    pub name: String,
    /// `server` or `browser`.
    pub place: String,
    /// `answers`, `nxdomain` or `failed`.
    pub outcome: String,
    pub answers: Vec<String>,
    /// The ASN of each answer, where known.
    pub asns: Vec<String>,
    pub ms: Option<f64>,
}

/// Whether the target's website answered HTTPS from our server.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reach {
    pub ok: bool,
    pub status: Option<u16>,
    pub detail: String,
    pub ms: Option<f64>,
}

/// `GET /api/censorship/{domain}`: the server's vantage points and its HTTPS reach.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CensorshipReport {
    pub domain: String,
    pub server: Vec<Vantage>,
    pub reach: Reach,
}

/// One DNS blocklist's answer for an address.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListResult {
    pub name: String,
    pub zone: String,
    /// `listed`, `clean` or `no_answer` (the list did not answer its test entry).
    pub state: String,
    /// `listing` (counted) or `network` (lists whole providers or countries; never counted).
    #[serde(default = "listing_tier")]
    pub tier: String,
}

fn listing_tier() -> String {
    "listing".into()
}

/// `GET /api/blocklist/{ip}`: only `listing` lists that answered are counted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlocklistReport {
    pub ip: String,
    pub lists: Vec<ListResult>,
    pub listed: u32,
    pub answered: u32,
}

/// `POST /api/leak`: the names the browser looks up; valid for two minutes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LeakStart {
    pub token: String,
    pub zone: String,
    pub names: Vec<String>,
}

/// One resolver that looked up the run's names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LeakResolver {
    pub ip: String,
    pub asn: Option<String>,
    pub org: Option<String>,
    pub country_code: Option<String>,
    pub city: Option<String>,
    /// `same_network`, `public`, `other` or `unknown` (see `shared::leak::Kind`).
    pub kind: String,
    /// The public resolver's name when `kind` is `public`.
    pub name: Option<String>,
    /// Queries this resolver sent for the run.
    pub queries: u32,
}

/// `GET /api/leak/{token}`: who asked, classified against the caller's own network.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LeakReport {
    pub token: String,
    /// Queries our DNS listener received for the run.
    pub queries: u32,
    pub resolvers: Vec<LeakResolver>,
    /// Resolvers in another network; `None` when none could be classified.
    pub leaks: Option<u32>,
    /// 0–100, share of classified resolvers in another network.
    pub score: Option<u8>,
}

/// `GET /api/status`: the API's own record. Hours are whole UTC hours in which the API
/// was running; an hour with no record is unknown, not down.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// `hours_up / hours_since_first` in percent; `None` before the first record.
    pub uptime_pct: Option<f64>,
    pub hours_up: u32,
    /// Hours from the first record (within 30 days) to now, inclusive.
    pub hours_since_first: u32,
    /// Resident memory; `None` where the system does not report it.
    pub memory_bytes: Option<u64>,
    /// API requests per second over the last full minute.
    pub requests_per_s: Option<f64>,
    /// 60 bars of 12 hours, oldest first.
    pub bars: Vec<StatusBar>,
}

/// One 12-hour bar of the status timeline.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatusBar {
    /// UTC start, `YYYY-MM-DD HH:00`.
    pub start: String,
    /// Hours with a record.
    pub hours_up: u8,
    /// Hours of this bar since the first record (0 before it).
    pub hours: u8,
}

/// `POST /api/report` body: the report the visitor chose to share, already masked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportCreate {
    /// One of `report::TTLS`.
    pub ttl_s: u32,
    pub report: serde_json::Value,
}

/// A stored report's id and when it expires (RFC 3339, UTC).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportLink {
    pub id: String,
    pub expires: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(v: &serde_json::Value) -> Vec<String> {
        v.as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn list_result_carries_its_tier_and_old_rows_read_as_listings() {
        let old: ListResult =
            serde_json::from_str(r#"{"name":"SpamCop","zone":"bl.spamcop.net","state":"clean"}"#)
                .unwrap();
        assert_eq!(old.tier, "listing");
        let v = serde_json::to_value(ListResult {
            tier: "network".into(),
            ..old
        })
        .unwrap();
        assert_eq!(v["tier"], "network");
    }

    #[test]
    fn status_and_share_shapes() {
        let st = Status::default();
        let v = serde_json::to_value(&st).unwrap();
        assert!(
            v["uptime_pct"].is_null() && v["memory_bytes"].is_null(),
            "{v}"
        );
        assert_eq!(v["bars"], serde_json::json!([]));
        let c: ReportCreate =
            serde_json::from_str(r#"{"ttl_s":900,"report":{"tool":"x"}}"#).unwrap();
        assert_eq!(c.ttl_s, 900);
        let l = serde_json::to_value(ReportLink {
            id: "aZ09bY18cX".into(),
            expires: "2026-12-10T00:00:00Z".into(),
        })
        .unwrap();
        assert_eq!(l["id"], "aZ09bY18cX");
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
            announced_v4: Some(2731),
            announced_v6: None,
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
    #[test]
    fn old_privacy_json_without_the_new_flags_still_parses() {
        let p: Privacy = serde_json::from_str(r#"{"vpn":true,"proxy":false}"#).unwrap();
        assert!(p.vpn && !p.proxy && !p.tor && !p.hosting);
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["tor"], false);
        assert_eq!(v["hosting"], false);
        assert!(v["tor_list_age_h"].is_null(), "{v}");
        assert_eq!(p.tor_list_age_h, None);
    }

    #[test]
    fn tor_list_age_round_trips() {
        let p = Privacy {
            tor: true,
            proxy: true,
            tor_list_age_h: Some(3),
            ..Privacy::default()
        };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["tor_list_age_h"], 3);
        assert_eq!(serde_json::from_value::<Privacy>(v).unwrap(), p);
    }

    #[test]
    fn ping_report_round_trips_and_keeps_null_timings() {
        let r = PingReport {
            target: "example.com".into(),
            ip: "93.184.215.14".into(),
            sent: 5,
            recv: 0,
            loss_pct: 100.0,
            ..Default::default()
        };
        let v = serde_json::to_value(&r).unwrap();
        for k in ["best_ms", "avg_ms", "worst_ms", "stdev_ms"] {
            assert!(v[k].is_null(), "{k}: {v}");
        }
        assert_eq!(v["reached"], false);
        assert_eq!(serde_json::from_value::<PingReport>(v).unwrap(), r);
    }

    #[test]
    fn tls_report_round_trips_with_its_chain() {
        let leaf = TlsCert {
            subject: "CN=example.com".into(),
            issuer: "CN=Example CA".into(),
            sans: vec!["example.com".into(), "*.example.com".into()],
            not_before: "2026-01-01".into(),
            not_after: "2027-01-01".into(),
            serial: "0a:1b".into(),
            signature: "sha256WithRSAEncryption".into(),
            key: "RSA 2048".into(),
        };
        let r = TlsReport {
            host: "example.com".into(),
            ip: "93.184.215.14".into(),
            port: 443,
            protocol: "TLSv1.3".into(),
            cipher: "TLS13_AES_256_GCM_SHA384".into(),
            alpn: None,
            trusted: false,
            trust_error: Some("expired".into()),
            name_matches: true,
            days_left: Some(-3),
            chain: vec![leaf],
        };
        let v = serde_json::to_value(&r).unwrap();
        assert!(v["alpn"].is_null(), "{v}");
        assert_eq!(v["days_left"], -3);
        assert_eq!(v["chain"][0]["sans"][1], "*.example.com");
        assert_eq!(serde_json::from_value::<TlsReport>(v).unwrap(), r);
        let unread = TlsReport {
            days_left: None,
            ..r
        };
        let v = serde_json::to_value(&unread).unwrap();
        assert!(v["days_left"].is_null(), "{v}");
        let mut missing = v.clone();
        missing.as_object_mut().unwrap().remove("days_left");
        assert_eq!(
            serde_json::from_value::<TlsReport>(missing).unwrap(),
            unread
        );
    }

    #[test]
    fn port_report_round_trips_in_request_order() {
        let r = PortReport {
            ip: "203.0.113.7".into(),
            ports: vec![
                PortState {
                    port: 443,
                    state: "open".into(),
                    service: Some("HTTPS".into()),
                },
                PortState {
                    port: 12345,
                    state: "filtered".into(),
                    service: None,
                },
            ],
        };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["ports"][0]["port"], 443);
        assert!(v["ports"][1]["service"].is_null());
        assert_eq!(serde_json::from_value::<PortReport>(v).unwrap(), r);
    }

    #[test]
    fn dns_report_reads_api_json() {
        let j = r#"{"domain":"example.com","resolver":"cloudflare","A":["192.0.2.1"],
            "MX":["10 mx.example.com."],"ttl":{"A":300,"MX":3600},"dnssec":true}"#;
        let r: DnsReport = serde_json::from_str(j).unwrap();
        assert_eq!(r.a, vec!["192.0.2.1"]);
        assert!(r.aaaa.is_empty());
        assert_eq!(r.ttl.get("MX"), Some(&Some(3600)));
        assert_eq!(r.dnssec, Some(true));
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

/// `GET /api/ping/{host}`: the target's own row of a trace from the server. Timings are
/// `None` when the target never replied (`reached == false`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PingReport {
    pub target: String,
    /// The address that was pinged (the name resolved once, by the server).
    pub ip: String,
    pub sent: u32,
    pub recv: u32,
    pub loss_pct: f64,
    pub best_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub worst_ms: Option<f64>,
    pub stdev_ms: Option<f64>,
    pub reached: bool,
}

/// One certificate of a TLS chain, leaf first. Dates are `YYYY-MM-DD`; `sans` only on the leaf.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TlsCert {
    pub subject: String,
    pub issuer: String,
    pub sans: Vec<String>,
    pub not_before: String,
    pub not_after: String,
    pub serial: String,
    pub signature: String,
    pub key: String,
}

/// `GET /api/tls/{host}?port=`: what the server saw when it connected. `days_left` is the
/// leaf's, negative once expired, and `None` when the leaf could not be read; `trusted` is
/// only ever true for a readable leaf.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TlsReport {
    pub host: String,
    pub ip: String,
    pub port: u16,
    pub protocol: String,
    pub cipher: String,
    pub alpn: Option<String>,
    pub trusted: bool,
    pub trust_error: Option<String>,
    pub name_matches: bool,
    #[serde(default)]
    pub days_left: Option<i64>,
    pub chain: Vec<TlsCert>,
}

/// One port of a Port Check: `state` is `open`, `closed` or `filtered`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PortState {
    pub port: u16,
    pub state: String,
    pub service: Option<String>,
}

/// `GET /api/port?ports=`: the visitor's own address and each port, in request order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PortReport {
    pub ip: String,
    pub ports: Vec<PortState>,
}
