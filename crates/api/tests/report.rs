// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Share links: `POST /api/report`, `GET /api/report/{id}`, `GET /r/{id}`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::db::Db;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{PEER, get, json, send};
use std::sync::Arc;

fn with_db() -> (State, Arc<Db>) {
    use std::hash::{BuildHasher, Hasher};
    let tag = std::hash::RandomState::new().build_hasher().finish();
    let dir = std::env::temp_dir().join(format!("wmi-report-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = Arc::new(Db::open(&dir).unwrap());
    (
        State {
            db: Some(db.clone()),
            ..common::state()
        },
        db,
    )
}

async fn create(st: State, body: String, from: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::post("/api/report")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let (status, _, text) = send(st, req, from).await;
    (status, serde_json::from_str(&text).unwrap_or_default())
}

fn body(ttl: u32) -> String {
    format!(
        r#"{{"ttl_s":{ttl},"report":{{"tool":"whatsmyip.riteshrana.engineer","results":{{"IP Infos":{{"ip":"203.0.113.xxx"}}}}}}}}"#
    )
}

#[tokio::test]
async fn a_report_round_trips_and_r_serves_json_to_curl() {
    let (st, _) = with_db();
    let (status, v) = create(st.clone(), body(86_400), PEER).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    assert!(shared::report::parse_id(&id).is_some(), "{id}");
    assert!(v["expires"].as_str().unwrap().ends_with('Z'));
    let (status, _, text) = get(st.clone(), &format!("/api/report/{id}"), &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&text)["results"]["IP Infos"]["ip"], "203.0.113.xxx");
    let (status, _, text) = get(st, &format!("/r/{id}"), &[("user-agent", "curl/8.5.0")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&text)["tool"], shared::report::TOOL);
}

#[tokio::test]
async fn r_sends_browsers_to_the_viewer() {
    let (st, _) = with_db();
    let (_, v) = create(st.clone(), body(900), PEER).await;
    let id = v["id"].as_str().unwrap();
    let html = [("accept", "text/html,application/xhtml+xml,*/*;q=0.8")];
    let (status, headers, _) = get(st, &format!("/r/{id}"), &html).await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(headers["location"], format!("/#/r/{id}"));
}

#[tokio::test]
async fn refusals() {
    let (st, _) = with_db();
    assert_eq!(
        create(st.clone(), body(901), PEER).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        create(st.clone(), "not json".into(), PEER).await.0,
        StatusCode::BAD_REQUEST
    );
    let big = body(900).replace("203.0.113.xxx", &"x".repeat(70_000));
    assert_eq!(
        create(st.clone(), big, PEER).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    for other in [
        r#"{"ttl_s":900,"report":{"note":"click here"}}"#,
        r#"{"ttl_s":900,"report":{"tool":"whatsmyip.riteshrana.engineer","results":{"Prize":{}}}}"#,
    ] {
        let (status, v) = create(st.clone(), other.into(), PEER).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{other}");
        assert_eq!(v["error"]["code"], "invalid_input");
    }
    let (status, _, _) = get(st.clone(), "/api/report/aZ09bY18cX", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = get(st, "/api/report/bad", &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, v) = create(common::state(), body(900), PEER).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{v}");
    assert_eq!(v["error"]["code"], "upstream_unavailable");
}

#[tokio::test]
async fn one_client_creates_at_most_ten_an_hour() {
    let (st, _) = with_db();
    for _ in 0..api::reports::PER_CLIENT_PER_HOUR {
        assert_eq!(create(st.clone(), body(900), PEER).await.0, StatusCode::OK);
    }
    let (status, v) = create(st.clone(), body(900), PEER).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{v}");
    assert_eq!(
        create(st, body(900), "198.51.100.99:1").await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn expired_reports_are_gone_and_deleted() {
    let (st, db) = with_db();
    let (_, v) = create(st.clone(), body(900), PEER).await;
    let id = v["id"].as_str().unwrap().to_string();
    let past = id.clone();
    db.call(move |c| c.execute("UPDATE reports SET expires = 1 WHERE id = ?1", [past]))
        .await
        .unwrap();
    let (status, _, _) = get(st.clone(), &format!("/api/report/{id}"), &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    create(st, body(900), "198.51.100.98:1").await;
    let left: i64 = db
        .call(move |c| {
            c.query_row("SELECT COUNT(*) FROM reports WHERE id = ?1", [id], |r| {
                r.get(0)
            })
        })
        .await
        .unwrap();
    assert_eq!(left, 0, "expired row deleted on the next create");
}
