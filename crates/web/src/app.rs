// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Root component: providers, header and the page switch.

use crate::components::header::{Header, HeaderStatus, NavKey};
use crate::components::offline::provide_network;
use crate::components::search::PendingInput;
use crate::pages::dashboard::{Dashboard, DrawerCtx, NotAvailable};
use crate::pages::docs::DocsPage;
use crate::pages::settings::SettingsPage;
use crate::{router, shortcuts, theme};
use leptos::prelude::*;
use shared::route::Route;

fn nav_key(route: &Route) -> NavKey {
    match route {
        Route::Home => NavKey::Home,
        Route::Docs(_) => NavKey::Docs,
        Route::Settings(_) => NavKey::Settings,
        Route::Dashboard | Route::Tool(_) | Route::NotFound(_) => NavKey::Dashboard,
    }
}

/// Pages with a sidebar get the drawer button on narrow screens.
fn has_sidebar(route: &Route) -> bool {
    !matches!(route, Route::Home)
}

#[component]
pub fn App() -> impl IntoView {
    router::provide_router();
    let theme = theme::provide_theme();
    let drawer = RwSignal::new(false);
    provide_context(DrawerCtx(drawer));
    provide_context(PendingInput(RwSignal::new(None)));
    shortcuts::install(theme);
    let route = router::use_route();
    let active = Signal::derive(move || nav_key(&route.get()));
    let online = provide_network().0;
    let status = Signal::derive(move || {
        if online.get() {
            HeaderStatus::Live
        } else {
            HeaderStatus::Offline
        }
    });
    let on_menu = Callback::new(move |_| drawer.set(!drawer.get_untracked()));
    let page = move || match route.get() {
        Route::Dashboard => {
            let none: Option<String> = None;
            view! { <Dashboard tool=none /> }.into_any()
        }
        Route::Tool(name) => view! { <Dashboard tool=Some(name) /> }.into_any(),
        Route::Home => view! { <main class="page"><NotAvailable title="Home" /></main> }.into_any(),
        Route::Settings(p) => view! { <SettingsPage section=p /> }.into_any(),
        Route::Docs(p) => view! { <DocsPage page=p /> }.into_any(),
        Route::NotFound(p) => {
            let none: Option<String> = None;
            view! { <Dashboard tool=none not_found=p /> }.into_any()
        }
    };
    view! {
        <div class="app">
            {move || {
                if has_sidebar(&route.get()) {
                    view! { <Header active=active status=status on_menu=on_menu /> }.into_any()
                } else {
                    view! { <Header active=active status=status /> }.into_any()
                }
            }}
            {page}
        </div>
    }
}
