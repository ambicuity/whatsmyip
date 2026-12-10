// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-09
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Status Browser": Service Status and Browser Information share one page. Opening it
//! asks only our own API (`/api/health`, `/api/headers`); everything else is read locally.

mod client;
mod service;
mod tls;

pub use client::{ClientCard, GlCard, ViewportCard};
pub use service::{
    Gateways, Health, HealthBuilds, ServiceCard, ServiceState, active_polls, mean_ms,
};
pub use tls::{HeadersCard, HeadersState, LOCK_ICON, TlsCard};

use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::research::Query;
use crate::pages::values::NA;
use crate::probe::{navigator, timing};
use crate::theme::{Theme, ThemeCtx};
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;
use shared::browser;
use shared::labels;
use shared::settings::ThemePref;

pub const SERVICE: &str = "Service Status";
pub const BROWSER: &str = "Browser Information";

/// The visitor's address, when known.
fn visitor_ip() -> Signal<Option<String>> {
    let visitor = use_context::<VisitorCtx>();
    Signal::derive(move || {
        visitor.and_then(|v| {
            v.info.with(|l| match l {
                Load::Ready(i) => Some(i.ip.clone()),
                _ => None,
            })
        })
    })
}

fn theme_switch() -> impl IntoView {
    let theme = use_context::<ThemeCtx>();
    let dark = move || theme.is_none_or(|t| t.effective.get() == Theme::Dark);
    let set = move |pref: ThemePref| {
        if let Some(t) = theme {
            t.set_pref(pref);
        }
    };
    view! {
        <div class="br-themes">
            <button title="Dark" class:on=dark on:click=move |_| set(ThemePref::Dark)><Icon id="i-moon" size=16 /></button>
            <button title="Light" class:on=move || !dark() on:click=move |_| set(ThemePref::Light)><Icon id="i-sun" size=16 /></button>
        </div>
    }
}

fn header(ip: Signal<Option<String>>) -> impl IntoView {
    let shown = move || ip.get().unwrap_or_else(|| NA.to_string());
    let family = move || ip.get().map(|i| format!("[{}]", labels::family(&i)));
    view! {
        <div class="br-top">
            <div class="br-intro">
                <h1 class="br-h1">"SERVICE STATUS & BROWSER INFORMATION"</h1>
                <p class="br-lead">"Real-time telemetry, Rust Axum performance, TLS fingerprinting, and client browser diagnostics"</p>
            </div>
            <div class="br-top-right">
                {theme_switch()}
                <span class="br-ipchip">"IP:\u{a0}"<span class="br-ipchip-v">{shown}</span>"\u{a0}"<span class="br-ipchip-f">{family}</span></span>
            </div>
        </div>
    }
}

fn chip(icon: AnyView, k: &'static str, v: Signal<String>) -> impl IntoView {
    view! {
        <span class="br-chip">{icon}{k}": "<span class="br-chip-v" class:na=move || v.with(|v| v == NA)>{v}</span></span>
    }
}

fn chips(service: ServiceState, hop: Option<String>) -> impl IntoView {
    let na = Signal::derive(|| NA.to_string());
    let geo = Signal::derive(move || match service.health.get() {
        Query::Done(Health {
            geoip: HealthBuilds { city: Some(_) },
        }) => "Loaded".to_string(),
        _ => NA.to_string(),
    });
    let h3 = match hop.as_deref().and_then(browser::protocol_label) {
        Some(("HTTP/3 (QUIC)", _)) => "Active".to_string(),
        Some((label, _)) => format!("Not used ({})", label),
        None => NA.to_string(),
    };
    let lock = view! { <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" inner_html=LOCK_ICON></svg> };
    view! {
        <div class="br-chips">
            {chip(view! { <Icon id="i-activity" size=14 /> }.into_any(), "API Uptime", Signal::derive(move || service.uptime().unwrap_or_else(|| NA.to_string())))}
            {chip(view! { <Icon id="icon-globe" size=14 /> }.into_any(), "GeoIP Engine", geo)}
            {chip(lock.into_any(), "TLS Version", na)}
            {chip(view! { <Icon id="i-lr" size=14 /> }.into_any(), "HTTP/3", Signal::derive(move || h3.clone()))}
            {chip(view! { <Icon id="icon-globe" size=14 /> }.into_any(), "Server Region", na)}
        </div>
    }
}

fn gateways(ip: Signal<Option<String>>) -> Gateways {
    let family = move || ip.get().map(|i| labels::family(&i));
    Gateways {
        v4: Signal::derive(move || match family() {
            Some("IPv4") => "Active".to_string(),
            _ => NA.to_string(),
        }),
        v6: Signal::derive(move || match family() {
            Some("IPv6") => "Active".to_string(),
            Some(_) => "not detected".to_string(),
            None => NA.to_string(),
        }),
    }
}

#[component]
pub fn BrowserPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let service = ServiceState::new();
    service.start();
    let headers = HeadersState::new();
    headers.load();
    let (nav, hop, ip) = (navigator::read(), timing::next_hop(), visitor_ip());
    fit::refit_on(move || {
        service.health.track();
        headers.query.track();
    });
    let is = move |name: &'static str| Signal::derive(move || tool.get() == name);
    view! {
        <div class="br" data-screen="browser">
            {header(ip)}
            {chips(service, hop.clone())}
            <div class="br-grid">
                <ServiceCard state=service active=is(SERVICE) gateways=gateways(ip) />
                <ClientCard nav=nav active=is(BROWSER) />
                <ViewportCard />
                <GlCard />
                <TlsCard next_hop=hop />
                <HeadersCard state=headers />
            </div>
        </div>
    }
}
