// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The "YOUR PUBLIC IDENTIFIER" card: address, network and place of this visitor.

use crate::components::icon::Icon;
use crate::pages::values::{LOOKING, NA, copy_flash, field, open_tool};
use crate::router::navigate;
use crate::visitor::{self, Load, VisitorCtx, timezone_label, use_visitor};
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::labels;
use shared::route::Route;

fn arrow(title: &'static str, on_click: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button class="home-arrow" title=title aria-label=title on:click=move |_| on_click()>
            <Icon id="i-arrow" size=14 />
        </button>
    }
}

fn heading(icon: &'static str, label: &'static str, button: impl IntoView) -> impl IntoView {
    view! {
        <div class="home-label">
            <Icon id=icon size=15 style="color:var(--text-2);flex-shrink:0;" />
            {label}
            {button}
        </div>
    }
}

/// The message and a Retry button when `/api/ip` failed.
fn failure(ctx: VisitorCtx) -> impl IntoView {
    move || {
        ctx.info.with(|l| match l {
            Load::Failed(msg) => Some(view! {
                <div class="home-error" role="alert">
                    <span>{msg.clone()}</span>
                    <button
                        class="home-retry"
                        data-action="retry"
                        on:click=move |_| visitor::refresh(ctx)
                    >
                        "Retry"
                    </button>
                </div>
            }),
            _ => None,
        })
    }
}

fn address_block(ctx: VisitorCtx) -> impl IntoView {
    let info = ctx.info;
    let copied = RwSignal::new(None::<&'static str>);
    let ready_ip = move || {
        info.with(|l| match l {
            Load::Ready(i) => Some(i.ip.clone()),
            _ => None,
        })
    };
    let secure = web_sys::window().is_some_and(|w| w.is_secure_context());
    let on_copy = move |_| {
        if let Some(ip) = ready_ip() {
            copy_flash(&ip, "ip", copied);
        }
    };
    let is_copied = move || copied.get() == Some("ip");
    view! {
        <span class="home-ip">{move || info.with(|l| field(l, |i| Some(i.ip.clone())))}</span>
        <div class="home-pills">
            {move || ready_ip().map(|ip| view! { <span class="home-pill ipv4">{labels::family(&ip)}</span> })}
            {secure.then(|| view! { <span class="home-pill green">"SECURE"</span> })}
            <button
                class="home-copy"
                disabled=move || ready_ip().is_none()
                style:color=move || if is_copied() { "var(--green-text)" } else { "var(--text)" }
                on:click=on_copy
            >
                <Icon id="i-copy" size=14 />
                {move || if is_copied() { "COPIED" } else { "COPY IP" }}
            </button>
        </div>
        {failure(ctx)}
        <div class="home-rule" style="margin:14px 0 12px;"></div>
        <div class="home-v6">
            <span class="home-v6-ip">
                {move || info.with(|l| field(l, |i| Some(i.ipv6.clone().unwrap_or_else(|| "not detected".into()))))}
            </span>
            <span class="home-pill plain">"IPv6"</span>
        </div>
    }
}

fn line(
    info: RwSignal<Load<IpInfo>>,
    prefix: &'static str,
    pick: fn(&IpInfo) -> Option<String>,
) -> impl IntoView {
    move || format!("{prefix}{}", info.with(|l| field(l, pick)))
}

fn network_block(ctx: VisitorCtx) -> impl IntoView {
    let info = ctx.info;
    let asn = move || {
        info.with(|l| match l {
            Load::Ready(i) => i.asn_number.map(|n| format!("AS{n}")),
            _ => None,
        })
    };
    let latency = move || match (
        info.with(|l| matches!(l, Load::Loading)),
        ctx.latency_ms.get(),
    ) {
        (true, _) => LOOKING.to_string(),
        (false, Some(ms)) => format!("{}ms", ms.round()),
        (false, None) => NA.to_string(),
    };
    view! {
        {heading("icon-globe", "ISP & NETWORK", arrow("Open ASN profile", move || open_tool("ASN Profile Lookup", asn())))}
        <span class="home-value" style="margin-top:8px;">{line(info, "", labels::isp)}</span>
        <span class="home-sub" style="margin-top:6px;">{move || format!("Latency: {}", latency())}</span>
        <span class="home-sub" style="margin-top:5px;">
            {line(info, "BGP Status: ", |i| i.asn_number.map(|_| "Advertised".to_string()))}
        </span>
    }
}

fn place_block(info: RwSignal<Load<IpInfo>>) -> impl IntoView {
    view! {
        {heading("i-pin", "GEOLOCATION", arrow("Open connectivity map", || open_tool("Connectivity Test", None)))}
        <span class="home-value" style="margin-top:8px;">{line(info, "", labels::place)}</span>
        <span class="home-sub" style="margin-top:6px;">
            {line(info, "Coords: ", |i| Some(labels::coords(i.lat?, i.lng?)))}
        </span>
        <span class="home-sub" style="margin-top:5px;">
            {line(info, "Timezone: ", |i| timezone_label(i.timezone.as_deref()?))}
        </span>
    }
}

#[component]
pub fn IdentityCard() -> impl IntoView {
    let ctx = use_visitor();
    view! {
        <div class="home-card home-identity">
            <div class="home-title-row">
                <span class="home-title">"YOUR PUBLIC IDENTIFIER"</span>
                {arrow("Open IP details", || open_tool("Your IP Info", None))}
            </div>
            {address_block(ctx)}
            <div class="home-rule"></div>
            {network_block(ctx)}
            <div class="home-rule"></div>
            {place_block(ctx.info)}
            <button class="home-all" on:click=move |_| navigate(&Route::Dashboard)>
                <span><Icon id="i-grid" size=15 />"OPEN ALL TOOLS"</span>
                <Icon id="i-arrow" size=15 />
            </button>
        </div>
    }
}
