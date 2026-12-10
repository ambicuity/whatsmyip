// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A shared Diagnostic Report (`#/r/{id}`): the JSON someone chose to share, shown as text
//! in the report panel's preview style, with Download. Nothing in it is rendered as HTML.

use crate::components::icon::Icon;
use crate::download;
use crate::net::{NetError, get_json};
use leptos::prelude::*;
use leptos::task::spawn_local;

const FILE: &str = "diagnostic-report.json";
const GONE: &str = "This report has expired or does not exist.";
const LEAD: &str = "A diagnostic report someone shared from whatsmyip.riteshrana.engineer. It is deleted when its link expires.";

#[derive(Debug, Clone, PartialEq)]
enum Shown {
    Loading,
    Ready(String),
    Failed(String),
}

fn failure(e: &NetError) -> String {
    match e {
        NetError::Http { status: 404, .. } => GONE.to_string(),
        e => e.user_text(),
    }
}

#[component]
pub fn ReportView(#[prop(into)] id: String) -> impl IntoView {
    let shown = RwSignal::new(Shown::Loading);
    let path = format!("/api/report/{}", js_sys::encode_uri_component(&id));
    spawn_local(async move {
        let next = match get_json::<serde_json::Value>(&path).await {
            Ok(v) => serde_json::to_string_pretty(&v)
                .map_or_else(|_| Shown::Failed(GONE.to_string()), Shown::Ready),
            Err(e) => Shown::Failed(failure(&e)),
        };
        let _ = shown.try_set(next);
    });
    let body = move || match shown.get() {
        Shown::Loading => view! { <p class="rp-lead">"Loading the report…"</p> }.into_any(),
        Shown::Failed(m) => view! { <p class="rp-lead rv-gone">{m}</p> }.into_any(),
        Shown::Ready(text) => {
            let save = text.clone();
            view! {
                <div class="rp-json rv-json">{text}</div>
                <div class="rp-actions">
                    <button class="rp-dl" on:click=move |_| download::json(FILE, &save)><Icon id="i-file" size=16 />"Download JSON"</button>
                </div>
            }
            .into_any()
        }
    };
    view! {
        <main class="rv" data-screen="report-view">
            <div class="rp rv-card">
                <div class="rp-head">
                    <span class="rp-title"><Icon id="i-share" size=18 />"Diagnostic Report"</span>
                </div>
                <p class="rp-lead">{LEAD}</p>
                {body}
            </div>
        </main>
    }
}
