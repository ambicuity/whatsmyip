// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! One tool's documentation page.

use super::CopyButton;
use crate::components::icon::Icon;
use crate::content::tools::{ToolDoc, api_line, cli_line};
use crate::router::navigate;
use crate::storage;
use leptos::prelude::*;
use shared::catalogue::{DOC_TOOL_GROUPS, tool_for_doc};
use shared::route::Route;

fn group_and_icon(name: &str) -> (&'static str, &'static str) {
    DOC_TOOL_GROUPS
        .iter()
        .find_map(|g| {
            g.items
                .iter()
                .find(|i| i.name == name)
                .map(|i| (g.label, i.icon))
        })
        .unwrap_or(("", "i-file"))
}

#[component]
fn Fields(doc: &'static ToolDoc) -> impl IntoView {
    view! {
        <div class="dc-sec">
            <span class="dc-label">"RESULT FIELDS"</span>
            <div class="dc-table">
                <div class="dc-th cols-fields"><span>"FIELD"</span><span>"TYPE"</span><span>"MEANING"</span></div>
                {doc.fields
                    .iter()
                    .map(|(k, t, d)| view! {
                        <div class="dc-tr cols-fields"><span class="dc-mono">{*k}</span><span class="dc-mono-2">{*t}</span><span class="dc-muted">{*d}</span></div>
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

#[component]
fn Related(doc: &'static ToolDoc) -> impl IntoView {
    view! {
        <div class="plain-card" style="gap:6px;">
            <span class="dc-label" style="margin-bottom:4px;">"RELATED TOOLS"</span>
            {doc.related
                .iter()
                .map(|name| {
                    let name = *name;
                    let (_, icon) = group_and_icon(name);
                    view! {
                        <button class="rel-tool" on:click=move |_| navigate(&Route::Docs(name.to_string()))>
                            <Icon id=icon size=15 /><span>{name}</span><Icon id="i-arrow" size=13 />
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn ToolPage(doc: &'static ToolDoc) -> impl IntoView {
    let (group, icon) = group_and_icon(doc.name);
    let cli = cli_line(doc);
    let open_tool = move |_| {
        let tool = tool_for_doc(doc.name).unwrap_or(doc.name);
        storage::set_last_tool(tool);
        navigate(&Route::Tool(tool.to_string()));
    };
    view! {
        <div class="tool-head">
            <div class="tool-title">
                <span class="tool-group">{group}</span>
                <h1 class="doc-h1 tool-h1"><Icon id=icon size=30 />{doc.name}</h1>
                <p class="dc-lead">{doc.summary}</p>
            </div>
            <button class="btn-primary" on:click=open_tool>"Open tool"<Icon id="i-arrow" size=15 /></button>
        </div>
        <div class="dc-grid2">
            <div class="dc-card int-card">
                <span class="dc-label">"HOW IT WORKS"</span>
                {doc.how
                    .iter()
                    .enumerate()
                    .map(|(i, t)| view! { <div class="how"><span class="how-n">{(i + 1).to_string()}</span><span class="step-d">{*t}</span></div> })
                    .collect_view()}
            </div>
            <div class="dc-card int-card">
                <span class="dc-label">"RUN IT FROM THE TERMINAL"</span>
                <div class="dc-term"><span class="dc-prompt">"$ "</span>{cli.clone()}<CopyButton text=cli dark=true /></div>
                {api_line(doc).map(|(method, path)| view! {
                    <div class="ep-line">
                        <span class="ep-m" class:get=method == "GET" class:post=method == "POST" style="padding:2px 8px;">{method}</span>
                        <span class="dc-mono" style="font-size:13.5px;">{path}</span>
                    </div>
                })}
            </div>
        </div>
        <Fields doc=doc />
        <div class="dc-grid2">
            <div class="plain-card">
                <span class="dc-label">"READING THE RESULT"</span>
                {doc.tips.iter().map(|t| view! { <div class="tip"><Icon id="i-check" size=15 /><span>{*t}</span></div> }).collect_view()}
            </div>
            <Related doc=doc />
        </div>
    }
}
