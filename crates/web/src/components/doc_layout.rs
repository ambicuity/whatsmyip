// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Layout shared by the Docs and Settings pages (`Docs.dc.html`): sidebar, breadcrumb,
//! content and the Previous / Next footer.

use crate::components::icon::Icon;
use crate::components::sponsors::SponsorStrip;
use crate::pages::dashboard::DrawerCtx;
use crate::router::navigate;
use leptos::prelude::*;
use shared::catalogue::{DOC_GROUPS, DOC_TOOL_GROUPS, Group, Item, SETTING_SECTIONS};
use shared::route::Route;

/// Date shown in every page footer.
pub const LAST_UPDATED: &str = "Last updated Dec 8, 2026";

/// Which side of the layout is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocMode {
    Docs,
    Settings,
}

/// A sidebar group: label, entries, and whether it can be folded (design: `c: 1`).
#[derive(Debug, Clone)]
struct SideGroup {
    id: &'static str,
    label: &'static str,
    items: Vec<Item>,
    collapsible: bool,
}

fn side_groups(mode: DocMode) -> Vec<SideGroup> {
    let from = |g: &Group, collapsible: bool| SideGroup {
        id: g.id,
        label: g.label,
        items: g.items.to_vec(),
        collapsible,
    };
    match mode {
        DocMode::Settings => vec![SideGroup {
            id: "set",
            label: "SETTINGS",
            items: SETTING_SECTIONS
                .iter()
                .map(|s| Item {
                    name: s.id,
                    icon: s.icon,
                })
                .collect(),
            collapsible: false,
        }],
        DocMode::Docs => DOC_GROUPS
            .iter()
            .map(|g| from(g, false))
            .chain(DOC_TOOL_GROUPS.iter().map(|g| from(g, g.id != "ip")))
            .collect(),
    }
}

/// Every page in sidebar order; drives Previous / Next.
pub fn page_order(mode: DocMode) -> Vec<&'static str> {
    side_groups(mode)
        .into_iter()
        .flat_map(|g| g.items)
        .map(|i| i.name)
        .collect()
}

fn route(mode: DocMode, page: &str) -> Route {
    match mode {
        DocMode::Docs => Route::Docs(page.to_string()),
        DocMode::Settings => Route::Settings(page.to_string()),
    }
}

#[component]
fn SideGroupView(group: SideGroup, mode: DocMode, page: Signal<String>) -> impl IntoView {
    let names: Vec<&'static str> = group.items.iter().map(|i| i.name).collect();
    let contains_page = Memo::new(move |_| names.contains(&page.get().as_str()));
    let folded = RwSignal::new(None::<bool>);
    let collapsible = group.collapsible;
    let open = Signal::derive(move || {
        !collapsible || folded.get().map_or_else(|| contains_page.get(), |f| !f)
    });
    let drawer = expect_context::<DrawerCtx>().0;
    let items = group.items.clone();
    view! {
        <div style="display:flex;flex-direction:column;gap:2px;">
            <button
                class="doc-group"
                data-group=group.id
                aria-expanded=move || open.get().to_string()
                style:cursor=if collapsible { "pointer" } else { "default" }
                on:click=move |_| if collapsible { folded.set(Some(open.get_untracked())) }
            >
                {collapsible.then(|| view! { <Icon id="i-chev" size=12 style="transition:transform .15s;" /> })}
                <span style="white-space:nowrap;">{group.label}</span>
            </button>
            <Show when=move || open.get()>
                {items
                    .iter()
                    .map(|item| {
                        let name = item.name;
                        let on = move || page.get() == name;
                        view! {
                            <button
                                class="doc-item"
                                data-page=name
                                aria-current=move || on().then_some("page")
                                style:background=move || if on() { "var(--active)" } else { "transparent" }
                                style:font-weight=move || if on() { "600" } else { "400" }
                                on:click=move |_| {
                                    drawer.set(false);
                                    navigate(&route(mode, name));
                                }
                            >
                                <Icon
                                    id=item.icon
                                    style="flex-shrink:0;"
                                />
                                <span class="doc-item-label">{name}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </Show>
        </div>
    }
}

#[component]
fn PrevNext(mode: DocMode, page: Signal<String>) -> impl IntoView {
    let order = page_order(mode);
    let neighbour = move |step: isize| {
        let order = order.clone();
        move || {
            let idx = order.iter().position(|p| *p == page.get())?;
            let next = idx.checked_add_signed(step)?;
            order.get(next).copied()
        }
    };
    let prev = neighbour(-1);
    let next = neighbour(1);
    view! {
        <div class="doc-footer">
            {move || prev().map(|p| view! {
                <button class="doc-nav" data-nav="prev" on:click=move |_| navigate(&route(mode, p))>
                    <span class="doc-nav-hint">"← Previous"</span>
                    <span class="doc-nav-label">{p}</span>
                </button>
            })}
            <span class="doc-updated">{LAST_UPDATED}</span>
            {move || next().map(|n| view! {
                <button class="doc-nav doc-nav-next" data-nav="next" on:click=move |_| navigate(&route(mode, n))>
                    <span class="doc-nav-hint">"Next →"</span>
                    <span class="doc-nav-label">{n}</span>
                </button>
            })}
        </div>
    }
}

/// Sidebar + breadcrumb + `children` + Previous / Next.
#[component]
pub fn DocShell(
    mode: DocMode,
    #[prop(into)] page: Signal<String>,
    children: Children,
) -> impl IntoView {
    let drawer = expect_context::<DrawerCtx>().0;
    let (crumb, root) = match mode {
        DocMode::Docs => ("Documentation", "About"),
        DocMode::Settings => ("Settings", "General"),
    };
    view! {
        <div class="doc">
            <Show when=move || drawer.get()>
                <div class="dash-scrim" on:click=move |_| drawer.set(false)></div>
            </Show>
            <aside class="doc-aside" class:open=move || drawer.get()>
                {side_groups(mode)
                    .into_iter()
                    .map(|g| view! { <SideGroupView group=g mode=mode page=page /> })
                    .collect_view()}
            </aside>
            <main class="doc-main">
                <div class="doc-col">
                    <div class="doc-crumb">
                        <a href=shared::route::to_hash(&route(mode, root)) on:click=move |e| {
                            e.prevent_default();
                            navigate(&route(mode, root));
                        }>{crumb}</a>
                        <span style="opacity:.6;">"/"</span>
                        <span style="color:var(--text);">{move || page.get()}</span>
                    </div>
                    {children()}
                    <PrevNext mode=mode page=page />
                    <SponsorStrip />
                </div>
            </main>
        </div>
    }
}
