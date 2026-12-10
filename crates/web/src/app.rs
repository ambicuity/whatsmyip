// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.6 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Root component: providers, header and the page switch.

use crate::components::fabs::Fabs;
use crate::components::footer::SiteFooter;
use crate::components::header::{Header, HeaderStatus, NavKey};
use crate::components::offline::provide_network;
use crate::components::report::{self, ReportPanel};
use crate::components::search::PendingInput;
use crate::components::sponsors::SponsorStrip;
use crate::pages::dashboard::{Dashboard, DrawerCtx};
use crate::pages::docs::DocsPage;
use crate::pages::home::Home;
use crate::pages::report_view::ReportView;
use crate::pages::settings::SettingsPage;
use crate::{router, shortcuts, snapshots, theme, visitor};
use leptos::prelude::*;
use shared::route::Route;

fn nav_key(route: &Route) -> NavKey {
    match route {
        Route::Home => NavKey::Home,
        Route::Docs(_) => NavKey::Docs,
        Route::Settings(_) => NavKey::Settings,
        Route::Dashboard | Route::Tool(_) | Route::Report(_) | Route::NotFound(_) => {
            NavKey::Dashboard
        }
    }
}

/// Pages with a sidebar get the drawer button on narrow screens.
fn has_sidebar(route: &Route) -> bool {
    !matches!(route, Route::Home | Route::Report(_))
}

/// Which page component is mounted. Moving within a section keeps its frame (sidebar,
/// open groups, sidebar scroll); only the content follows the route.
#[derive(Clone, PartialEq)]
enum Section {
    Dashboard,
    Home,
    Settings,
    Docs,
    Report(String),
    NotFound(String),
}

fn section_of(route: &Route) -> Section {
    match route {
        Route::Dashboard | Route::Tool(_) => Section::Dashboard,
        Route::Home => Section::Home,
        Route::Settings(_) => Section::Settings,
        Route::Docs(_) => Section::Docs,
        Route::Report(id) => Section::Report(id.clone()),
        Route::NotFound(p) => Section::NotFound(p.clone()),
    }
}

/// The route's value for one section, keeping the last one while another section shows.
fn follow<T: Clone + PartialEq + Send + Sync + Default + 'static>(
    route: ReadSignal<Route>,
    pick: fn(&Route) -> Option<T>,
) -> Signal<T> {
    Memo::new(move |prev: Option<&T>| {
        route
            .with(pick)
            .unwrap_or_else(|| prev.cloned().unwrap_or_default())
    })
    .into()
}

fn section_view(route: ReadSignal<Route>) -> impl Fn() -> AnyView {
    let section = Memo::new(move |_| section_of(&route.get()));
    let tool = follow(route, |r| match r {
        Route::Tool(name) => Some(Some(name.clone())),
        Route::Dashboard => Some(None),
        _ => None,
    });
    let docs = follow(route, |r| match r {
        Route::Docs(p) => Some(p.clone()),
        _ => None,
    });
    let settings = follow(route, |r| match r {
        Route::Settings(p) => Some(p.clone()),
        _ => None,
    });
    move || match section.get() {
        Section::Dashboard => view! { <Dashboard tool=tool /> }.into_any(),
        Section::Home => view! { <Home /> }.into_any(),
        Section::Settings => view! { <SettingsPage section=settings /> }.into_any(),
        Section::Docs => view! { <DocsPage page=docs /> }.into_any(),
        Section::Report(id) => view! { <ReportView id=id /> }.into_any(),
        Section::NotFound(p) => {
            let none: Option<String> = None;
            view! { <Dashboard tool=none not_found=p /> }.into_any()
        }
    }
}

#[component]
pub fn App() -> impl IntoView {
    router::provide_router();
    let theme = theme::provide_theme();
    let drawer = RwSignal::new(false);
    provide_context(DrawerCtx(drawer));
    provide_context(PendingInput(RwSignal::new(None)));
    visitor::provide_visitor();
    visitor::provide_results();
    snapshots::provide_snapshots();
    report::provide_report();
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
    let side = Memo::new(move |_| has_sidebar(&route.get()));
    let page = section_view(route);
    let home = Memo::new(move |_| matches!(route.get(), Route::Home));
    let fabs =
        Memo::new(move |_| matches!(route.get(), Route::Home | Route::Dashboard | Route::Tool(_)));
    view! {
        <div class="app">
            {move || {
                if side.get() {
                    view! { <Header active=active status=status on_menu=on_menu /> }.into_any()
                } else {
                    view! { <Header active=active status=status /> }.into_any()
                }
            }}
            {page}
            {move || home.get().then(|| view! { <SponsorStrip full=true /> })}
            <SiteFooter />
            {move || fabs.get().then(|| view! { <Fabs /> })}
            <ReportPanel />
        </div>
    }
}
