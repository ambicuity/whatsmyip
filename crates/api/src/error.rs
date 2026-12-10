// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! One error type and one error body for every endpoint.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// Seconds a busy client is asked to wait.
pub const BUSY_RETRY_S: u64 = 15;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    NotFound(String),
    #[error("Too many requests. Try again in {retry_after} seconds.")]
    RateLimited { retry_after: u64 },
    #[error("{0}")]
    TooLarge(String),
    #[error("{0}")]
    Upstream(String),
    /// Every trace slot is taken.
    #[error("Two traces are already running. Try again in {BUSY_RETRY_S} seconds.")]
    Busy,
    /// The work took longer than its limit.
    #[error("{0}")]
    Timeout(String),
    #[error("A trace from your address is already running. Wait for it to finish.")]
    TraceRunning,
    /// The visitor already has a check of this kind running.
    #[error("A check from your address is already running. Wait for it to finish.")]
    CheckRunning,
    /// All visitors together used this minute's speed-test bytes.
    #[error("The server is serving too many speed tests. Try again in {retry_after} seconds.")]
    SpeedBusy { retry_after: u64 },
    /// Every check slot is taken.
    #[error("The server is running too many checks. Try again in {BUSY_RETRY_S} seconds.")]
    ChecksBusy,
    #[error("Something went wrong")]
    Internal,
}

impl ApiError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::NotFound(_) => "not_found",
            Self::TooLarge(_) => "too_large",
            Self::RateLimited { .. } | Self::TraceRunning | Self::CheckRunning => "rate_limited",
            Self::Upstream(_) => "upstream_unavailable",
            Self::Busy | Self::ChecksBusy | Self::SpeedBusy { .. } => "busy",
            Self::Timeout(_) => "timeout",
            Self::Internal => "internal",
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::InvalidInput(_) => StatusCode::BAD_REQUEST,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::RateLimited { .. } | Self::TraceRunning | Self::CheckRunning => {
                StatusCode::TOO_MANY_REQUESTS
            }
            Self::Upstream(_) | Self::Busy | Self::ChecksBusy | Self::SpeedBusy { .. } => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            Self::Timeout(_) => StatusCode::GATEWAY_TIMEOUT,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The body every format shares: `{"error":{"code":…,"message":…}}`.
    pub fn body(&self) -> serde_json::Value {
        json!({ "error": { "code": self.code(), "message": self.to_string() } })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = self.body();
        let mut res = (self.status(), axum::Json(body.clone())).into_response();
        res.extensions_mut().insert(crate::format::ErrorBody(body));
        let retry = match self {
            Self::RateLimited { retry_after } | Self::SpeedBusy { retry_after } => {
                Some(retry_after)
            }
            Self::Busy | Self::TraceRunning | Self::CheckRunning | Self::ChecksBusy => {
                Some(BUSY_RETRY_S)
            }
            _ => None,
        };
        if let Some(s) = retry {
            res.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(s));
        }
        res
    }
}
