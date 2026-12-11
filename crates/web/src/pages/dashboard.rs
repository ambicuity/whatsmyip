// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.15 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Dashboard frame: sidebar (a drawer below 900 px) and the selected tool.

use crate::components::fit;
use crate::components::offline::Online;
use crate::components::search::PendingInput;
use crate::components::sidebar::Sidebar;
use crate::components::sponsors::SponsorStrip;
use crate::pages::browser::{self, BrowserPage};
use crate::pages::calc::{self, CalcPage};
use crate::pages::connectivity::{self, ConnectivityPage};
use crate::pages::dns::{self, DnsPage};
use crate::pages::ip_info::IpInfoView;
use crate::pages::leak::{self, LeakPage};
use crate::pages::mtr::{self, MtrPage, PingPage};
use crate::pages::research::{self, MailPage, ResearchPage};
use crate::pages::security::{self, PortsPage, SecurityPage, TlsPage};
use crate::pages::snapshots::{self, SnapshotsPage};
use crate::pages::speed::{self, SpeedPage};
use crate::pages::status::{StatusKind, StatusPage};
use crate::pages::trackers::{self, TrackersPage};
use crate::router::navigate;
use crate::storage;
use crate::visitor::{use_results, use_visitor};
use leptos::prelude::*;
use shared::catalogue::TOOL_GROUPS;
use shared::route::Route;

/// Tool shown when the dashboard opens with no tool selected.
pub const DEFAULT_TOOL: &str = "Your IP Info";

/// Whether the narrow-screen drawer is open. Provided by `App`.
#[derive(Clone, Copy)]
pub struct DrawerCtx(pub RwSignal<bool>);

/// Shown for anything not built yet. Never shows sample data.
#[component]
pub fn NotAvailable(#[prop(into)] title: Signal<String>) -> impl IntoView {
    view! {
        <section class="empty-state">
            <h1>{title}</h1>
            <p>"This tool is being built."</p>
        </section>
    }
}

/// The selected tool's page; tools not built yet say so.
/// Which page serves a tool; several tools share one page, as the design's `PAGE` map does.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    IpInfo,
    Calc,
    Research,
    Browser,
    Trackers,
    Security,
    Snapshots,
    Connectivity,
    Leak,
    Speed,
    Mtr,
    Ping,
    Tls,
    Ports,
    Mail,
    Dns,
    Other,
}

fn page_of(tool: &str) -> Page {
    match tool {
        DEFAULT_TOOL => Page::IpInfo,
        calc::CALC | calc::BULK => Page::Calc,
        research::WHOIS | research::ASN | research::MAC => Page::Research,
        browser::SERVICE | browser::BROWSER => Page::Browser,
        trackers::TRACKERS => Page::Trackers,
        t if security::TOOLS.contains(&t) => Page::Security,
        snapshots::SNAPSHOTS => Page::Snapshots,
        connectivity::CONNECTIVITY => Page::Connectivity,
        leak::WEBRTC | leak::DNS_LEAK => Page::Leak,
        speed::SPEED | speed::LATENCY => Page::Speed,
        mtr::MTR | mtr::ROUTING => Page::Mtr,
        mtr::PING => Page::Ping,
        security::TLS_CHECK => Page::Tls,
        security::PORT_CHECK => Page::Ports,
        research::EMAIL_HEADERS => Page::Mail,
        dns::DNS | dns::CENSORSHIP => Page::Dns,
        _ => Page::Other,
    }
}

fn tool_view(current: Signal<Option<String>>) -> AnyView {
    let page = Memo::new(move |_| current.with(|t| page_of(t.as_deref().unwrap_or_default())));
    let name = Signal::derive(move || current.get().unwrap_or_default());
    (move || match page.get() {
        Page::IpInfo => view! { <IpInfoView /> }.into_any(),
        Page::Calc => view! { <CalcPage tool=name /> }.into_any(),
        Page::Research => view! { <ResearchPage tool=name /> }.into_any(),
        Page::Browser => view! { <BrowserPage tool=name /> }.into_any(),
        Page::Trackers => view! { <TrackersPage tool=name /> }.into_any(),
        Page::Security => view! { <SecurityPage tool=name /> }.into_any(),
        Page::Snapshots => view! { <SnapshotsPage /> }.into_any(),
        Page::Connectivity => view! { <ConnectivityPage tool=name /> }.into_any(),
        Page::Leak => view! { <LeakPage tool=name /> }.into_any(),
        Page::Speed => view! { <SpeedPage tool=name /> }.into_any(),
        Page::Mtr => view! { <MtrPage tool=name /> }.into_any(),
        Page::Ping => view! { <PingPage /> }.into_any(),
        Page::Tls => view! { <TlsPage /> }.into_any(),
        Page::Ports => view! { <PortsPage /> }.into_any(),
        Page::Mail => view! { <MailPage /> }.into_any(),
        Page::Dns => view! { <DnsPage tool=name /> }.into_any(),
        Page::Other => view! { <NotAvailable title=name /> }.into_any(),
    })
    .into_any()
}

#[component]
pub fn Dashboard(
    #[prop(into)] tool: Signal<Option<String>>,
    /// The unknown path when the route did not match.
    #[prop(optional)]
    not_found: Option<String>,
) -> impl IntoView {
    let drawer = expect_context::<DrawerCtx>().0;
    let online = expect_context::<Online>().0;
    let pending = expect_context::<PendingInput>().0;
    let current =
        Signal::derive(move || Some(tool.get().unwrap_or_else(|| DEFAULT_TOOL.to_string())));
    let on_pick = Callback::new(move |name: String| {
        storage::set_last_tool(&name);
        drawer.set(false);
        navigate(&Route::Tool(name));
    });
    let fit_node = NodeRef::<leptos::html::Div>::new();
    let refit = fit::Refit::new();
    provide_context(refit);
    let (visitor, results) = (use_visitor(), use_results());
    fit::install(fit_node, fit::fit_tool, move || {
        current.track();
        refit.track();
        online.track();
        visitor.info.track();
        results.speed.track();
        results.leak.track();
        results.latency.track();
        results.security.track();
        results.trackers.track();
        results.fingerprint.track();
        results.connectivity.track();
    });
    view! {
        <div class="dash">
            <Show when=move || drawer.get()>
                <div class="dash-scrim" on:click=move |_| drawer.set(false)></div>
            </Show>
            <aside class="dash-aside" class:open=move || drawer.get()>
                <Sidebar groups=TOOL_GROUPS current=current on_pick=on_pick />
            </aside>
            <main
                class="dash-main"
                data-pending-input=move || {
                    let tool = current.get();
                    pending.get().filter(|(t, _)| Some(t) == tool.as_ref()).map(|(_, input)| input)
                }
            >
                <div class="dash-fit" node_ref=fit_node>
                {move || match (online.get(), not_found.clone()) {
                    (false, _) => view! { <StatusPage kind=StatusKind::Offline /> }.into_any(),
                    (true, Some(path)) => view! { <StatusPage kind=StatusKind::NotFound(path) /> }.into_any(),
                    (true, None) => tool_view(current),
                }}
                </div>
                <SponsorStrip />
            </main>
        </div>
    }
}
