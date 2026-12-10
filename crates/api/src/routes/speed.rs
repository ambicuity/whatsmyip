// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/speed/down?bytes=N` sends N bytes; `POST /api/speed/up` reads the body,
//! counts it and throws it away. Both charge the client's speed budget first.

use crate::client_ip::ClientIp;
use crate::speed::{Refusal, SPEED_MAX_REQUEST, block};
use crate::{ApiError, State};
use axum::Extension;
use axum::Json;
use axum::body::{Body, HttpBody};
use axum::extract::{Query, State as S};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use std::collections::HashMap;
use std::pin::Pin;
use std::time::Instant;

fn charge(st: &State, ip: ClientIp, bytes: u64) -> Result<(), ApiError> {
    st.speed
        .charge(ip.0, bytes, Instant::now())
        .map_err(|refused| match refused {
            Refusal::Client(retry_after) => ApiError::RateLimited { retry_after },
            Refusal::Server(retry_after) => ApiError::SpeedBusy { retry_after },
        })
}

/// A whole number of bytes from 0 to the cap.
fn requested(q: &HashMap<String, String>) -> Result<u64, ApiError> {
    let bad = || {
        ApiError::InvalidInput(format!(
            "bytes must be a whole number from 0 to {SPEED_MAX_REQUEST}"
        ))
    };
    let n: u64 = q.get("bytes").ok_or_else(bad)?.parse().map_err(|_| bad())?;
    if n > SPEED_MAX_REQUEST {
        return Err(bad());
    }
    Ok(n)
}

pub async fn down(
    S(st): S<State>,
    Extension(ip): Extension<ClientIp>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let n = requested(&q)?;
    charge(&st, ip, n)?;
    let mut res = Body::from(block(n)).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("timing-allow-origin", HeaderValue::from_static("*"));
    Ok(res)
}

fn too_large() -> ApiError {
    ApiError::TooLarge(format!("Uploads are limited to {SPEED_MAX_REQUEST} bytes"))
}

/// Counts the body's bytes without keeping them; stops past the cap.
async fn drain(mut body: Body) -> Result<u64, ApiError> {
    let mut total: u64 = 0;
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let frame = frame.map_err(|_| ApiError::InvalidInput("The upload was cut short".into()))?;
        if let Some(data) = frame.data_ref() {
            total = total.saturating_add(data.len() as u64);
            if total > SPEED_MAX_REQUEST {
                return Err(too_large());
            }
        }
    }
    Ok(total)
}

pub async fn up(
    S(st): S<State>,
    Extension(ip): Extension<ClientIp>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > SPEED_MAX_REQUEST) {
        return Err(too_large());
    }
    charge(&st, ip, declared.unwrap_or(SPEED_MAX_REQUEST))?;
    let received = drain(body).await?;
    let mut res = Json(serde_json::json!({ "received": received })).into_response();
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("timing-allow-origin", HeaderValue::from_static("*"));
    Ok(res)
}
