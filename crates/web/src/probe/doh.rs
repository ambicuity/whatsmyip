// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The visitor's own view for the censorship check: DNS-over-HTTPS (JSON) queries from
//! the browser to Cloudflare and Google, and whether the site itself answers HTTPS.
//! Only the Censorship Check tool calls these (they contact third parties).

use super::{now_ms, sleep};
use serde::Deserialize;
use shared::api::Vantage;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Request, RequestCache, RequestCredentials, RequestInit, RequestMode, Response,
};

/// The two public resolvers queried from the browser: tile name and JSON endpoint.
pub const RESOLVERS: [(&str, &str); 2] = [
    ("Cloudflare DoH", "https://cloudflare-dns.com/dns-query"),
    ("Google DoH", "https://dns.google/resolve"),
];
/// Longest wait for one browser request.
const WAIT_MS: i32 = 8_000;
/// DNS RCODE for "no such name".
const NXDOMAIN: u32 = 3;
/// DNS type number for an A record.
const TYPE_A: u16 = 1;

#[derive(Deserialize)]
struct DohJson {
    #[serde(rename = "Status")]
    status: u32,
    #[serde(rename = "Answer", default)]
    answer: Vec<DohRecord>,
}

#[derive(Deserialize)]
struct DohRecord {
    #[serde(rename = "type")]
    kind: u16,
    data: String,
}

/// Starts `url` with a deadline; `None` when it fails, times out or `controller` aborts.
async fn send(url: &str, init: &RequestInit, controller: &AbortController) -> Option<Response> {
    init.set_signal(Some(&controller.signal()));
    init.set_cache(RequestCache::NoStore);
    init.set_credentials(RequestCredentials::Omit);
    let request = Request::new_with_str_and_init(url, init).ok()?;
    let timer = controller.clone();
    leptos::task::spawn_local(async move {
        sleep(WAIT_MS).await;
        timer.abort();
    });
    let window = web_sys::window()?;
    let answer = JsFuture::from(window.fetch_with_request(&request))
        .await
        .ok()?;
    answer.dyn_into::<Response>().ok()
}

async fn read(endpoint: &str, name: &str, controller: &AbortController) -> Option<DohJson> {
    let url = format!(
        "{endpoint}?name={}&type=A",
        js_sys::encode_uri_component(name)
    );
    let init = RequestInit::new();
    init.set_method("GET");
    let request_headers = web_sys::Headers::new().ok()?;
    request_headers.set("Accept", "application/dns-json").ok()?;
    init.set_headers(&request_headers);
    let response = send(&url, &init, controller).await.filter(Response::ok)?;
    let text = JsFuture::from(response.text().ok()?)
        .await
        .ok()?
        .as_string()?;
    serde_json::from_str(&text).ok()
}

/// One A query from the browser through `endpoint`, as a vantage point.
pub async fn query(
    label: &str,
    endpoint: &str,
    name: &str,
    controller: &AbortController,
) -> Vantage {
    let start = now_ms();
    let got = read(endpoint, name, controller).await;
    let ms = now_ms().zip(start).map(|(b, a)| b - a);
    let (outcome, answers) = match got {
        Some(j) if j.status == 0 => (
            "answers",
            j.answer
                .into_iter()
                .filter(|r| r.kind == TYPE_A)
                .map(|r| r.data)
                .collect(),
        ),
        Some(j) if j.status == NXDOMAIN => ("nxdomain", Vec::new()),
        _ => ("failed", Vec::new()),
    };
    Vantage {
        name: format!("{label} (your browser)"),
        place: "browser".into(),
        outcome: outcome.into(),
        answers,
        asns: Vec::new(),
        ms: if outcome == "failed" { None } else { ms },
    }
}

/// Whether `https://{domain}/` answers from this browser (any response, even opaque),
/// and how long it took.
pub async fn reach(domain: &str, controller: &AbortController) -> (bool, Option<f64>) {
    let init = RequestInit::new();
    init.set_method("GET");
    init.set_mode(RequestMode::NoCors);
    let start = now_ms();
    let ok = send(&format!("https://{domain}/"), &init, controller)
        .await
        .is_some();
    let ms = now_ms().zip(start).map(|(b, a)| b - a);
    (ok, ms.filter(|_| ok))
}
