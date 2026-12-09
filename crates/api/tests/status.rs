// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/status`: hourly history from SQLite, memory and request rate.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use api::State;
use api::db::Db;
use axum::http::StatusCode;
use common::{get, json};
use std::sync::Arc;

pub fn temp_db() -> Arc<Db> {
    use std::hash::{BuildHasher, Hasher};
    let tag = std::hash::RandomState::new().build_hasher().finish();
    let dir = std::env::temp_dir().join(format!("wmi-status-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Arc::new(Db::open(&dir).unwrap())
}

#[tokio::test]
async fn status_reads_the_recorded_hours() {
    let db = temp_db();
    let now = api::status::now_hour();
    api::status::sample(&db, now).await.unwrap();
    api::status::sample(&db, now).await.unwrap();
    let st = State {
        db: Some(db),
        ..common::state()
    };
    let (status, _, body) = get(st, "/api/status", &[]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v = json(&body);
    assert_eq!(v["hours_up"], 1);
    assert_eq!(v["hours_since_first"], 1);
    assert_eq!(v["uptime_pct"], 100.0);
    let bars = v["bars"].as_array().unwrap();
    assert_eq!(bars.len(), 60);
    assert_eq!(bars[59]["hours_up"], 1);
}

#[tokio::test]
async fn status_without_a_database_has_no_history() {
    let (status, _, body) = get(common::state(), "/api/status", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let v = json(&body);
    assert!(v["uptime_pct"].is_null(), "{v}");
    assert_eq!(v["bars"], serde_json::json!([]));
    assert!(v.get("requests_per_s").is_some() && v.get("memory_bytes").is_some());
}

#[tokio::test]
async fn old_samples_are_deleted() {
    let db = temp_db();
    let now = api::status::now_hour();
    db.call(move |c| c.execute("INSERT INTO samples(hour) VALUES (?1)", [now - 800]))
        .await
        .unwrap();
    api::status::sample(&db, now).await.unwrap();
    let n: i64 = db
        .call(|c| c.query_row("SELECT COUNT(*) FROM samples", [], |r| r.get(0)))
        .await
        .unwrap();
    assert_eq!(n, 1);
}
