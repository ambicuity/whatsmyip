// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Collapsible tool list, ported from the dashboard `<aside>` in `WhatsMyIP.dc.html`.

use crate::components::icon::{Icon, WebRtcDot};
use leptos::prelude::*;
use shared::catalogue::{Group, Item};

#[component]
fn SidebarItem(
    item: Item,
    current: Signal<Option<String>>,
    on_pick: Callback<String>,
) -> impl IntoView {
    let on = move || current.get().as_deref() == Some(item.name);
    let icon = if item.icon == "webrtc" {
        view! { <WebRtcDot /> }.into_any()
    } else {
        view! { <Icon id=item.icon style="color:var(--text-label);flex-shrink:0;" /> }.into_any()
    };
    view! {
        <button
            class="side-item"
            data-tool=item.name
            aria-current=move || on().then_some("page")
            on:click=move |_| on_pick.run(item.name.to_string())
            style:background=move || if on() { "var(--active)" } else { "transparent" }
            style:font-weight=move || if on() { "600" } else { "400" }
        >
            {icon}
            {item.name}
        </button>
    }
}

#[component]
fn SidebarGroup(
    group: Group,
    current: Signal<Option<String>>,
    on_pick: Callback<String>,
) -> impl IntoView {
    let open = RwSignal::new(true);
    view! {
        <div style="display:flex;flex-direction:column;gap:1px;">
            <button
                class="side-group"
                data-group=group.id
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.set(!open.get_untracked())
            >
                <Icon
                    id="i-chev"
                    size=13
                    style="transition:transform .15s;"
                />
                {group.label}
            </button>
            <Show when=move || open.get()>
                {group
                    .items
                    .iter()
                    .map(|item| view! { <SidebarItem item=*item current=current on_pick=on_pick /> })
                    .collect_view()}
            </Show>
        </div>
    }
}

/// Tool groups; `current` is highlighted and `on_pick` receives a tool name.
#[component]
pub fn Sidebar(
    groups: &'static [Group],
    #[prop(into)] current: Signal<Option<String>>,
    on_pick: Callback<String>,
) -> impl IntoView {
    groups
        .iter()
        .map(|g| view! { <SidebarGroup group=*g current=current on_pick=on_pick /> })
        .collect_view()
}
