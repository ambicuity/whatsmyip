// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Header search box and results, ported from `Site Header.dc.html` and `matchesFor`.

use crate::components::icon::Icon;
use crate::router::navigate;
use crate::storage;
use leptos::prelude::*;
use shared::route::Route;
use shared::search::{Match, Target, search};

/// Most results shown, as in the design.
const MAX_RESULTS: usize = 8;

/// Text a search result hands to a tool (e.g. an IP for Bulk IP Lookup): `(tool, input)`.
/// Provided by `App`; tools read it in Phase 3.
#[derive(Clone, Copy)]
pub struct PendingInput(pub RwSignal<Option<(String, String)>>);

fn open(m: Match, pending: RwSignal<Option<(String, String)>>) {
    match m.target {
        Target::Tool(name) => {
            pending.set(m.input.map(|i| (name.to_string(), i)));
            storage::set_last_tool(name);
            navigate(&Route::Tool(name.to_string()));
        }
        Target::Doc(name) => navigate(&Route::Docs(name.to_string())),
    }
}

fn label(m: &Match) -> &'static str {
    match m.target {
        Target::Tool(n) | Target::Doc(n) => n,
    }
}

#[component]
fn Results(matches: Memo<Vec<Match>>, on_pick: Callback<Match>) -> impl IntoView {
    view! {
        <div class="hdr-results" role="listbox" aria-label="Search results">
            <For
                each=move || matches.get().into_iter().enumerate()
                key=|(i, m)| (*i, label(m))
                children=move |(i, m)| {
                    let name = label(&m);
                    let group = m.group;
                    let icon = m.icon;
                    view! {
                        <button
                            role="option"
                            aria-selected=(i == 0).to_string()
                            class="hdr-result"
                            style:background=if i == 0 { "var(--active)" } else { "transparent" }
                            on:click=move |_| on_pick.run(m.clone())
                        >
                            <Icon id=icon style="color:var(--text-2);flex-shrink:0;" />
                            <span class="hdr-result-label">{name}</span>
                            <span class="hdr-result-group">{group}</span>
                        </button>
                    }
                }
            />
        </div>
    }
}

/// The header search field. Enter opens the first result; Escape clears.
#[component]
pub fn Search() -> impl IntoView {
    let pending = expect_context::<PendingInput>().0;
    let query = RwSignal::new(String::new());
    let matches = Memo::new(move |_| search(&query.get(), MAX_RESULTS));
    let on_pick = Callback::new(move |m: Match| {
        query.set(String::new());
        open(m, pending);
    });
    let on_key = move |e: web_sys::KeyboardEvent| match e.key().as_str() {
        "Enter" => {
            if let Some(first) = matches.get_untracked().into_iter().next() {
                e.prevent_default();
                on_pick.run(first);
            }
        }
        "Escape" => query.set(String::new()),
        _ => {}
    };
    view! {
        <div class="hdr-search">
            <div class="hdr-search-box">
                <Icon id="i-search" style="color:var(--text-2);flex-shrink:0;" />
                <input
                    type="search"
                    aria-label="Search tools, docs, IP or ASN"
                    placeholder="Search tools, docs, IP or ASN…"
                    autocomplete="off"
                    spellcheck="false"
                    prop:value=move || query.get()
                    on:input=move |e| query.set(event_target_value(&e))
                    on:keydown=on_key
                />
                <span class="hdr-kbd" aria-hidden="true">"/"</span>
            </div>
            <Show when=move || !matches.get().is_empty()>
                <Results matches=matches on_pick=on_pick />
            </Show>
        </div>
    }
}
