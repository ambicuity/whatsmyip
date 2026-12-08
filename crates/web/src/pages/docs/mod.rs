// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Documentation pages (`Docs.dc.html`, docs mode).

mod general;
mod start;
mod tool;

use crate::components::doc_layout::{DocMode, DocShell};
use crate::components::icon::Icon;
use leptos::prelude::*;

/// How long a copy button shows its tick, in milliseconds.
const COPIED_MS: u64 = 1500;

/// Page heading and lead paragraph.
#[component]
fn DocHead(
    #[prop(into)] title: String,
    #[prop(into)] lead: String,
    /// The design's plain lead (normal line height) used on Changelog, Privacy and Shortcuts.
    #[prop(optional)]
    plain: bool,
) -> impl IntoView {
    view! {
        <div class="dc-head">
            <h1 class="doc-h1">{title}</h1>
            <p class="dc-lead" class:plain=plain>{lead}</p>
        </div>
    }
}

/// Copies `text` to the clipboard; shows a tick for a moment. `dark` is the terminal style.
#[component]
fn CopyButton(text: String, #[prop(optional)] dark: bool) -> impl IntoView {
    let copied = RwSignal::new(false);
    let on_click = move |_| {
        let Some(clipboard) = web_sys::window().map(|w| w.navigator().clipboard()) else {
            return;
        };
        // The promise is not awaited: the tick is shown at once and clears itself.
        let _pending = clipboard.write_text(&text);
        copied.set(true);
        set_timeout(
            move || copied.set(false),
            std::time::Duration::from_millis(COPIED_MS),
        );
    };
    let idle = if dark { "#94A3B8" } else { "var(--text-2)" };
    let done = if dark { "#34D399" } else { "var(--green-text)" };
    view! {
        <button
            class=if dark { "dc-copy-dark" } else { "dc-copy" }
            title="Copy"
            aria-label="Copy"
            style:color=move || if copied.get() { done } else { idle }
            on:click=on_click
        >
            {move || {
                let id = if copied.get() { "i-check" } else { "i-copy" };
                view! { <Icon id=id size=if dark { 14 } else { 15 } /> }
            }}
        </button>
    }
}

fn page_view(page: &str) -> AnyView {
    match page {
        "About" => view! { <general::About /> }.into_any(),
        "Acknowledgements" => view! { <general::Acknowledgements /> }.into_any(),
        "Changelog" => view! { <general::Changelog /> }.into_any(),
        "Privacy Policy" => view! { <general::Privacy /> }.into_any(),
        "Keyboard Shortcuts" => view! { <general::Shortcuts /> }.into_any(),
        "Overview" => view! { <start::Overview /> }.into_any(),
        "CLI Quickstart" => view! { <start::Cli /> }.into_any(),
        "API Reference" => view! { <start::ApiReference /> }.into_any(),
        other => match crate::content::tools::find(other) {
            Some(doc) => view! { <tool::ToolPage doc=doc /> }.into_any(),
            None => view! { <DocHead title="Page not found" lead="There is no documentation page with that name." /> }
                .into_any(),
        },
    }
}

/// One documentation page inside the docs layout.
#[component]
pub fn DocsPage(#[prop(into)] page: Signal<String>) -> impl IntoView {
    view! {
        <DocShell mode=DocMode::Docs page=page>
            {move || page_view(&page.get())}
        </DocShell>
    }
}
