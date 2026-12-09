// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! TLS card and the live header echo. The browser knows the protocol it used; the TLS
//! handshake details (JA3, JA4, cipher) need the Phase 4 Worker and read "not available".

use crate::components::icon::Icon;
use crate::net::get_json;
use crate::pages::research::Query;
use crate::pages::values::{Latest, NA};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::HeaderEcho;
use shared::browser;

const HEADERS_PATH: &str = "/api/headers";
pub const LOCK_ICON: &str = r#"<rect x="3" y="11" width="18" height="11" rx="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path>"#;

fn fact(k: &'static str, v: String, class: &'static str) -> impl IntoView {
    view! { <div class="br-fact"><span class="br-k">{k}</span><span class=class>{v}</span></div> }
}

#[component]
pub fn TlsCard(next_hop: Option<String>) -> impl IntoView {
    let (protocol, alpn) = next_hop
        .as_deref()
        .and_then(browser::protocol_label)
        .map_or((NA.to_string(), NA.to_string()), |(p, a)| {
            (p.to_string(), a)
        });
    view! {
        <div class="br-card" data-part="tls">
            <span class="br-card-head br-title">
                <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" inner_html=LOCK_ICON></svg>
                "TLS Fingerprint & Security"
            </span>
            <div class="br-body">
                {fact("JA3 Fingerprint", NA.to_string(), "br-mono")}
                {fact("JA4 Fingerprint", NA.to_string(), "br-mono")}
                <div class="br-facts w120">
                    {fact("Cipher Suite", NA.to_string(), "br-v md wrap")}
                    {fact("Protocol", protocol, "br-v md")}
                    {fact("ALPN", alpn, "br-v md")}
                </div>
            </div>
        </div>
    }
}

#[derive(Clone, Copy)]
pub struct HeadersState {
    pub query: RwSignal<Query<HeaderEcho>>,
    latest: Latest,
}

impl HeadersState {
    pub fn new() -> Self {
        Self {
            query: RwSignal::new(Query::Idle),
            latest: Latest::new(),
        }
    }

    pub fn load(self) {
        let id = self.latest.next();
        self.query.set(Query::Busy);
        spawn_local(async move {
            let q = match get_json::<HeaderEcho>(HEADERS_PATH).await {
                Ok(h) => Query::Done(h),
                Err(e) => Query::from_error(&e),
            };
            if self.latest.is(id) {
                let _ = self.query.try_set(q);
            }
        });
    }
}

impl Default for HeadersState {
    fn default() -> Self {
        Self::new()
    }
}

fn lines(echo: HeaderEcho) -> impl IntoView {
    echo.headers
        .into_iter()
        .map(|(k, v)| {
            view! { <div class="br-hline"><span class="br-hk">{browser::title_case_header(&k)}":"</span>" "<span class="br-hv">{v}</span></div> }
        })
        .collect_view()
}

#[component]
pub fn HeadersCard(state: HeadersState) -> impl IntoView {
    let body = move || {
        match state.query.get() {
        Query::Done(echo) => lines(echo).into_any(),
        Query::Failed { message, .. } => view! {
            <div class="br-hfail">{message}<button class="br-retry" on:click=move |_| state.load()>"Retry"</button></div>
        }
        .into_any(),
        _ => view! { <div class="tl-shimmer br-hshimmer" aria-hidden="true"></div> }.into_any(),
    }
    };
    view! {
        <div class="br-card" data-part="headers">
            <span class="br-card-head br-title"><Icon id="icon-terminal" size=17 />"HTTP Request Headers (Live Echo)"</span>
            <div class="br-headers">{body}</div>
        </div>
    }
}
