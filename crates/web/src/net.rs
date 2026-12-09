// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Same-origin requests to the API. In development Trunk proxies `/api/` to the local
//! API; in production the Cloudflare Worker routes it. No cookies are sent.

use std::time::Duration;

use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Request, RequestCache, RequestCredentials, RequestInit, Response};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// The request never got an answer (offline, DNS, blocked).
    Offline,
    /// The server answered with an error status; `message` is the API's own text, if any.
    Http { status: u16, message: String },
    /// The answer was not what the API sends.
    Decode,
    /// No full answer within the deadline.
    Timeout,
}

/// How long a request may take, headers and body together, before it is given up.
pub const DEADLINE: Duration = Duration::from_secs(10);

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
            NetError::Timeout => "The server is taking too long to answer. Try again.".into(),
        }
    }
}

/// Aborts the request (headers or body) once `deadline` passes; a no-op after it ends.
fn abort_after(controller: &AbortController, deadline: Duration) -> Result<(), NetError> {
    let window = web_sys::window().ok_or(NetError::Offline)?;
    let controller = controller.clone();
    let abort = wasm_bindgen::closure::Closure::once_into_js(move || controller.abort());
    let ms = i32::try_from(deadline.as_millis()).unwrap_or(i32::MAX);
    window
        .set_timeout_with_callback_and_timeout_and_arguments_0(abort.unchecked_ref(), ms)
        .map(|_| ())
        .map_err(|_| NetError::Offline)
}

/// GET, or POST with a plain-text body when `body` is given.
async fn fetch(
    path: &str,
    body: Option<&str>,
    controller: &AbortController,
) -> Result<Response, NetError> {
    let init = RequestInit::new();
    init.set_method(if body.is_some() { "POST" } else { "GET" });
    if let Some(text) = body {
        init.set_body(&wasm_bindgen::JsValue::from_str(text));
    }
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    init.set_signal(Some(&controller.signal()));
    let request = Request::new_with_str_and_init(path, &init).map_err(|_| NetError::Offline)?;
    request
        .headers()
        .set("Accept", "application/json")
        .map_err(|_| NetError::Offline)?;
    let window = web_sys::window().ok_or(NetError::Offline)?;
    let answer = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|_| failure(controller))?;
    answer.dyn_into::<Response>().map_err(|_| NetError::Decode)
}

/// A failed request is a timeout when our own deadline aborted it.
fn failure(controller: &AbortController) -> NetError {
    if controller.signal().aborted() {
        NetError::Timeout
    } else {
        NetError::Offline
    }
}

/// Starts a request that gives up after `deadline`; returns the response and its body.
async fn fetch_text(
    path: &str,
    body: Option<&str>,
    deadline: Duration,
) -> Result<(Response, String), NetError> {
    let controller = AbortController::new().map_err(|_| NetError::Offline)?;
    fetch_text_with(path, body, deadline, &controller).await
}

/// `fetch_text` on the caller's controller, so the caller can also cancel it.
async fn fetch_text_with(
    path: &str,
    body: Option<&str>,
    deadline: Duration,
    controller: &AbortController,
) -> Result<(Response, String), NetError> {
    abort_after(controller, deadline)?;
    let response = fetch(path, body, controller).await?;
    let text = body_text(&response).await.map_err(|e| {
        if controller.signal().aborted() {
            NetError::Timeout
        } else {
            e
        }
    })?;
    Ok((response, text))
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
    get_json_within(path, DEADLINE).await
}

/// `get_json` with its own deadline.
pub async fn get_json_within<T: DeserializeOwned>(
    path: &str,
    deadline: Duration,
) -> Result<T, NetError> {
    decode(fetch_text(path, None, deadline).await?)
}

/// `get_json_within` that `controller.abort()` cancels (for example when the page closes).
pub async fn get_json_cancellable<T: DeserializeOwned>(
    path: &str,
    deadline: Duration,
    controller: &AbortController,
) -> Result<T, NetError> {
    decode(fetch_text_with(path, None, deadline, controller).await?)
}

/// GET `path` as text; an error status becomes `NetError::Http`.
pub async fn get_text(path: &str) -> Result<String, NetError> {
    let (response, text) = fetch_text(path, None, DEADLINE).await?;
    if response.ok() {
        Ok(text)
    } else {
        Err(NetError::Http {
            status: response.status(),
            message: String::new(),
        })
    }
}

/// POST `body` (plain text) to `path` and decode the JSON answer, as `get_json` does.
pub async fn post_json<T: DeserializeOwned>(path: &str, body: &str) -> Result<T, NetError> {
    decode(fetch_text(path, Some(body), DEADLINE).await?)
}

fn decode<T: DeserializeOwned>((response, text): (Response, String)) -> Result<T, NetError> {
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
    fetch_text(path, None, DEADLINE).await?;
    let end = now_ms().ok_or(NetError::Offline)?;
    Ok((end - start).max(0.0))
}
