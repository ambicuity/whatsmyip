// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! WHOIS over port 43, used only for top-level domains with no RDAP service (.me, .io and
//! others). IANA names the registry's WHOIS server; that server is asked for the domain and
//! the common `Key: value` lines are read. Nothing a visitor types reaches the network except
//! the already validated domain name.

use crate::dns::BoxFut;
use shared::api::Whois;
use shared::validate::{is_public, parse_domain};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Where every lookup starts: IANA answers with the registry's own server.
pub const IANA: &str = "whois.iana.org";
const PORT: u16 = 43;
/// A registry reply is a few kilobytes; anything longer is cut.
const MAX_REPLY: u64 = 256 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Whois43Error {
    /// IANA lists no WHOIS server for the top-level domain.
    NoServer,
    /// The registry answered that the domain is not registered.
    NotFound,
    Upstream,
}

/// One question to one WHOIS server.
pub trait Whois43: Send + Sync {
    fn ask<'a>(
        &'a self,
        server: &'a str,
        query: &'a str,
    ) -> BoxFut<'a, Result<String, Whois43Error>>;
}

/// No network: every question fails. Used in tests and local runs.
pub struct NoWhois43;

impl Whois43 for NoWhois43 {
    fn ask<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Result<String, Whois43Error>> {
        Box::pin(async { Err(Whois43Error::Upstream) })
    }
}

/// TCP to port 43 of a public address, with one timeout for the whole exchange.
pub struct TcpWhois43 {
    timeout: Duration,
}

impl TcpWhois43 {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }

    async fn exchange(server: &str, query: &str) -> Result<String, Whois43Error> {
        let addrs = tokio::net::lookup_host((server, PORT))
            .await
            .map_err(|_| Whois43Error::Upstream)?;
        // Never a private or loopback address, whatever the name resolves to.
        let addr = addrs
            .into_iter()
            .find(|a| is_public(a.ip()))
            .ok_or(Whois43Error::Upstream)?;
        let mut stream = tokio::net::TcpStream::connect(addr)
            .await
            .map_err(|_| Whois43Error::Upstream)?;
        stream
            .write_all(format!("{query}\r\n").as_bytes())
            .await
            .map_err(|_| Whois43Error::Upstream)?;
        let mut reply = Vec::new();
        stream
            .take(MAX_REPLY)
            .read_to_end(&mut reply)
            .await
            .map_err(|_| Whois43Error::Upstream)?;
        Ok(String::from_utf8_lossy(&reply).into_owned())
    }
}

impl Whois43 for TcpWhois43 {
    fn ask<'a>(
        &'a self,
        server: &'a str,
        query: &'a str,
    ) -> BoxFut<'a, Result<String, Whois43Error>> {
        Box::pin(async move {
            tokio::time::timeout(self.timeout, Self::exchange(server, query))
                .await
                .map_err(|_| Whois43Error::Upstream)?
        })
    }
}

/// `Key: value` lines of a WHOIS reply, keys lower-cased, comment and empty lines skipped.
fn fields(text: &str) -> impl Iterator<Item = (String, &str)> {
    text.lines().filter_map(|line| {
        let (key, value) = line.split_once(':')?;
        let (key, value) = (key.trim(), value.trim());
        (!key.is_empty() && !value.is_empty() && !key.starts_with(['%', '#', '>']))
            .then(|| (key.to_ascii_lowercase(), value))
    })
}

/// The registry WHOIS server in IANA's answer for a top-level domain (`whois: host`).
pub fn referral(iana_reply: &str) -> Option<String> {
    let host = fields(iana_reply).find(|(k, _)| k == "whois")?.1;
    parse_domain(host).ok()
}

/// `2010-10-10T21:20:51Z` → `2010-10-10`; other date styles are not guessed at.
fn day(value: &str) -> Option<String> {
    let d = value.get(..10)?;
    let b = d.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    (digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10))
        .then(|| d.to_string())
}

/// `clientDeleteProhibited https://…` → `client delete prohibited`, as RDAP words it.
fn status(value: &str) -> String {
    let code = value.split_whitespace().next().unwrap_or_default();
    let mut out = String::with_capacity(code.len() + 4);
    for c in code.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn says_missing(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "domain not found",
        "no match",
        "not found",
        "no data found",
        "no entries found",
    ]
    .iter()
    .any(|m| t.contains(m))
}

/// The record in a registry's reply, in the shape RDAP lookups return. `None` when the
/// reply says the domain is not registered or carries none of the known lines.
pub fn parse_text(domain: &str, text: &str) -> Option<Whois> {
    let mut w = Whois {
        domain: domain.to_string(),
        ..Whois::default()
    };
    for (key, value) in fields(text) {
        let first = |slot: &mut Option<String>, v: Option<String>| {
            if slot.is_none() {
                *slot = v;
            }
        };
        match key.as_str() {
            "registrar" => first(&mut w.registrar, Some(value.to_string())),
            "creation date" => first(&mut w.created, day(value)),
            "updated date" => first(&mut w.updated, day(value)),
            "registry expiry date" | "registrar registration expiration date" => {
                first(&mut w.expires, day(value));
            }
            "domain status" => w.status.push(status(value)),
            "name server" => w
                .nameservers
                .push(value.trim_end_matches('.').to_ascii_lowercase()),
            "dnssec" => w.dnssec = Some(!value.eq_ignore_ascii_case("unsigned")),
            _ => {}
        }
    }
    w.status.sort();
    w.status.dedup();
    w.nameservers.sort();
    w.nameservers.dedup();
    let empty = w.registrar.is_none() && w.created.is_none() && w.nameservers.is_empty();
    (!empty && !(says_missing(text) && w.created.is_none())).then_some(w)
}

/// How long a referral (a TLD's WHOIS server, or that it has none) is remembered.
pub const REFERRAL_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// Most referrals kept; the oldest goes first. There are about 1,500 top-level domains.
pub const MAX_REFERRALS: usize = 2_000;

/// IANA's answers per top-level domain, so repeated lookups do not ask IANA each time.
/// `Some(None)` from [`Referrals::get`] means IANA lists no WHOIS server for it.
#[derive(Default)]
pub struct Referrals(
    std::sync::Mutex<std::collections::HashMap<String, (Option<String>, Instant)>>,
);

impl Referrals {
    pub fn get(&self, tld: &str, now: Instant) -> Option<Option<String>> {
        let map = self.0.lock().ok()?;
        let (server, at) = map.get(tld)?;
        (now.saturating_duration_since(*at) < REFERRAL_TTL).then(|| server.clone())
    }

    pub fn put(&self, tld: &str, server: Option<String>, now: Instant) {
        let Ok(mut map) = self.0.lock() else {
            return;
        };
        if map.len() >= MAX_REFERRALS && !map.contains_key(tld) {
            let oldest = map
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                map.remove(&k);
            }
        }
        map.insert(tld.to_string(), (server, now));
    }

    pub fn len(&self) -> usize {
        self.0.lock().map_or(0, |m| m.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The registry's WHOIS server for `tld`, from the cache or from IANA. A failed question is
/// not remembered.
async fn server_for(
    net: &dyn Whois43,
    refs: &Referrals,
    tld: &str,
) -> Result<String, Whois43Error> {
    let known = refs.get(tld, Instant::now());
    let server = match known {
        Some(server) => server,
        None => {
            let server = referral(&net.ask(IANA, tld).await?);
            refs.put(tld, server.clone(), Instant::now());
            server
        }
    };
    server.ok_or(Whois43Error::NoServer)
}

/// Asks IANA (or the cache) for the registry's server, then that server for `domain`.
pub async fn lookup(
    net: &dyn Whois43,
    refs: &Referrals,
    domain: &str,
) -> Result<Whois, Whois43Error> {
    let domain = domain.to_ascii_lowercase();
    let tld = domain.rsplit('.').next().unwrap_or_default();
    let server = server_for(net, refs, tld).await?;
    let reply = net.ask(&server, &domain).await?;
    parse_text(&domain, &reply).ok_or(Whois43Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "This domain is protected by the Registry Lock service.\n\n\
Domain Name: proton.me\nRegistrar WHOIS Server: whois.markmonitor.com\n\
Updated Date: 2026-09-13T10:44:56Z\nCreation Date: 2010-10-10T21:20:51Z\n\
Registry Expiry Date: 2028-10-10T21:20:51Z\nRegistrar: MarkMonitor Inc.\n\
Domain Status: clientDeleteProhibited https://icann.org/epp#clientDeleteProhibited\n\
Domain Status: serverUpdateProhibited https://icann.org/epp#serverUpdateProhibited\n\
Registrant Organization: Proton AG\nName Server: NS2.PROTON.ME\nName Server: ns1.proton.me.\n\
DNSSEC: signedDelegation\n>>> Last update of WHOIS database: 2026-12-10T19:14:17Z <<<\n";

    struct Fake(
        Vec<(
            &'static str,
            &'static str,
            Result<&'static str, Whois43Error>,
        )>,
    );

    impl Whois43 for Fake {
        fn ask<'a>(
            &'a self,
            server: &'a str,
            query: &'a str,
        ) -> BoxFut<'a, Result<String, Whois43Error>> {
            Box::pin(async move {
                let hit = self.0.iter().find(|(s, q, _)| *s == server && *q == query);
                match hit {
                    Some((_, _, Ok(text))) => Ok((*text).to_string()),
                    Some((_, _, Err(_))) | None => Err(Whois43Error::Upstream),
                }
            })
        }
    }

    #[test]
    fn reads_the_registry_lines_in_the_rdap_shape() {
        let w = parse_text("proton.me", ME).unwrap();
        assert_eq!(w.registrar.as_deref(), Some("MarkMonitor Inc."));
        assert_eq!(w.created.as_deref(), Some("2010-10-10"));
        assert_eq!(w.updated.as_deref(), Some("2026-09-13"));
        assert_eq!(w.expires.as_deref(), Some("2028-10-10"));
        assert_eq!(
            w.status,
            ["client delete prohibited", "server update prohibited"]
        );
        assert_eq!(w.nameservers, ["ns1.proton.me", "ns2.proton.me"]);
        assert_eq!(w.dnssec, Some(true));
        assert_eq!(
            w.registrant, None,
            "the registry redacts it; nothing is guessed"
        );
    }

    #[test]
    fn an_unregistered_or_empty_reply_is_no_record() {
        assert_eq!(
            parse_text("nope.me", "Domain not found.\n>>> Last update: x <<<\n"),
            None
        );
        assert_eq!(parse_text("nope.io", "% rate limit exceeded\n"), None);
        assert_eq!(
            parse_text("x.me", "Creation Date: 10 Oct 2010\n"),
            None,
            "unknown date style"
        );
    }

    #[test]
    fn referral_is_a_valid_host_name_only() {
        assert_eq!(
            referral("% IANA\n\ndomain:       ME\nwhois:        whois.nic.me\n").as_deref(),
            Some("whois.nic.me")
        );
        assert_eq!(referral("domain: ZZ\nstatus: ACTIVE\n"), None);
        assert_eq!(referral("whois: 127.0.0.1\n"), None);
        assert_eq!(referral("whois: evil host; rm\n"), None);
    }

    #[tokio::test]
    async fn lookup_follows_iana_to_the_registry() {
        let net = Fake(vec![
            (IANA, "me", Ok("whois:        whois.nic.me\n")),
            ("whois.nic.me", "proton.me", Ok(ME)),
            ("whois.nic.me", "nope.me", Ok("Domain not found.\n")),
            (IANA, "zz", Ok("domain: ZZ\n")),
        ]);
        assert_eq!(
            lookup(&net, &cache(), "proton.me")
                .await
                .unwrap()
                .created
                .as_deref(),
            Some("2010-10-10")
        );
        assert_eq!(
            lookup(&net, &cache(), "nope.me").await,
            Err(Whois43Error::NotFound)
        );
        assert_eq!(
            lookup(&net, &cache(), "a.zz").await,
            Err(Whois43Error::NoServer)
        );
        assert_eq!(
            lookup(&net, &cache(), "a.down").await,
            Err(Whois43Error::Upstream)
        );
    }

    fn cache() -> Referrals {
        Referrals::default()
    }

    /// Counts the questions put to IANA.
    struct Counting(Fake, std::sync::atomic::AtomicUsize);

    impl Whois43 for Counting {
        fn ask<'a>(
            &'a self,
            server: &'a str,
            query: &'a str,
        ) -> BoxFut<'a, Result<String, Whois43Error>> {
            if server == IANA {
                self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            self.0.ask(server, query)
        }
    }

    fn iana_calls(c: &Counting) -> usize {
        c.1.load(std::sync::atomic::Ordering::SeqCst)
    }

    #[tokio::test]
    async fn iana_is_asked_once_per_top_level_domain() {
        let net = Counting(
            Fake(vec![
                (IANA, "me", Ok("whois:        whois.nic.me\n")),
                ("whois.nic.me", "proton.me", Ok(ME)),
                (IANA, "zz", Ok("domain: ZZ\n")),
            ]),
            Default::default(),
        );
        let refs = cache();
        for _ in 0..3 {
            assert!(lookup(&net, &refs, "proton.me").await.is_ok());
            assert!(lookup(&net, &refs, "PROTON.ME").await.is_ok());
        }
        assert_eq!(iana_calls(&net), 1, "the referral is remembered");
        for _ in 0..3 {
            assert_eq!(
                lookup(&net, &refs, "a.zz").await,
                Err(Whois43Error::NoServer)
            );
        }
        assert_eq!(iana_calls(&net), 2, "\"none\" is remembered too");
        assert_eq!(
            lookup(&net, &refs, "a.down").await,
            Err(Whois43Error::Upstream)
        );
        assert_eq!(
            lookup(&net, &refs, "a.down").await,
            Err(Whois43Error::Upstream)
        );
        assert_eq!(iana_calls(&net), 4, "a failed question is not remembered");
    }

    #[test]
    fn referrals_expire_after_a_day_and_stay_bounded() {
        let refs = cache();
        let t0 = std::time::Instant::now();
        refs.put("me", Some("whois.nic.me".into()), t0);
        assert_eq!(
            refs.get("me", t0 + REFERRAL_TTL / 2),
            Some(Some("whois.nic.me".into()))
        );
        assert_eq!(
            refs.get("me", t0 + REFERRAL_TTL),
            None,
            "24 h later it is asked again"
        );
        for i in 0..MAX_REFERRALS + 50 {
            let at = t0 + Duration::from_millis(i as u64);
            refs.put(&format!("t{i}"), None, at);
        }
        assert_eq!(refs.len(), MAX_REFERRALS);
        let last = t0 + Duration::from_millis((MAX_REFERRALS + 49) as u64);
        assert_eq!(
            refs.get(&format!("t{}", MAX_REFERRALS + 49), last),
            Some(None)
        );
        assert_eq!(refs.get("t0", last), None, "the oldest went first");
    }
}
