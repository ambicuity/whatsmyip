// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/whois/{domain}` against a fake RDAP client (no network in tests).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::dns::BoxFut;
use api::rdap::{Rdap, RdapError};
use axum::http::StatusCode;
use common::{get, json};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

const EXAMPLE: &str = include_str!("data/rdap-example-com.json");

enum Reply {
    Record,
    Missing,
    NoServer,
    Fail,
    Slow,
}

struct FakeRdap(Reply);

impl Rdap for FakeRdap {
    fn domain<'a>(&'a self, _: &'a str) -> BoxFut<'a, Result<Value, RdapError>> {
        Box::pin(async move {
            match self.0 {
                Reply::Record => Ok(serde_json::from_str(EXAMPLE).unwrap()),
                Reply::Missing => Err(RdapError::NotFound),
                Reply::NoServer => Err(RdapError::NoServer),
                Reply::Fail => Err(RdapError::Upstream),
                Reply::Slow => {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    Err(RdapError::Upstream)
                }
            }
        })
    }
}

fn with(reply: Reply) -> State {
    State {
        rdap: Arc::new(FakeRdap(reply)),
        whois43: Arc::new(FakeWhois43),
        upstream_timeout: Duration::from_millis(50),
        ..common::state()
    }
}

#[tokio::test]
async fn whois_shape_matches_reference() {
    let (status, _, body) = get(with(Reply::Record), "/api/whois/Example.com", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["domain"], "example.com");
    assert_eq!(
        v["registrar"],
        "RESERVED-Internet Assigned Numbers Authority"
    );
    assert_eq!(v["expires"], "2027-08-13");
    assert_eq!(v["created"], "1995-08-14");
    assert_eq!(v["nameservers"][0], "elliott.ns.cloudflare.com");
}

#[tokio::test]
async fn unknown_domain_or_tld_is_404() {
    for (reply, needle) in [(Reply::Missing, "example.com"), (Reply::NoServer, ".com")] {
        let (status, _, body) = get(with(reply), "/api/whois/example.com", &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let v = json(&body);
        assert_eq!(v["error"]["code"], "not_found");
        assert!(v["error"]["message"].as_str().unwrap().contains(needle));
    }
}

#[tokio::test]
async fn registry_failure_or_timeout_is_503() {
    for reply in [Reply::Fail, Reply::Slow] {
        let started = std::time::Instant::now();
        let (status, _, body) = get(with(reply), "/api/whois/example.com", &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(json(&body)["error"]["code"], "upstream_unavailable");
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}

#[tokio::test]
async fn invalid_domain_is_400() {
    for d in ["localhost", "1.2.3.4", "a..b"] {
        let (status, _, _) = get(with(Reply::Record), &format!("/api/whois/{d}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{d}");
    }
}

#[tokio::test]
async fn whois_keeps_new_keys_when_unknown() {
    let (_, _, body) = get(with(Reply::Record), "/api/whois/example.com", &[]).await;
    let v = json(&body);
    assert!(v.get("dnssec").is_some() && v["dnssec"].is_null());
    assert!(v.get("registrant").is_some() && v["registrant"].is_null());
}

struct FakeWhois43;

impl api::whois43::Whois43 for FakeWhois43 {
    fn ask<'a>(
        &'a self,
        server: &'a str,
        query: &'a str,
    ) -> BoxFut<'a, Result<String, api::whois43::Whois43Error>> {
        Box::pin(async move {
            match (server, query) {
                ("whois.iana.org", "me") => Ok("whois:        whois.nic.me\n".to_string()),
                ("whois.iana.org", _) => Ok("status: ACTIVE\n".to_string()),
                ("whois.nic.me", "proton.me") => Ok("Creation Date: 2010-10-10T21:20:51Z\n\
Registrar: MarkMonitor Inc.\nName Server: ns1.proton.me\n"
                    .to_string()),
                _ => Ok("Domain not found.\n".to_string()),
            }
        })
    }
}

#[tokio::test]
async fn tld_without_rdap_is_answered_from_the_registry_whois_server() {
    let st = with(Reply::NoServer);
    let (status, _, body) = get(st.clone(), "/api/whois/proton.me", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["domain"], "proton.me");
    assert_eq!(v["created"], "2010-10-10");
    assert_eq!(v["registrar"], "MarkMonitor Inc.");
    assert_eq!(v["nameservers"][0], "ns1.proton.me");
    let (status, _, _) = get(st.clone(), "/api/whois/free-name-zz9.me", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, body) = get(st, "/api/whois/a.zz", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

/// Never answers: the port-43 fallback stays running until the test ends it.
struct StallWhois43(Arc<std::sync::atomic::AtomicUsize>);

impl api::whois43::Whois43 for StallWhois43 {
    fn ask<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<String, api::whois43::Whois43Error>> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn one_port_43_lookup_per_visitor_at_a_time() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let st = State {
        whois43: Arc::new(StallWhois43(asked.clone())),
        upstream_timeout: Duration::from_secs(30),
        ..with(Reply::NoServer)
    };
    let me = [("x-forwarded-for", "203.0.113.20")];
    let first = {
        let st = st.clone();
        tokio::spawn(async move { get(st, "/api/whois/proton.me", &me).await })
    };
    for _ in 0..400 {
        if asked.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (status, _, body) = get(st.clone(), "/api/whois/other.me", &me).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body.contains("already running"), "{body}");
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    // RDAP answers are not held back by the claim.
    let rdap = State {
        rdap: Arc::new(FakeRdap(Reply::Record)),
        ..st.clone()
    };
    let (status, _, _) = get(rdap, "/api/whois/example.com", &me).await;
    assert_eq!(status, StatusCode::OK);
    first.abort();
    let _ = first.await;
    let done = State {
        whois43: Arc::new(FakeWhois43),
        ..st
    };
    let (status, _, body) = get(done, "/api/whois/proton.me", &me).await;
    assert_eq!(status, StatusCode::OK, "the claim came back: {body}");
}
