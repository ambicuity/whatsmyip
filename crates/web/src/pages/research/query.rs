// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! State of one lookup and the per-visit query timings the links card averages.

use crate::net::{NetError, get_json};
use leptos::prelude::*;
use serde::de::DeserializeOwned;

#[derive(Debug, Clone, PartialEq)]
pub enum Query<T> {
    Idle,
    Busy,
    Done(T),
    /// `status` is the HTTP status when the server answered.
    Failed {
        status: Option<u16>,
        message: String,
    },
}

impl<T> Query<T> {
    pub fn from_error(e: &NetError) -> Self {
        let status = match e {
            NetError::Http { status, .. } => Some(*status),
            _ => None,
        };
        Query::Failed {
            status,
            message: e.user_text(),
        }
    }

    pub fn invalid(message: &str) -> Self {
        Query::Failed {
            status: None,
            message: message.to_string(),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Query::Busy)
    }
}

/// Milliseconds of this visit's Whois / ASN / MAC requests that got an answer.
#[derive(Clone, Copy)]
pub struct Timings(pub RwSignal<Vec<f64>>);

fn now_ms() -> Option<f64> {
    web_sys::window()?.performance().map(|p| p.now())
}

/// `get_json`, recording how long the server took when it answered at all.
pub async fn timed<T: DeserializeOwned>(
    path: &str,
    timings: Option<Timings>,
) -> Result<T, NetError> {
    let start = now_ms();
    let got = get_json::<T>(path).await;
    let answered = !matches!(got, Err(NetError::Offline | NetError::Timeout));
    if let (Some(t), Some(s), Some(e), true) = (timings, start, now_ms(), answered) {
        // The page may be gone by now; a disposed signal is skipped.
        let _ = t.0.try_update(|v| v.push((e - s).max(0.0)));
    }
    got
}
