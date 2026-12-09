// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Whois over RDAP: the registry is found from IANA's bootstrap list, the reply is
//! reduced to registrar, dates, status and name servers.

use crate::dns::BoxFut;
use serde_json::Value;
use shared::api::Whois;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// IANA's list of RDAP servers per top-level domain.
pub const BOOTSTRAP_URL: &str = "https://data.iana.org/rdap/dns.json";
/// How long the bootstrap list is reused.
const BOOTSTRAP_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// Largest registry reply read.
const MAX_REPLY: usize = 1024 * 1024;
/// Most redirects followed (https only).
const MAX_REDIRECTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RdapError {
    /// The registry has no record of the domain.
    NotFound,
    /// No RDAP server is listed for the top-level domain.
    NoServer,
    /// The registry or IANA failed, timed out or sent junk.
    Upstream,
}

pub trait Rdap: Send + Sync {
    /// The registry's RDAP JSON for `domain` (already validated and lower-cased).
    fn domain<'a>(&'a self, domain: &'a str) -> BoxFut<'a, Result<Value, RdapError>>;
}

/// Used when no client is configured: every lookup fails as upstream.
pub struct NoRdap;

impl Rdap for NoRdap {
    fn domain<'a>(&'a self, _: &'a str) -> BoxFut<'a, Result<Value, RdapError>> {
        Box::pin(async { Err(RdapError::Upstream) })
    }
}

fn day(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let d = s.get(..10)?;
    let ok = d.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    });
    ok.then(|| d.to_string())
}

fn registrar(v: &Value) -> Option<String> {
    let entities = v.get("entities")?.as_array()?;
    let reg = entities.iter().find(|e| {
        e.get("roles")
            .and_then(Value::as_array)
            .is_some_and(|r| r.iter().any(|x| x == "registrar"))
    })?;
    let card = reg.get("vcardArray")?.get(1)?.as_array()?;
    let name = card.iter().find(|f| f.get(0).is_some_and(|k| k == "fn"))?;
    name.get(3)?.as_str().map(str::to_string)
}

/// The registrant's vCard name; "Redacted for privacy" when the entity has none.
fn registrant(v: &Value) -> Option<String> {
    let entity = v.get("entities")?.as_array()?.iter().find(|e| {
        e.get("roles")
            .and_then(Value::as_array)
            .is_some_and(|r| r.iter().any(|x| x == "registrant"))
    })?;
    let name = entity
        .pointer("/vcardArray/1")
        .and_then(Value::as_array)
        .and_then(|card| card.iter().find(|p| p.get(0).is_some_and(|k| k == "fn")))
        .and_then(|p| p.get(3)?.as_str())
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.to_ascii_uppercase().contains("REDACTED"));
    Some(name.map_or_else(|| REDACTED.to_string(), str::to_string))
}

const REDACTED: &str = "Redacted for privacy";

fn event(v: &Value, action: &str) -> Option<String> {
    let events = v.get("events")?.as_array()?;
    let e = events
        .iter()
        .find(|e| e.get("eventAction").is_some_and(|a| a == action))?;
    day(e.get("eventDate")?)
}

fn strings(v: &Value, key: &str, inner: Option<&str>) -> Vec<String> {
    let Some(items) = v.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|i| match inner {
            Some(k) => i.get(k)?.as_str(),
            None => i.as_str(),
        })
        .map(str::to_string)
        .collect()
}

/// The parts of an RDAP domain reply the API shows; anything missing stays empty.
pub fn parse_whois(domain: &str, v: &Value) -> Whois {
    Whois {
        domain: domain.to_string(),
        registrar: registrar(v),
        created: event(v, "registration"),
        updated: event(v, "last changed"),
        expires: event(v, "expiration"),
        status: strings(v, "status", None),
        nameservers: strings(v, "nameservers", Some("ldhName"))
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect(),
        dnssec: v
            .pointer("/secureDNS/delegationSigned")
            .and_then(Value::as_bool),
        registrant: registrant(v),
    }
}

/// `(suffix, https base URL ending in '/')` pairs from IANA's `dns.json`.
pub fn parse_bootstrap(v: &Value) -> Table {
    let Some(services) = v.get("services").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut table = Vec::new();
    for service in services {
        let (Some(tlds), Some(urls)) = (
            service.get(0).and_then(Value::as_array),
            service.get(1).and_then(Value::as_array),
        ) else {
            continue;
        };
        let Some(base) = urls
            .iter()
            .filter_map(Value::as_str)
            .find(|u| u.starts_with("https://"))
        else {
            continue;
        };
        let base = if base.ends_with('/') {
            base.to_string()
        } else {
            format!("{base}/")
        };
        for tld in tlds.iter().filter_map(Value::as_str) {
            table.push((tld.to_ascii_lowercase(), base.clone()));
        }
    }
    table
}

/// The server for the longest listed suffix of `domain`.
pub fn server_for(table: &[(String, String)], domain: &str) -> Option<String> {
    table
        .iter()
        .filter(|(suffix, _)| domain.ends_with(&format!(".{suffix}")))
        .max_by_key(|(suffix, _)| suffix.len())
        .map(|(_, base)| base.clone())
}

/// `(suffix, base URL)` rows from IANA's bootstrap list.
type Table = Vec<(String, String)>;

/// The real client.
pub struct ReqwestRdap {
    client: reqwest::Client,
    bootstrap_url: String,
    table: Mutex<Option<(Instant, Table)>>,
}

impl ReqwestRdap {
    pub fn new(timeout: Duration) -> Result<ReqwestRdap, reqwest::Error> {
        let policy = reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() >= MAX_REDIRECTS || a.url().scheme() != "https" {
                a.stop()
            } else {
                a.follow()
            }
        });
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .redirect(policy)
            .https_only(true)
            .user_agent(concat!("whatsmyip-api/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(ReqwestRdap {
            client,
            bootstrap_url: BOOTSTRAP_URL.into(),
            table: Mutex::new(None),
        })
    }

    async fn get_json(&self, url: &str, accept: &str) -> Result<Value, RdapError> {
        let mut res = self
            .client
            .get(url)
            .header("Accept", accept)
            .send()
            .await
            .map_err(|_| RdapError::Upstream)?;
        if res.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(RdapError::NotFound);
        }
        if !res.status().is_success() {
            return Err(RdapError::Upstream);
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|_| RdapError::Upstream)? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_REPLY {
                return Err(RdapError::Upstream);
            }
        }
        serde_json::from_slice(&body).map_err(|_| RdapError::Upstream)
    }

    async fn table(&self) -> Result<Table, RdapError> {
        if let Ok(guard) = self.table.lock()
            && let Some((at, t)) = guard.as_ref()
            && at.elapsed() < BOOTSTRAP_TTL
        {
            return Ok(t.clone());
        }
        let fresh = parse_bootstrap(
            &self
                .get_json(&self.bootstrap_url, "application/json")
                .await?,
        );
        if fresh.is_empty() {
            return Err(RdapError::Upstream);
        }
        if let Ok(mut guard) = self.table.lock() {
            *guard = Some((Instant::now(), fresh.clone()));
        }
        Ok(fresh)
    }
}

impl Rdap for ReqwestRdap {
    fn domain<'a>(&'a self, domain: &'a str) -> BoxFut<'a, Result<Value, RdapError>> {
        Box::pin(async move {
            let base = server_for(&self.table().await?, domain).ok_or(RdapError::NoServer)?;
            self.get_json(&format!("{base}domain/{domain}"), "application/rdap+json")
                .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_reads_registrar_dates_status_ns() {
        let v: Value =
            serde_json::from_str(include_str!("../tests/data/rdap-example-com.json")).unwrap();
        let w = parse_whois("example.com", &v);
        assert_eq!(
            w.registrar.as_deref(),
            Some("RESERVED-Internet Assigned Numbers Authority")
        );
        assert_eq!(w.created.as_deref(), Some("1995-08-14"));
        assert_eq!(w.updated.as_deref(), Some("2026-08-14"));
        assert_eq!(w.expires.as_deref(), Some("2027-08-13"));
        assert_eq!(w.status.len(), 3);
        assert_eq!(
            w.nameservers,
            ["elliott.ns.cloudflare.com", "hera.ns.cloudflare.com"]
        );
    }

    #[test]
    fn parse_reads_dnssec_and_registrant() {
        let signed = serde_json::json!({
            "secureDNS": { "delegationSigned": true },
            "entities": [{ "roles": ["registrant"], "vcardArray": ["vcard", [["version", {}, "text", "4.0"]]] }]
        });
        let w = parse_whois("a.example", &signed);
        assert_eq!(w.dnssec, Some(true));
        assert_eq!(w.registrant.as_deref(), Some("Redacted for privacy"));
        let named = serde_json::json!({
            "secureDNS": { "delegationSigned": false },
            "entities": [{ "roles": ["registrant"], "vcardArray": ["vcard", [["fn", {}, "text", "Example Org"]]] }]
        });
        let w = parse_whois("a.example", &named);
        assert_eq!(w.dnssec, Some(false));
        assert_eq!(w.registrant.as_deref(), Some("Example Org"));
    }

    #[test]
    fn parse_tolerates_missing_parts() {
        let v: Value =
            serde_json::from_str(include_str!("../tests/data/rdap-minimal.json")).unwrap();
        let w = parse_whois("example.org", &v);
        assert_eq!(w.domain, "example.org");
        assert!(w.registrar.is_none() && w.expires.is_none() && w.created.is_none());
        assert!(w.status.is_empty() && w.nameservers.is_empty());
        let w = parse_whois("x.org", &json!([1, 2]));
        assert!(w.registrar.is_none());
    }

    #[test]
    fn bootstrap_picks_longest_matching_suffix() {
        let boot = json!({"services": [
            [["uk"], ["https://rdap.nominet.uk/uk/"]],
            [["co.uk"], ["http://plain.example/", "https://co.example/rdap"]],
            [["com", "net"], ["https://rdap.verisign.com/com/v1/"]]
        ]});
        let table = parse_bootstrap(&boot);
        assert_eq!(
            server_for(&table, "shop.co.uk").as_deref(),
            Some("https://co.example/rdap/")
        );
        assert_eq!(
            server_for(&table, "bbc.uk").as_deref(),
            Some("https://rdap.nominet.uk/uk/")
        );
        assert_eq!(
            server_for(&table, "example.net").as_deref(),
            Some("https://rdap.verisign.com/com/v1/")
        );
        assert_eq!(server_for(&table, "example.zz"), None);
        assert_eq!(server_for(&table, "notcom"), None);
    }
}
