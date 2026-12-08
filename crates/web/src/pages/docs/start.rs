// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Getting started: Overview, CLI Quickstart and API Reference.

use super::{CopyButton, DocHead};
use crate::components::icon::Icon;
use crate::content::api_ref::{API_VERSION, BASE_URL, ENDPOINTS, ERRORS, Endpoint, FACTS, example};
use crate::content::pages::{CLI_FLAGS, CLI_STEPS, WAYS};
use crate::content::tools;
use crate::router::navigate;
use leptos::prelude::*;
use shared::catalogue::DOC_TOOL_GROUPS;
use shared::route::Route;

fn go_doc(page: &'static str) -> Route {
    if page.is_empty() {
        Route::Dashboard
    } else {
        Route::Docs(page.to_string())
    }
}

#[component]
fn Catalogue() -> impl IntoView {
    view! {
        <div class="dc-sec">
            <span class="dc-label">"TOOL CATALOGUE"</span>
            <div class="dc-grid2">
                {DOC_TOOL_GROUPS
                    .iter()
                    .map(|g| {
                        view! {
                            <div class="cat">
                                <span class="cat-label">{g.label}</span>
                                {g.items
                                    .iter()
                                    .map(|it| {
                                        let name = it.name;
                                        let sum = tools::find(name).map(|d| d.summary).unwrap_or_default();
                                        view! {
                                            <button class="cat-item" on:click=move |_| navigate(&Route::Docs(name.to_string()))>
                                                <Icon id=it.icon size=15 />
                                                <span class="cat-name">{name}</span>
                                                <span class="cat-sum">{sum}</span>
                                            </button>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

#[component]
pub fn Overview() -> impl IntoView {
    view! {
        <DocHead
            title="Getting Started"
            lead="Three ways to use whatsmyip: the web dashboard, a one-line curl from any terminal, or the JSON API from your own code."
        />
        <div class="ways">
            {WAYS
                .iter()
                .map(|(icon, t, d, cta, target)| {
                    let route = go_doc(target);
                    view! {
                        <button class="dc-card way" on:click=move |_| navigate(&route)>
                            <span class="way-icon"><Icon id=*icon size=19 /></span>
                            <span class="way-t">{*t}</span>
                            <span class="way-d">{*d}</span>
                            <span class="way-cta">{*cta}<Icon id="i-arrow" size=13 /></span>
                        </button>
                    }
                })
                .collect_view()}
        </div>
        <Catalogue />
    }
}

#[component]
pub fn Cli() -> impl IntoView {
    let steps = CLI_STEPS
        .iter()
        .enumerate()
        .map(|(i, (t, d, cmd, out))| {
            view! {
                <div class="step">
                    <span class="step-n">{(i + 1).to_string()}</span>
                    <div class="step-body">
                        <span class="step-t">{*t}</span>
                        <span class="step-d">{*d}</span>
                        <div class="dc-term bordered">
                            <span class="dc-prompt">"$ "</span>{*cmd}
                            {(!out.is_empty()).then(|| view! { <div class="dc-out">{*out}</div> })}
                            <CopyButton text=cmd.to_string() dark=true />
                        </div>
                    </div>
                </div>
            }
        })
        .collect_view();
    view! {
        <DocHead
            title="CLI Quickstart"
            lead="No install required. Any HTTP client works. The server detects curl, wget and HTTPie and replies with plain text instead of HTML."
        />
        {steps}
        <div class="dc-sec">
            <span class="dc-label">"FLAGS & HEADERS"</span>
            <div class="dc-table">
                <div class="dc-th cols-flags"><span>"OPTION"</span><span>"DEFAULT"</span><span>"EFFECT"</span></div>
                {CLI_FLAGS
                    .iter()
                    .map(|(k, d, e)| view! {
                        <div class="dc-tr cols-flags"><span class="dc-mono">{*k}</span><span class="dc-mono-2">{*d}</span><span class="dc-muted">{*e}</span></div>
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

#[component]
fn EndpointRow(e: &'static Endpoint, #[prop(optional)] start_open: bool) -> impl IntoView {
    let open = RwSignal::new(start_open);
    let method_class = if e.method == "POST" {
        "ep-m post"
    } else {
        "ep-m get"
    };
    let params: Vec<_> = if e.params.is_empty() {
        vec![("None", "", "No parameters")]
    } else {
        e.params.to_vec()
    };
    view! {
        <div class="ep" class:open=move || open.get()>
            <button class="ep-head" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                <span class=method_class>{e.method}</span>
                <span class="ep-path">{e.path}</span>
                <span class="ep-d">{e.desc}</span>
                <span class="ep-chev" style="display:flex;"><Icon id="i-chev" size=14 /></span>
            </button>
            <Show when=move || open.get()>
                <div class="ep-body">
                    <div class="ep-col">
                        <span class="ep-cap">"PARAMETERS"</span>
                        {params
                            .iter()
                            .map(|(k, t, d)| view! {
                                <div class="ep-param"><span class="dc-mono">{*k}</span><span class="dc-mono-2">{*t}</span><span class="dc-muted">{*d}</span></div>
                            })
                            .collect_view()}
                        <span class="ep-cap" style="margin-top:6px;">"EXAMPLE"</span>
                        <div class="ep-curl">{example(e)}</div>
                    </div>
                    <div class="ep-col">
                        <span class="ep-cap">"RESPONSE · 200"</span>
                        <div class="ep-res">{e.response}</div>
                    </div>
                </div>
            </Show>
        </div>
    }
}

#[component]
pub fn ApiReference() -> impl IntoView {
    view! {
        <div class="dc-head">
            <h1 class="doc-h1">"API Reference " <span class="api-ver">{API_VERSION}</span></h1>
            <p class="dc-lead">
                "REST over HTTPS. Base URL " <span class="dc-mono" style="font-size:inherit;">{BASE_URL}</span>
                ". Free and anonymous, with 60 requests per minute per IP."
            </p>
        </div>
        <div class="facts">
            {FACTS.iter().map(|(k, v)| view! { <div class="fact"><span class="fact-k">{*k}</span><span class="fact-v">{*v}</span></div> }).collect_view()}
        </div>
        <div class="dc-sec" style="gap:10px;">
            <span class="dc-label">"ENDPOINTS"</span>
            {ENDPOINTS.iter().enumerate().map(|(i, e)| view! { <EndpointRow e=e start_open=i == 0 /> }).collect_view()}
        </div>
        <div class="dc-sec">
            <span class="dc-label">"ERROR CODES"</span>
            <div class="dc-table">
                {ERRORS
                    .iter()
                    .map(|(code, k, d, c)| view! {
                        <div class="dc-tr cols-err">
                            <span style=format!("font-family:'JetBrains Mono',monospace;font-weight:600;color:{c};")>{*code}</span>
                            <span class="dc-mono">{*k}</span>
                            <span class="dc-muted">{*d}</span>
                        </div>
                    })
                    .collect_view()}
            </div>
        </div>
    }
}
