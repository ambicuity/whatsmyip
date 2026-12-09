// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! IEEE OUI MAC vendor card. Bits and range are worked out here; only a globally
//! administered address is sent to our API for its vendor.

use super::query::{Query, Timings, timed};
use crate::components::fit;
use crate::components::icon::Icon;
use crate::pages::values::Latest;
use crate::pages::values::{NA, copy_flash};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::MacVendor;
use shared::macfacts::{MacFacts, facts};

const EMPTY: &str = "Enter a MAC address and look up its vendor.";
const CLI_BASE: &str = "curl -s whatsmyip.riteshrana.engineer/api/mac/";
const NOT_FOUND: u16 = 404;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Green,
    Amber,
    Red,
    Neutral,
}

/// One looked-up address: its local facts and, for a global one, the registry's answer.
#[derive(Clone, PartialEq, Debug)]
pub enum MacResult {
    Idle,
    Invalid,
    Local(MacFacts),
    Multicast(MacFacts),
    Global(MacFacts, Query<MacVendor>),
}

#[derive(Clone, Copy)]
pub struct MacState {
    pub input: RwSignal<String>,
    pub result: RwSignal<MacResult>,
    timings: Option<Timings>,
    latest: Latest,
}

impl Default for MacState {
    fn default() -> Self {
        Self {
            input: RwSignal::new(String::new()),
            result: RwSignal::new(MacResult::Idle),
            timings: use_context::<Timings>(),
            latest: Latest::new(),
        }
    }
}

impl MacState {
    pub fn apply(&self, input: String) {
        self.input.set(input);
        self.run();
    }

    pub fn run(&self) {
        let id = self.latest.next();
        let Some(f) = facts(&self.input.get_untracked()) else {
            self.result.set(MacResult::Invalid);
            return;
        };
        // Group addresses name no device and have no registry entry: nothing to ask.
        if f.multicast {
            self.result.set(MacResult::Multicast(f));
            return;
        }
        if f.local {
            self.result.set(MacResult::Local(f));
            return;
        }
        let s = *self;
        let path = format!("/api/mac/{}", f.canonical());
        s.result.set(MacResult::Global(f.clone(), Query::Busy));
        spawn_local(async move {
            let got = timed::<MacVendor>(&path, s.timings).await;
            if !s.latest.is(id) {
                return;
            }
            let q = match got {
                Ok(v) => Query::Done(v),
                Err(e) => Query::from_error(&e),
            };
            let _ = s.result.try_set(MacResult::Global(f, q));
        });
    }
}

/// Display strings, in the design's order.
#[derive(Debug, PartialEq)]
pub struct MacView {
    pub headline: String,
    pub badge: &'static str,
    pub tone: Tone,
    pub vendor: String,
    pub prefix: String,
    pub address: String,
    pub range: String,
    pub hardware: String,
    pub cli: Option<String>,
}

fn hardware(f: &MacFacts) -> String {
    if f.multicast {
        "Multicast group address"
    } else {
        "Wireless / Ethernet Network Interface"
    }
    .into()
}

fn with_facts(
    f: &MacFacts,
    head: &str,
    badge: &'static str,
    tone: Tone,
    vendor: String,
    address: String,
) -> MacView {
    MacView {
        headline: head.into(),
        badge,
        tone,
        vendor,
        prefix: format!("{} (Hex) | {} (Decimal)", f.oui, f.oui_dec),
        address,
        range: f.range.clone(),
        hardware: hardware(f),
        cli: Some(format!("{CLI_BASE}{}", f.canonical())),
    }
}

fn group(f: &MacFacts) -> MacView {
    let head = if f.bytes == [0xFF; 6] {
        "Broadcast Address"
    } else {
        "Multicast / Group Address"
    };
    MacView {
        cli: None,
        ..with_facts(
            f,
            head,
            "GROUP ADDRESS",
            Tone::Neutral,
            "Group address (not a device)".into(),
            NA.to_string(),
        )
    }
}

fn global(f: &MacFacts, q: &Query<MacVendor>) -> MacView {
    let na = || NA.to_string();
    match q {
        Query::Done(v) => with_facts(
            f,
            "Valid OUI Detected",
            "MA-L (MAC Large)",
            Tone::Green,
            v.vendor.clone(),
            v.address.clone().unwrap_or_else(na),
        ),
        Query::Failed {
            status: Some(NOT_FOUND),
            ..
        } => with_facts(
            f,
            "Unregistered OUI",
            "NOT IN REGISTRY",
            Tone::Amber,
            "Not in IEEE registry".into(),
            na(),
        ),
        Query::Failed { message, .. } => with_facts(
            f,
            "Lookup Failed",
            "FAILED",
            Tone::Red,
            message.clone(),
            na(),
        ),
        Query::Idle | Query::Busy => with_facts(
            f,
            "Looking up…",
            "MA-L (MAC Large)",
            Tone::Green,
            na(),
            na(),
        ),
    }
}

/// `None` before the first lookup.
pub fn mac_view(r: &MacResult) -> Option<MacView> {
    let na = || NA.to_string();
    match r {
        MacResult::Idle => None,
        MacResult::Invalid => Some(MacView {
            headline: "Invalid Address".into(),
            badge: "INVALID",
            tone: Tone::Red,
            vendor: na(),
            prefix: format!("{NA} (Hex) | {NA} (Decimal)"),
            address: "Enter 12 hex digits, e.g. 00:1A:2B:3C:4D:5E".into(),
            range: String::new(),
            hardware: na(),
            cli: None,
        }),
        MacResult::Multicast(f) => Some(group(f)),
        MacResult::Local(f) => Some(with_facts(
            f,
            "Locally Administered (Randomized)",
            "PRIVATE / RANDOM",
            Tone::Amber,
            "Randomized by device (privacy MAC)".into(),
            na(),
        )),
        MacResult::Global(f, q) => Some(global(f, q)),
    }
}

fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Green => "rs-badge green",
        Tone::Amber => "rs-badge amber",
        Tone::Red => "rs-badge red",
        Tone::Neutral => "rs-badge",
    }
}

fn cli_line(cli: String) -> impl IntoView {
    let copied = RwSignal::new(None::<&'static str>);
    let text = cli.clone();
    let icon = Signal::derive(move || {
        if copied.get().is_some() {
            "i-check"
        } else {
            "i-copy"
        }
        .to_string()
    });
    view! {
        <div class="rs-cli">
            <span class="rs-cli-text">{cli}</span>
            <button class="rs-cli-copy" title="Copy" style:color=move || if copied.get().is_some() { "var(--green)" } else { "var(--text-2)" } on:click=move |_| copy_flash(&text, "mac", copied)><Icon id=icon size=14 /></button>
        </div>
    }
}

fn result_view(v: MacView) -> impl IntoView {
    let item = |k: &'static str, val: String| view! { <span class="rs-k">{k}<span class="rs-v">{val}</span></span> };
    view! {
        <div class="rs-bar"><span class="rs-bar-title">{format!("IEEE OUI Registration Result · {}", v.headline)}</span><span class=tone_class(v.tone)>{v.badge}</span></div>
        <div class="rs-mac-body">
            <div class="rs-mac-grid">
                {item("Vendor / Manufacturer: ", v.vendor)}
                {item("Base OUI Prefix: ", v.prefix)}
                {item("Address: ", v.address)}
                <span class="rs-v">{v.range}</span>
                {item("Assignment Date: ", NA.to_string())}
                {item("Hardware Type: ", v.hardware)}
            </div>
            {v.cli.map(cli_line)}
        </div>
    }
}

#[component]
pub fn MacCard(state: MacState, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    fit::refit_on(move || state.result.track());
    let body = move || {
        match state.result.with(mac_view) {
        Some(v) => result_view(v).into_any(),
        None => view! {
            <div class="rs-bar"><span class="rs-bar-title">"IEEE OUI Registration Result"</span></div>
            <div class="rs-mac-body"><span class="rs-note">{EMPTY}</span></div>
        }
        .into_any(),
    }
    };
    view! {
        <div class="rs-card" class:active=active data-part="mac">
            <div class="rs-query">
                <span class="rs-head"><Icon id="i-cpu" size=16 />"IEEE OUI MAC VENDOR LOOKUP CARD"</span>
                <div class="rs-form">
                    <input class="rs-input" aria-label="MAC address" prop:value=move || state.input.get() on:input=move |e| state.input.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { state.run() } />
                    <button class="rs-btn" data-action="lookup" on:click=move |_| state.run()><Icon id="i-search" size=15 />"LOOKUP MAC"</button>
                </div>
            </div>
            {body}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn global_facts() -> MacFacts {
        facts("00:00:0c:12:34:56").unwrap()
    }

    #[test]
    fn unregistered_oui_text() {
        let q = Query::Failed {
            status: Some(404),
            message: "x".into(),
        };
        let v = mac_view(&MacResult::Global(global_facts(), q)).unwrap();
        assert_eq!(
            (v.headline.as_str(), v.badge, v.tone),
            ("Unregistered OUI", "NOT IN REGISTRY", Tone::Amber)
        );
        assert_eq!(v.vendor, "Not in IEEE registry");
        assert_eq!(v.prefix, "00:00:0C (Hex) | 0:0:12 (Decimal)");
        assert_eq!(
            v.cli.unwrap(),
            "curl -s whatsmyip.riteshrana.engineer/api/mac/00:00:0C:12:34:56"
        );
    }

    #[test]
    fn invalid_has_no_cli() {
        let v = mac_view(&MacResult::Invalid).unwrap();
        assert_eq!(
            (v.headline.as_str(), v.badge, v.tone),
            ("Invalid Address", "INVALID", Tone::Red)
        );
        assert!(v.cli.is_none());
        assert!(mac_view(&MacResult::Idle).is_none());
    }

    #[test]
    fn multicast_hardware_type() {
        let f = facts("01:00:5e:00:00:01").unwrap();
        assert_eq!(hardware(&f), "Multicast group address");
    }
}
