// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! CIDR subnet calculator card. All maths is local (`shared::subnet`).

use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::values::thousands;
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;
use shared::subnet::{OctetBits, Subnet, fmt_ip, mask_label, octets, parse_ipv4_strict};
use std::net::Ipv4Addr;

const DEFAULT_PREFIX: u8 = 24;

#[derive(Clone, Copy)]
pub struct CalcState {
    pub ip: RwSignal<String>,
    pub prefix: RwSignal<u8>,
    pub open: RwSignal<bool>,
    /// Set once the visitor (or the search) chose an address.
    touched: RwSignal<bool>,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            ip: RwSignal::new(String::new()),
            prefix: RwSignal::new(DEFAULT_PREFIX),
            open: RwSignal::new(true),
            touched: RwSignal::new(false),
        }
    }
}

impl CalcState {
    /// Search input `a.b.c.d` or `a.b.c.d/p`; a bad prefix falls back to /24 as the design does.
    pub fn apply(&self, input: &str) {
        let (addr, prefix) = input.split_once('/').unwrap_or((input, ""));
        self.ip.set(addr.trim().to_string());
        if !prefix.trim().is_empty() {
            let p = prefix
                .trim()
                .parse::<u8>()
                .map_or(DEFAULT_PREFIX, |p| p.min(32));
            self.prefix.set(p);
        }
        self.touched.set(true);
    }
}

/// Result tiles (label, value); one "Invalid address" tile when the IP does not parse.
pub fn tiles(ip: &str, prefix: u8) -> Vec<(&'static str, String)> {
    let Some(s) = parse_ipv4_strict(ip).and_then(|a| Subnet::new(a, prefix)) else {
        return vec![("Invalid address", "Enter a valid IPv4 address".to_string())];
    };
    vec![
        ("Subnet Mask", fmt_ip(s.mask)),
        ("Network Address", fmt_ip(s.network)),
        ("Broadcast Address", fmt_ip(s.broadcast)),
        (
            "Usable Host Range",
            format!("{} –\n{}", fmt_ip(s.first()), fmt_ip(s.last())),
        ),
        (
            "Total Usable Hosts",
            format!("{} ({})", thousands(s.hosts()), s.class()),
        ),
        ("Wildcard Mask", fmt_ip(s.wildcard())),
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Address,
    Prefix,
}

/// (background, border) of one octet, as the design colours network and host bits.
fn oct_style(kind: Kind, net_bits: u8) -> (String, &'static str) {
    let net = net_bits == 8;
    if kind == Kind::Prefix && !net {
        return ("var(--card)".into(), "var(--border)");
    }
    match net_bits {
        8 => ("rgba(0,180,216,.12)".into(), "rgba(0,180,216,.45)"),
        0 => ("rgba(245,158,11,.14)".into(), "rgba(245,158,11,.5)"),
        n => {
            let at = f64::from(n) / 8.0 * 100.0;
            let bg = format!(
                "linear-gradient(90deg, rgba(0,180,216,.14) {at}%, rgba(245,158,11,.16) {at}%)"
            );
            (bg, "rgba(245,158,11,.5)")
        }
    }
}

fn octet_view(o: OctetBits, kind: Kind, last: bool) -> impl IntoView {
    let (bg, border) = oct_style(kind, o.net_bits);
    view! {
        <span class="cb-oct-cell">
            <span class="cb-oct" style:background=bg style:border-color=border>{o.bits}</span>
            <span class="cb-oct-dot">{if last { "" } else { "." }}</span>
        </span>
    }
}

fn bin_row(label: &'static str, n: u32, kind: Kind, caption: bool, prefix: u8) -> impl IntoView {
    let octs = octets(n, prefix);
    view! {
        <div class="cb-bin-row">
            <span class="cb-bin-label">{label}</span>
            <div class="cb-octs-wrap">
                <div class="cb-octs">
                    {octs.into_iter().enumerate().map(|(i, o)| octet_view(o, kind, i == 3)).collect_view()}
                </div>
                {caption.then(|| view! {
                    <div class="cb-caption">
                        <span>{format!("Network Bits [1-{prefix}]")}</span>
                        <span>{format!("Host Bits [{}-32]", prefix + 1)}</span>
                    </div>
                })}
            </div>
        </div>
    }
}

fn binary(state: CalcState) -> impl IntoView {
    let open = state.open;
    let rows = move || {
        let p = state.prefix.get();
        let ip = state
            .ip
            .with(|i| parse_ipv4_strict(i))
            .unwrap_or(Ipv4Addr::UNSPECIFIED);
        let s = Subnet::new(ip, p)?;
        Some(view! {
            <div class="cb-bin-scroll">
                {bin_row("IP Address", s.ip, Kind::Address, false, p)}
                {bin_row("Subnet Mask", s.mask, Kind::Address, true, p)}
                {bin_row("Network Prefix", s.network, Kind::Prefix, false, p)}
                {bin_row("Broadcast", s.broadcast, Kind::Address, false, p)}
            </div>
        })
    };
    view! {
        <span class="cb-section">"BINARY BREAKDOWN"</span>
        <div class="cb-bin">
            <button class="cb-bin-toggle" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                "Binary Breakdown"
                <span style="display:flex;transition:transform .15s" style:transform=move || if open.get() { "rotate(180deg)" } else { "none" }>
                    <Icon id="i-chev" size=14 />
                </span>
            </button>
            {move || open.get().then(rows)}
        </div>
    }
}

fn mask_field(state: CalcState) -> impl IntoView {
    let prefix = state.prefix;
    let pick = move |v: String| {
        if let Ok(p) = v.parse::<u8>() {
            prefix.set(p.min(32));
        }
    };
    view! {
        <label class="cb-label">"CIDR Mask"
            <div class="cb-select-wrap">
                <select class="cb-select" prop:value=move || prefix.get().to_string() on:change=move |e| pick(event_target_value(&e))>
                    {(0..=32u8).map(|i| view! { <option value=i.to_string()>{mask_label(i)}</option> }).collect_view()}
                </select>
                <svg class="cb-chev" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"></path></svg>
            </div>
            <input class="cb-range" type="range" min="0" max="32" aria-label="CIDR prefix length" prop:value=move || prefix.get().to_string() on:input=move |e| pick(event_target_value(&e)) />
        </label>
    }
}

/// Fills the address with the visitor's own IPv4 once it is known, unless one was chosen.
fn default_to_visitor(state: CalcState) {
    let Some(visitor) = use_context::<VisitorCtx>() else {
        return;
    };
    Effect::new(move |_| {
        let mine = visitor.info.with(|l| match l {
            Load::Ready(i) => parse_ipv4_strict(&i.ip).map(|_| i.ip.clone()),
            _ => None,
        });
        if let Some(ip) = mine
            && !state.touched.get_untracked()
        {
            state.ip.set(ip);
        }
    });
}

#[component]
pub fn CalcCard(state: CalcState, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    default_to_visitor(state);
    // The invalid tile and the binary toggle change the card's height.
    fit::refit_on(move || {
        state.open.track();
        state.ip.track();
    });
    let ip = state.ip;
    let valid = move || ip.with(|i| parse_ipv4_strict(i).is_some());
    view! {
        <div class="cb-card" class:active=active data-part="calc">
            <span class="cb-head">"CIDR SUBNET CALCULATOR"</span>
            <div class="cb-body">
                <div class="cb-fields">
                    <label class="cb-label">"Target IP Address"
                        <input class="cb-input" class:invalid=move || !valid() prop:value=move || ip.get()
                            on:input=move |e| { state.touched.set(true); ip.set(event_target_value(&e)); } />
                    </label>
                    {mask_field(state)}
                </div>
                <div class="cb-tiles">
                    {move || tiles(&ip.get(), state.prefix.get()).into_iter().map(|(k, v)| view! {
                        <div class="cb-tile"><span class="cb-tile-k">{k}</span><span class="cb-tile-v">{v}</span></div>
                    }).collect_view()}
                </div>
                {binary(state)}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::tiles;

    #[test]
    fn tiles_follow_design_order_and_maths() {
        let t = tiles("81.2.69.142", 24);
        let keys: Vec<&str> = t.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            [
                "Subnet Mask",
                "Network Address",
                "Broadcast Address",
                "Usable Host Range",
                "Total Usable Hosts",
                "Wildcard Mask"
            ]
        );
        assert_eq!(t[3].1, "81.2.69.1 –\n81.2.69.254");
        assert_eq!(t[4].1, "254 (Class A)");
        assert_eq!(tiles("10.0.0.0", 8)[4].1, "16,777,214 (Class A)");
    }

    #[test]
    fn invalid_ip_gives_one_tile() {
        assert_eq!(
            tiles("300.1.1.1", 24),
            [("Invalid address", "Enter a valid IPv4 address".to_string())]
        );
    }
}
