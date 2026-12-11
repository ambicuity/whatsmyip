// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-11
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Your IP Info (`WhatsMyIP.dc.html` lines 204–289): the visitor's address with the
//! results of tools run in this visit. Cards read "not available" until a tool ran.

mod cards;
mod panel;
mod security;

use crate::components::icon::Icon;
use crate::components::tool_loading::ToolLoading;
use crate::pages::values::{NA, copy_flash, field};
use crate::router::navigate;
use crate::visitor::{self, Load, VisitorCtx, use_results, use_visitor};
use leptos::prelude::*;
use shared::labels;
use shared::privacy::network_type;
use shared::route::Route;
use shared::webrtc::{Exposure, exposure};

/// What the loading state says while `/api/ip` is pending.
const LOADING_STEP: &str = "Contacting the API…";
const TOOL: &str = "Your IP Info";

/// `[IPv4]  [SECURE]`: family, and SECURE on an HTTPS page.
fn tag(ip: &str, secure: bool) -> String {
    let family = labels::family(ip);
    if secure {
        format!("[{family}]\u{a0}\u{a0}[SECURE]")
    } else {
        format!("[{family}]")
    }
}

fn ip_row(ctx: VisitorCtx, copy_label: &'static str) -> impl IntoView {
    let info = ctx.info;
    let copied = RwSignal::new(None::<&'static str>);
    let ready_ip = move || {
        info.with(|l| match l {
            Load::Ready(i) => Some(i.ip.clone()),
            _ => None,
        })
    };
    let secure = web_sys::window().is_some_and(|w| w.is_secure_context());
    let done = move || copied.get() == Some("ip");
    view! {
        <div class="ii-row">
            <span class="ii-ip">{move || info.with(|l| field(l, |i| Some(i.ip.clone())))}</span>
            {move || ready_ip().map(|ip| view! { <span class="ii-tag">{tag(&ip, secure)}</span> })}
            <button
                class="ii-copy"
                disabled=move || ready_ip().is_none()
                style:color=move || if done() { "var(--green-text)" } else { "var(--text)" }
                on:click=move |_| {
                    if let Some(ip) = ready_ip() {
                        copy_flash(&ip, "ip", copied);
                    }
                }
            >
                <Icon id="i-copy" size=14 />
                {move || if done() { "COPIED" } else { copy_label }}
            </button>
        </div>
    }
}

/// The "YOUR PUBLIC IDENTIFIER" block; also heads the tracker page, whose button reads
/// "COPY IP".
pub(crate) fn identity(ctx: VisitorCtx, copy_label: &'static str) -> impl IntoView {
    let info = ctx.info;
    let v6 = move || {
        info.with(|l| {
            field(l, |i| {
                Some(i.ipv6.clone().unwrap_or_else(|| "not detected".into()))
            })
        })
    };
    view! {
        <div class="ii-id" data-part="identity">
            <a class="ii-back" href="#/" on:click=move |e| {
                e.prevent_default();
                navigate(&Route::Home);
            }>
                "YOUR PUBLIC IDENTIFIER " <Icon id="i-arrow" size=14 />
            </a>
            {ip_row(ctx, copy_label)}
            <span class="ii-v6">{v6} " [IPv6]"</span>
            {move || ctx.info.with(|l| match l {
                Load::Failed(msg) => Some(view! {
                    <div class="ii-error" role="alert">
                        <span>{msg.clone()}</span>
                        <button class="ii-retry" data-action="retry" on:click=move |_| visitor::refresh(ctx)>"Retry"</button>
                    </div>
                }),
                _ => None,
            })}
        </div>
    }
}

/// The summary bar: ASN • place • latency • WebRTC • DNS • network type (Tor exit, hosting
/// or VPN network, or an ordinary ISP: never a claim that a VPN was detected).
pub(crate) fn summary(ctx: VisitorCtx) -> impl IntoView {
    let info = ctx.info;
    let leak = use_results().leak;
    let latency = move || {
        ctx.latency_ms
            .get()
            .map_or_else(|| NA.to_string(), |ms| format!("{}ms", ms.round()))
    };
    let webrtc = move || {
        leak.with(|l| match l.as_ref().and_then(exposure) {
            None => NA.to_string(),
            Some(Exposure::Hidden) => "Safe".into(),
            Some(Exposure::LocalIp) => "Local IP exposed".into(),
            Some(Exposure::PublicIp) => "Leaking".into(),
        })
    };
    let dns = move || {
        leak.with(|l| {
            l.as_ref()
                .and_then(|l| l.dns_leaks)
                .map_or_else(|| NA.to_string(), |n| format!("{n} Leaks"))
        })
    };
    let network =
        move || info.with(|l| field(l, |i| network_type(i.privacy.as_ref()).map(str::to_string)));
    let dot = || view! { <span class="ii-dot">"•"</span> };
    view! {
        <div class="ii-summary" data-part="summary">
            <span>{move || info.with(|l| field(l, labels::asn_short))}</span>
            {dot()}
            <span>{move || info.with(|l| field(l, labels::place))}</span>
            {dot()}
            <span>"Latency: " {latency}</span>
            {dot()}
            <span>"WebRTC: " {webrtc}</span>
            {dot()}
            <span>"DNS: " {dns}</span>
            {dot()}
            <span data-part="network-type">"Network type: " {network}</span>
        </div>
    }
}

#[component]
pub fn IpInfoView() -> impl IntoView {
    let ctx = use_visitor();
    move || {
        if ctx.info.with(|l| matches!(l, Load::Loading)) {
            return view! { <ToolLoading tool=TOOL step=LOADING_STEP /> }.into_any();
        }
        view! {
            <div class="ii">
                {identity(ctx, "COPY")}
                {summary(ctx)}
                {panel::globe_panel(ctx.info)}
                <div class="ii-cards">
                    {cards::speed_card()}
                    {cards::leak_card(ctx.info)}
                    {cards::latency_card()}
                </div>
                <div class="ii-lower">
                    {security::security_card()}
                    {security::cli_card()}
                </div>
            </div>
        }
        .into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::tag;

    #[test]
    fn tag_reads_family_and_secure() {
        assert_eq!(tag("198.51.100.7", true), "[IPv4]\u{a0}\u{a0}[SECURE]");
        assert_eq!(tag("2001:db8::1", false), "[IPv6]");
    }
}
