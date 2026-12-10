// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Worker's fetch handler (wasm32 only): carries out `route::route`. Pages requests
//! pass through to the zone's origin (GitHub Pages) unchanged; a Worker's own fetch of the
//! request never re-enters the Worker.

use crate::route::{Decision, api_url, forward_headers, route};
use worker::{
    CfProperties, Context, Env, Fetch, Headers, Request, RequestInit, RequestRedirect, Response,
    Result, event,
};

/// Plain text for a command-line client when the API cannot be reached.
const API_DOWN: &str = "whatsmyip: the API is not reachable right now; try again shortly\n";

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let ua = req.headers().get("user-agent")?;
    let method = req.method().to_string();
    match route(&method, url.scheme(), url.path(), ua.as_deref()) {
        Decision::Pages => Fetch::Request(req).send().await,
        Decision::RedirectHttps => {
            let mut to = url.clone();
            if to.set_scheme("https").is_err() {
                return Fetch::Request(req).send().await;
            }
            Response::redirect_with_status(to, 301)
        }
        Decision::Api => match to_api(&req, &env, &url).await {
            Ok(r) => Ok(r),
            Err(_) => Ok(Response::ok(API_DOWN)?.with_status(503)),
        },
    }
}

/// Forwards `req` to `API_ORIGIN` with the visitor's address and the shared secret.
async fn to_api(req: &Request, env: &Env, url: &worker::Url) -> Result<Response> {
    let origin = env.var("API_ORIGIN")?.to_string();
    let secret = env.secret("ORIGIN_SECRET")?.to_string();
    let incoming: Vec<(String, String)> = req.headers().entries().collect();
    let pairs: Vec<(&str, &str)> = incoming
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let client = req.headers().get("cf-connecting-ip")?;
    let headers: Headers = forward_headers(&pairs, client.as_deref(), &secret)
        .iter()
        .collect();
    let mut init = RequestInit::new();
    init.with_method(req.method())
        .with_headers(headers)
        // The API's own redirects (`/r/{id}` → `/#/r/{id}`) go back to the visitor.
        .with_redirect(RequestRedirect::Manual)
        .with_body(req.inner().body().map(Into::into));
    if url.path().starts_with("/api/speed/") {
        init.with_cf_properties(CfProperties {
            cache_ttl: Some(0),
            ..CfProperties::default()
        });
    }
    let target = api_url(
        &origin,
        url.path(),
        &url.query().map(|q| format!("?{q}")).unwrap_or_default(),
    );
    Fetch::Request(Request::new_with_init(&target, &init)?)
        .send()
        .await
}
