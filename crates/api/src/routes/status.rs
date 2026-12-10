// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /api/status`: the API's 30-day hourly record, memory and request rate.

use super::to_value;
use crate::format::Out;
use crate::{ApiError, State, status};
use axum::extract::State as S;
use axum::response::Response;

pub async fn status(S(st): S<State>, out: Out) -> Result<Response, ApiError> {
    let report = status::read(
        st.db.as_ref(),
        &st.requests,
        status::now_hour(),
        status::now_minute(),
    )
    .await;
    Ok(out.send(to_value(&report)?))
}
