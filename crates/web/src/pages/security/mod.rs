// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Security Atlas": six tools on one page. Every value comes from a check this browser
//! ran (see `signals`) or the server checked for it (blocklists); the DNS leak card waits
//! for the server-side DNS listener.

mod atlas;
mod blocklist;
mod checklist;
mod dnsleak;
mod invisibility;
mod persona;
mod ports;
mod signals;
mod tls;

pub use persona::radar_points;
pub use ports::{PORT_CHECK, PortsPage};
pub use signals::{Audit, signals_now, tz_reading};
pub use tls::{TLS_CHECK, TlsPage};

use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::leak::dns::DnsLeak;
use crate::pages::values::{NA, copy_flash};
use crate::probe::navigator;
use crate::visitor::{Load, VisitorCtx, use_results, use_visitor};
use leptos::prelude::*;
use shared::labels;

pub const INVISIBILITY: &str = "Invisibility Test";
pub const DNS: &str = "In-depth DNS Leak Test";
pub const BLOCKLIST: &str = "IP Blocklist Check";
pub const PERSONA: &str = "In-depth Persona Check";
pub const CHECKLIST: &str = "Security Checklist";
pub const ATLAS: &str = "Cyber Archetype Atlas";
pub const TOOLS: [&str; 6] = [INVISIBILITY, DNS, BLOCKLIST, PERSONA, CHECKLIST, ATLAS];

fn ready<T>(ctx: VisitorCtx, f: impl Fn(&shared::api::IpInfo) -> Option<T>) -> Option<T> {
    ctx.info.with(|l| match l {
        Load::Ready(i) => f(i),
        _ => None,
    })
}

fn identity(ctx: VisitorCtx, https: bool) -> impl IntoView {
    let ip = move || ready(ctx, |i| Some(i.ip.clone()));
    let tag = move || {
        ip().map(|ip| {
            let fam = labels::family(&ip);
            if https {
                format!("[{fam}]\u{a0}\u{a0}[SECURE]")
            } else {
                format!("[{fam}]")
            }
        })
    };
    let v6 = move || {
        ready(ctx, |i| {
            Some(i.ipv6.clone().unwrap_or_else(|| "not detected".into()))
        })
    };
    let copied = RwSignal::new(None::<&'static str>);
    let done = move || copied.get() == Some("ip");
    view! {
        <div class="sc-id">
            <span class="sc-eyebrow">"SECURITY AUDIT & CYBER ARCHETYPE ATLAS"</span>
            <div class="sc-id-row">
                <span class="sc-ip">{move || ip().unwrap_or_else(|| NA.to_string())}</span>
                {move || tag().map(|t| view! { <span class="sc-tag">{t}</span> })}
                <button class="sc-copy" disabled=move || ip().is_none()
                    style:color=move || if done() { "var(--green-text)" } else { "var(--text)" }
                    on:click=move |_| if let Some(ip) = ip() { copy_flash(&ip, "ip", copied) }>
                    <Icon id="i-copy" size=14 />{move || if done() { "COPIED" } else { "COPY" }}
                </button>
            </div>
            <span class="sc-v6">{move || v6().unwrap_or_else(|| NA.to_string())}" [IPv6]"</span>
        </div>
    }
}

fn bar_item(
    icon: &'static str,
    color: &'static str,
    k: &'static str,
    v: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <span class="sc-bar-item"><Icon id=icon size=15 style=color />{k}<span class="sc-bar-v">{v}</span></span>
    }
}

fn bar(ctx: VisitorCtx, audit: Audit, lists: blocklist::BlocklistState) -> impl IntoView {
    let persona = move || {
        audit
            .persona()
            .map_or_else(|| NA.to_string(), |(p, _)| p.to_string())
    };
    let secured = move || {
        audit
            .percent
            .get()
            .map_or_else(|| NA.to_string(), |p| format!("{p}% Secured"))
    };
    let place = move || ready(ctx, labels::place).unwrap_or_else(|| NA.to_string());
    view! {
        <div class="sc-bar" data-part="summary">
            {bar_item("icon-shield", "color:var(--blue);", "Privacy Persona: ", persona)}
            {bar_item("i-check", "", "Security Checklist: ", secured)}
            {bar_item("i-ban", "color:var(--red);", "Blocklist Status: ", move || lists.status())}
            {bar_item("i-pin", "color:var(--blue);", "Location: ", place)}
        </div>
    }
}

#[component]
pub fn SecurityPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let (ctx, results, nav) = (use_visitor(), use_results(), navigator::read());
    let audit = Audit::new(ctx, results, &nav);
    fit::refit_on(move || {
        audit.signals.track();
        audit.percent.track();
    });
    let is = move |name: &'static str| Signal::derive(move || tool.get() == name);
    let lists = blocklist::BlocklistState::new(results);
    let dns_leak = DnsLeak::new();
    on_cleanup(move || {
        lists.close();
        dns_leak.close();
    });
    // Only opening In-depth DNS Leak Test looks up names on our DNS zone.
    Effect::new(move |_| {
        if tool.get() == DNS && dns_leak.idle() {
            dns_leak.run(results);
        }
    });
    let ip = Signal::derive(move || ready(ctx, |i| Some(i.ip.clone())));
    // Only opening IP Blocklist Check asks the server to query the lists.
    Effect::new(move |_| {
        if let (Some(addr), true) = (ip.get(), tool.get() == BLOCKLIST)
            && lists.idle()
        {
            lists.run(addr);
        }
    });
    view! {
        <div class="sc" data-screen="security">
            {identity(ctx, nav.https)}
            {bar(ctx, audit, lists)}
            <div class="sc-top">
                {atlas::atlas_card(audit, is(ATLAS))}
                <div class="sc-side">
                    {persona::persona_card(audit, &nav, is(PERSONA))}
                    {blocklist::card(lists, ip, is(BLOCKLIST))}
                </div>
            </div>
            <div class="sc-bottom">
                {invisibility::invisibility_card(audit, is(INVISIBILITY))}
                {dnsleak::dns_card(dns_leak, is(DNS))}
                {checklist::checklist_card(audit, is(CHECKLIST))}
            </div>
        </div>
    }
}
