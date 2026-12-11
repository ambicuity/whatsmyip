// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `/`, `/ip`, `/json`, `/api/ip`, `/api/ip/{ip}` and `/api/bulk`, and the Tor and
//! hosting-network flags in `privacy`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{PEER, get, json, send, state};

const LONDON: &str = "81.2.69.142";
const CURL: (&str, &str) = ("User-Agent", "curl/8.7.1");

async fn bulk(body: &str, query: &str) -> (StatusCode, String) {
    let req = Request::post(format!("/api/bulk{query}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let (status, _, body) = send(state(), req, PEER).await;
    (status, body)
}

#[tokio::test]
async fn curl_gets_plain_ip() {
    for path in ["/ip", "/"] {
        let (status, h, body) = get(state(), path, &[CURL, ("X-Forwarded-For", LONDON)]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(
            h["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/plain")
        );
        assert_eq!(body, format!("{LONDON}\n"));
    }
}

#[tokio::test]
async fn api_ip_shape_matches_reference() {
    for path in ["/api/ip", "/json"] {
        let (status, _, body) = get(state(), path, &[("X-Forwarded-For", LONDON)]).await;
        assert_eq!(status, StatusCode::OK);
        let v = json(&body);
        for k in [
            "ip",
            "ipv6",
            "asn",
            "location",
            "city",
            "city_source",
            "lat",
            "lng",
            "timezone",
            "privacy",
            "latency_ms",
        ] {
            assert!(v.get(k).is_some(), "{path} missing {k}");
        }
        assert_eq!(v["ip"], LONDON);
        assert_eq!(v["location"], "London, ENG, GB");
        assert_eq!(v["city_source"], "geolite2");
        assert!(v["ipv6"].is_null() && v["privacy"].is_null() && v["latency_ms"].is_null());
    }
}

#[tokio::test]
async fn ipv6_client_is_reported_in_both_fields() {
    let (_, _, body) = get(state(), "/api/ip", &[("X-Forwarded-For", "2001:4860:1::1")]).await;
    let v = json(&body);
    assert_eq!(v["ip"], "2001:4860:1::1");
    assert_eq!(v["ipv6"], "2001:4860:1::1");
}

#[tokio::test]
async fn private_client_still_gets_an_answer() {
    let (status, _, body) = get(state(), "/api/ip", &[("X-Forwarded-For", "192.168.1.5")]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["ip"], "192.168.1.5");
    assert!(v["location"].is_null());
}

#[tokio::test]
async fn curl_api_ip_is_text_unless_json_asked() {
    let (_, _, body) = get(state(), "/api/ip", &[CURL, ("X-Forwarded-For", LONDON)]).await;
    assert!(body.starts_with(&format!("ip: {LONDON}\n")), "{body}");
    assert!(body.contains("privacy: not available\n"));
    let h = [
        CURL,
        ("X-Forwarded-For", LONDON),
        ("Accept", "application/json"),
    ];
    let (_, _, body) = get(state(), "/api/ip", &h).await;
    assert_eq!(json(&body)["ip"], LONDON);
}

#[tokio::test]
async fn fields_param_limits_output() {
    let (_, _, body) = get(
        state(),
        "/api/ip?fields=ip,asn",
        &[("X-Forwarded-For", "1.128.0.1")],
    )
    .await;
    let v = json(&body);
    assert_eq!(v.as_object().unwrap().len(), 2);
    assert_eq!(v["asn"], "AS1221 (Telstra Pty Ltd)");
}

#[tokio::test]
async fn lookup_any_ip() {
    let (status, _, body) = get(state(), "/api/ip/81.2.69.142", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v["ip"], LONDON);
    assert_eq!(v["country_code"], "GB");
    assert!(v.get("asn").is_some() && v.get("location").is_some());
}

#[tokio::test]
async fn private_target_refused_400() {
    for ip in ["10.0.0.1", "::ffff:127.0.0.1", "nope"] {
        let (status, _, body) = get(state(), &format!("/api/ip/{ip}"), &[]).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{ip}");
        assert_eq!(json(&body)["error"]["code"], "invalid_input");
    }
}

#[tokio::test]
async fn bulk_matches_reference_shape() {
    let (status, body) = bulk("1.128.0.1\n81.2.69.142\n", "").await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v[0]["ip"], "1.128.0.1");
    assert_eq!(v[0]["asn"], "AS1221 (Telstra Pty Ltd)");
    assert_eq!(v[1]["country"], "GB");
    assert!(v[1]["error"].is_null());
}

#[tokio::test]
async fn bulk_edge_cases() {
    let (status, body) = bulk("81.2.69.142\r\n\r\n  81.2.69.142  \n\nnope\n10.0.0.1\n", "").await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    let items = v.as_array().unwrap();
    assert_eq!(items.len(), 4, "blanks dropped, duplicates kept");
    assert_eq!(items[1]["ip"], LONDON);
    assert_eq!(items[2]["ip"], "nope");
    assert!(items[2]["error"].as_str().unwrap().contains("Not a valid"));
    assert!(items[3]["error"].as_str().unwrap().contains("Private"));
    let many = vec!["81.2.69.142"; 51].join("\n");
    let (status, body) = bulk(&many, "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        json(&body)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("50")
    );
    let huge = "8".repeat(70 * 1024);
    let (status, body) = bulk(&huge, "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json(&body)["error"]["code"], "invalid_input");
    let (status, _) = bulk("", "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn bulk_csv_has_header_and_rows() {
    let (_, body) = bulk("1.128.0.1\nnope", "?format=csv").await;
    let lines: Vec<&str> = body.split("\r\n").collect();
    assert_eq!(
        lines[0],
        "ip,country,asn,location,error,org,network,city_source"
    );
    assert!(lines[1].starts_with("1.128.0.1,"));
    assert!(lines[2].starts_with("nope,,,,"));
}

#[tokio::test]
async fn bulk_reports_org_and_network() {
    let (status, body) = bulk("1.128.0.1\n81.2.69.142\nnope\n", "").await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v[0]["org"], "Telstra Pty Ltd");
    let net = v[1]["network"].as_str().expect("network for a City record");
    assert!(net.starts_with("81.2.69.") && net.contains('/'), "{net}");
    assert!(v[2]["org"].is_null() && v[2]["network"].is_null());
}

/// GeoLite2 with countries only, and a City file standing in for DB-IP City Lite.
fn dbip_state() -> api::State {
    let geo = api::geo::GeoDb::open_paths(
        "tests/data/GeoIP2-Country-Test.mmdb".into(),
        "tests/data/GeoLite2-ASN-Test.mmdb".into(),
        "tests/data/GeoIP2-City-Test.mmdb".into(),
    );
    api::State {
        geo: std::sync::Arc::new(geo),
        ..api::State::for_tests()
    }
}

#[tokio::test]
async fn text_output_names_a_dbip_city_source() {
    let (_, _, body) = get(dbip_state(), &format!("/api/ip/{LONDON}"), &[CURL]).await;
    assert!(body.contains("city: London\n"), "{body}");
    assert!(body.contains("city_source: dbip\n"), "{body}");
    let (_, _, body) = get(state(), "/api/ip/1.128.0.1", &[CURL]).await;
    assert!(body.contains("city_source: not available\n"), "{body}");
}

#[tokio::test]
async fn bulk_rows_carry_the_city_source() {
    let req = Request::post("/api/bulk")
        .body(Body::from(format!("{LONDON}\n")))
        .unwrap();
    let (status, _, body) = send(dbip_state(), req, PEER).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert_eq!(v[0]["location"], "London, ENG, GB");
    assert_eq!(v[0]["city_source"], "dbip");
}

/// 1.128.0.0/11 is AS1221 in MaxMind's ASN test database; 81.2.69.142 has no ASN there.
const TELSTRA: &str = "1.128.0.1";

fn with_anon(hosting: &[u32], exits: &[&str]) -> api::State {
    let anon = api::anon::Anon::new(hosting.iter().copied().collect());
    if !exits.is_empty() {
        assert!(anon.set_exits(exits.iter().map(|e| e.parse().unwrap()).collect()));
    }
    api::State {
        anon: std::sync::Arc::new(anon),
        ..state()
    }
}

async fn privacy_of(st: api::State, path: &str) -> serde_json::Value {
    let (status, _, body) = get(st, path, &[("X-Forwarded-For", TELSTRA)]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    json(&body)["privacy"].clone()
}

#[tokio::test]
async fn lookup_carries_privacy_once_the_asn_is_known() {
    let p = privacy_of(with_anon(&[], &[]), &format!("/api/ip/{TELSTRA}")).await;
    assert_eq!(
        p,
        serde_json::json!({"vpn": false, "proxy": false, "tor": false, "hosting": false, "tor_list_age_h": null}),
        "list never loaded: tor false, no age"
    );
    let own = privacy_of(with_anon(&[], &[]), "/api/ip").await;
    assert_eq!(own, p, "the visitor's own answer carries it too");
    let (_, _, body) = get(with_anon(&[1221], &[]), &format!("/api/ip/{LONDON}"), &[]).await;
    assert!(json(&body)["privacy"].is_null(), "no ASN, no flags");
}

#[tokio::test]
async fn hosting_network_sets_hosting_and_vpn_for_old_clients() {
    let p = privacy_of(with_anon(&[1221], &[]), &format!("/api/ip/{TELSTRA}")).await;
    assert_eq!(p["hosting"], true);
    assert_eq!(p["vpn"], p["hosting"], "vpn repeats hosting");
    assert_eq!(p["tor"], false);
    assert_eq!(p["proxy"], p["tor"], "proxy repeats tor");
}

#[tokio::test]
async fn tor_exit_sets_tor_and_proxy_with_the_list_age() {
    let p = privacy_of(with_anon(&[], &[TELSTRA]), &format!("/api/ip/{TELSTRA}")).await;
    assert_eq!(p["tor"], true);
    assert_eq!(p["proxy"], true);
    assert_eq!(p["hosting"], false);
    assert_eq!(p["vpn"], false);
    assert_eq!(p["tor_list_age_h"], 0);
    let other = privacy_of(with_anon(&[], &[TELSTRA]), "/api/ip/1.128.0.2").await;
    assert_eq!(other["tor"], false);
    assert_eq!(other["tor_list_age_h"], 0);
}

#[tokio::test]
async fn curl_text_prints_the_flags() {
    let (_, _, body) = get(
        with_anon(&[], &[TELSTRA]),
        &format!("/api/ip/{TELSTRA}"),
        &[CURL],
    )
    .await;
    assert!(body.contains("privacy.tor: true\n"), "{body}");
    assert!(body.contains("privacy.hosting: false\n"), "{body}");
}
