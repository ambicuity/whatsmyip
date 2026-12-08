// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Same-origin requests to the API. In development Trunk proxies `/api/` to the local
//! API; in production the Cloudflare Worker routes it. No cookies are sent.

use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Request, RequestCache, RequestCredentials, RequestInit, Response};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// The request never got an answer (offline, DNS, blocked).
    Offline,
    /// The server answered with an error status; `message` is the API's own text, if any.
    Http { status: u16, message: String },
    /// The answer was not what the API sends.
    Decode,
}

impl NetError {
    /// Text for the page; never shows internals.
    pub fn user_text(&self) -> String {
        match self {
            NetError::Offline => "Can't reach the server. Check your connection.".into(),
            NetError::Http { status, message } if message.is_empty() => {
                format!("The server answered with status {status}.")
            }
            NetError::Http { message, .. } => message.clone(),
            NetError::Decode => "The server sent an unexpected answer.".into(),
        }
    }
}

async fn fetch(path: &str) -> Result<Response, NetError> {
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    let request = Request::new_with_str_and_init(path, &init).map_err(|_| NetError::Offline)?;
    request
        .headers()
        .set("Accept", "application/json")
        .map_err(|_| NetError::Offline)?;
    let window = web_sys::window().ok_or(NetError::Offline)?;
    let answer = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| NetError::Offline)?;
    answer.dyn_into::<Response>().map_err(|_| NetError::Decode)
}

async fn body_text(response: &Response) -> Result<String, NetError> {
    let promise = response.text().map_err(|_| NetError::Decode)?;
    let text = JsFuture::from(promise)
        .await
        .map_err(|_| NetError::Offline)?;
    text.as_string().ok_or(NetError::Decode)
}

/// GET `path` and decode the JSON body as `T`; API error bodies become `NetError::Http`.
pub async fn get_json<T: DeserializeOwned>(path: &str) -> Result<T, NetError> {
    let response = fetch(path).await?;
    let text = body_text(&response).await?;
    if !response.ok() {
        let message = shared::api::parse_error(&text)
            .map(|(_, m)| m)
            .unwrap_or_default();
        return Err(NetError::Http {
            status: response.status(),
            message,
        });
    }
    serde_json::from_str(&text).map_err(|_| NetError::Decode)
}

fn now_ms() -> Option<f64> {
    web_sys::window()?.performance().map(|p| p.now())
}

/// Round-trip time of a GET to `path`, in milliseconds (headers and body received).
pub async fn timed_get(path: &str) -> Result<f64, NetError> {
    let start = now_ms().ok_or(NetError::Offline)?;
    let response = fetch(path).await?;
    body_text(&response).await?;
    let end = now_ms().ok_or(NetError::Offline)?;
    Ok((end - start).max(0.0))
}
