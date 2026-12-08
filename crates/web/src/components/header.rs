// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Site header, ported from `Site Header.dc.html`. Breakpoints live in `style/header.css`.

use crate::components::icon::Icon;
use crate::router::navigate;
use crate::theme::use_theme;
use leptos::prelude::*;
use shared::route::Route;
use shared::settings::ThemePref;

/// Which top-level section is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavKey {
    Home,
    Dashboard,
    Docs,
    Settings,
}

/// Connection state shown under the wordmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderStatus {
    /// Not shown until live checks exist (Phase 3).
    Live,
    Offline,
    Fault,
}

impl HeaderStatus {
    fn text_and_color(self) -> Option<(&'static str, &'static str)> {
        match self {
            HeaderStatus::Live => None,
            HeaderStatus::Offline => Some(("OFFLINE // DISCONNECTED", "var(--amber)")),
            HeaderStatus::Fault => Some(("SERVICE FAULT // 500", "var(--red)")),
        }
    }
}

const NAV: [(&str, &str, NavKey); 4] = [
    ("GLOBE", "icon-globe", NavKey::Home),
    ("ALL TOOLS", "i-grid", NavKey::Dashboard),
    ("DOCS", "i-file", NavKey::Docs),
    ("SETTINGS", "i-settings", NavKey::Settings),
];

const THEMES: [(ThemePref, &str, &str); 3] = [
    (ThemePref::Light, "i-sun", "Light"),
    (ThemePref::Dark, "i-moon", "Night"),
    (ThemePref::System, "i-monitor", "System"),
];

fn route_for(key: NavKey) -> Route {
    match key {
        NavKey::Home => Route::Home,
        NavKey::Dashboard => Route::Dashboard,
        NavKey::Docs => Route::Docs("About".into()),
        NavKey::Settings => Route::Settings("General".into()),
    }
}

#[component]
fn ThemeSwitch() -> impl IntoView {
    let theme = use_theme();
    let buttons = THEMES
        .into_iter()
        .map(|(pref, icon, title)| {
            let on = move || theme.pref() == pref;
            view! {
                <button
                    on:click=move |_| theme.set_pref(pref)
                    title=title
                    aria-label=title
                    aria-pressed=move || on().to_string()
                    style="width:28px;height:28px;display:grid;place-items:center;border:0;border-radius:6px;cursor:pointer;padding:0;"
                    style:background=move || if on() { "var(--active)" } else { "transparent" }
                    style:color=move || if on() { "var(--text)" } else { "var(--text-2)" }
                >
                    <Icon id=icon size=15 />
                </button>
            }
        })
        .collect_view();
    view! {
        <div style="display:flex;gap:2px;margin:14px 0;padding:3px;flex-shrink:0;border-radius:9px;border:1px solid var(--border);background:var(--card);">
            {buttons}
        </div>
    }
}

#[component]
fn NavLinks(active: Signal<NavKey>) -> impl IntoView {
    NAV.into_iter()
        .rev()
        .map(|(label, icon, key)| {
            let on = move || active.get() == key;
            view! {
                <a
                    class="hdr-nav-link"
                    href=shared::route::to_hash(&route_for(key))
                    on:click=move |e| {
                        e.prevent_default();
                        navigate(&route_for(key));
                    }
                    title=label
                    aria-current=move || on().then_some("page")
                    style:color=move || if on() { "var(--text)" } else { "var(--text-label)" }
                    style:box-shadow=move || if on() { "inset 0 -2px 0 var(--text)" } else { "none" }
                >
                    <Icon id=icon size=15 style="flex-shrink:0;" />
                    <span class="hdr-label">{label}</span>
                </a>
            }
        })
        .collect_view()
}

/// The sticky site header. `on_menu` adds the drawer button below 900 px.
#[component]
pub fn Header(
    #[prop(into)] active: Signal<NavKey>,
    #[prop(into)] status: Signal<HeaderStatus>,
    #[prop(optional)] on_menu: Option<Callback<()>>,
    #[prop(optional)] search: Option<ChildrenFn>,
) -> impl IntoView {
    let status_view = move || {
        status.get().text_and_color().map(|(text, color)| {
            view! { <span class="hdr-sub" style:color=color>{text}</span> }
        })
    };
    view! {
        <header class="hdr" data-screen-label="Header">
            {on_menu.map(|cb| view! {
                <button class="hdr-menu" on:click=move |_| cb.run(()) title="Menu" aria-label="Open menu">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                        <path d="M4 6h16M4 12h16M4 18h16"></path>
                    </svg>
                </button>
            })}
            <a
                class="hdr-brand"
                href="#/"
                on:click=move |e| {
                    e.prevent_default();
                    navigate(&Route::Home);
                }
            >
                <img src="logo.png" alt="whatsmyip logo" width="36" height="36" class="hdr-logo" />
                <span style="display:flex;flex-direction:column;gap:2px;min-width:0;">
                    <span class="hdr-word">"whatsmyip.riteshrana.engineer"</span>
                    {status_view}
                </span>
            </a>
            {search.map(|s| s())}
            <nav class="hdr-nav">
                <ThemeSwitch />
                <NavLinks active=active />
            </nav>
        </header>
    }
}
