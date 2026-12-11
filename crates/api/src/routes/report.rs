// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `POST /api/report` stores a shared report; `GET /api/report/{id}` and `GET /r/{id}`
//! return it (a browser on `/r/` is sent to the site's report viewer instead).

use super::to_value;
use crate::client_ip::ClientIp;
use crate::format::Out;
use crate::reports::{self, Refused};
use crate::{ApiError, State};
use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, State as S};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use shared::api::{ReportCreate, ReportLink};
use std::time::Instant;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn db(st: &State) -> Result<&std::sync::Arc<crate::db::Db>, ApiError> {
    st.db
        .as_ref()
        .ok_or_else(|| ApiError::Upstream("Share links are not available on this server".into()))
}

pub async fn create(
    S(st): S<State>,
    ClientIp(caller, _): ClientIp,
    out: Out,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, ApiError> {
    let db = db(&st)?;
    let too_big = || ApiError::TooLarge("A shared report is at most 64 KiB".into());
    let body = body.map_err(|_| too_big())?;
    if body.len() > reports::MAX_BODY {
        return Err(too_big());
    }
    let req: ReportCreate = serde_json::from_slice(&body)
        .map_err(|_| ApiError::InvalidInput("Send {\"ttl_s\": …, \"report\": {…}}".into()))?;
    if !shared::report::allowed_ttl(req.ttl_s) {
        return Err(ApiError::InvalidInput(
            "ttl_s must be 15 min, 1 hour, 1 day, 7 days or 30 days".into(),
        ));
    }
    shared::report::check_shareable(&req.report)
        .map_err(|why| ApiError::InvalidInput(why.into()))?;
    if !st.report_quota.take(caller, Instant::now()) {
        return Err(ApiError::CheckRunning);
    }
    let now = now_secs();
    let expires = now + u64::from(req.ttl_s);
    let text = serde_json::to_string_pretty(&req.report).map_err(|_| ApiError::Internal)?;
    let to_i64 = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
    let id = reports::store(db, text, to_i64(expires), to_i64(now))
        .await
        .map_err(|r| match r {
            Refused::Full => ApiError::ChecksBusy,
            Refused::Db => ApiError::Internal,
        })?;
    let link = ReportLink {
        id,
        expires: reports::rfc3339(expires),
    };
    Ok(out.send(to_value(&link)?))
}

async fn stored(st: &State, raw: &str) -> Result<String, ApiError> {
    let db = db(st)?;
    let id = shared::report::parse_id(raw.trim())
        .ok_or_else(|| ApiError::InvalidInput("A share-link id is 10 letters and digits".into()))?;
    let now = i64::try_from(now_secs()).unwrap_or(i64::MAX);
    reports::fetch(db, id, now)
        .await
        .map_err(|_| ApiError::Internal)?
        .ok_or_else(|| ApiError::NotFound("This report has expired or does not exist".into()))
}

fn json(text: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], text).into_response()
}

pub async fn read(S(st): S<State>, Path(id): Path<String>) -> Result<Response, ApiError> {
    Ok(json(stored(&st, &id).await?))
}

/// Browsers (asking for HTML) go to the viewer; anything else gets the JSON.
pub async fn short(
    S(st): S<State>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let html = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("text/html"));
    if html {
        let id = shared::report::parse_id(id.trim()).ok_or_else(|| {
            ApiError::InvalidInput("A share-link id is 10 letters and digits".into())
        })?;
        let to = format!("/#/r/{id}");
        return Ok((StatusCode::FOUND, [(header::LOCATION, to)]).into_response());
    }
    Ok(json(stored(&st, &id).await?))
}
