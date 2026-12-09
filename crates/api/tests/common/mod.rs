// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Shared helpers for the router tests: a test state and a one-shot request runner.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use api::State;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use std::net::SocketAddr;
use tower::ServiceExt;

/// The address used as the socket peer unless a test passes another.
pub const PEER: &str = "198.51.100.7:40000";

/// A test state over MaxMind's public test databases.
pub fn state() -> State {
    let geo = api::geo::GeoDb::open_files(
        "tests/data/GeoIP2-City-Test.mmdb".into(),
        "tests/data/GeoLite2-ASN-Test.mmdb".into(),
    );
    State {
        geo: std::sync::Arc::new(geo),
        ..State::for_tests()
    }
}

/// Sends one request to a fresh router built from `state`.
pub async fn send(state: State, req: Request<Body>, peer: &str) -> (StatusCode, HeaderMap, String) {
    let mut req = req;
    let addr: SocketAddr = peer.parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let res = api::app(state).oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8(bytes.to_vec()).unwrap())
}

/// GET with extra headers, from the default peer.
pub async fn get(
    state: State,
    uri: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, String) {
    let mut b = Request::get(uri);
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    send(state, b.body(Body::empty()).unwrap(), PEER).await
}

pub fn json(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap_or_else(|e| panic!("not JSON ({e}): {body}"))
}

/// Sends one request and returns the raw body bytes (speed-test bodies are binary).
pub async fn send_raw(
    state: State,
    req: Request<Body>,
    peer: &str,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut req = req;
    let addr: SocketAddr = peer.parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let res = api::app(state).oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes.to_vec())
}
