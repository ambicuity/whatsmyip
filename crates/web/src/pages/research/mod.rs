// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Whois ASN MAC": Whois Search, ASN Profile Lookup and MAC Lookup share one page.
//! Opening it asks only our own API; Whois (RDAP, a third party) runs on a visitor query.
//! The Email Header Analyzer has its own page here and reads the paste in the browser.

mod asn;
mod links;
mod mac;
mod mailhdr;
mod query;
mod whois;

pub use asn::{AsnCard, AsnState, asn_rows, ip_space};
pub use links::{LinksCard, average};
pub use mac::{MacCard, MacResult, MacState, MacView, Tone, mac_view};
pub use mailhdr::{EMAIL_HEADERS, MailPage, delay_text, hop_cells, place, summary_tiles};
pub use query::{Query, Timings};
pub use whois::{WhoisCard, WhoisState, excerpt, whois_view};

use crate::components::search::PendingInput;
use crate::pages::values::pending_for;
use crate::visitor::{Load, VisitorCtx};
use leptos::prelude::*;

pub const WHOIS: &str = "Whois Search";
pub const ASN: &str = "ASN Profile Lookup";
pub const MAC: &str = "MAC Lookup";

/// Looks up the visitor's own AS number once it is known, unless one was asked for.
fn visitor_asn(asn: AsnState) {
    let Some(visitor) = use_context::<VisitorCtx>() else {
        return;
    };
    Effect::new(move |done: Option<bool>| {
        if done == Some(true) {
            return true;
        }
        let mine = visitor.info.with(|l| match l {
            Load::Ready(i) => i.asn_number,
            _ => None,
        });
        match mine {
            Some(n) if asn.input.with_untracked(String::is_empty) => {
                asn.apply(format!("AS{n}"));
                true
            }
            _ => !asn.input.with_untracked(String::is_empty),
        }
    });
}

fn intro() -> impl IntoView {
    view! {
        <div class="rs-intro">
            <span class="rs-crumb">"Utilities & Research "<span class="rs-sep">"/"</span>" "<span class="rs-here">"Whois, ASN & MAC Tools"</span></span>
            <h1 class="rs-title">"UTILITIES & NETWORK RESEARCH SUITE"</h1>
            <p class="rs-lead">"Deep query tools for domain registration, autonomous system routing, and hardware MAC address identification."</p>
        </div>
    }
}

#[component]
pub fn ResearchPage(#[prop(into)] tool: Signal<String>) -> impl IntoView {
    let timings = Timings(RwSignal::new(Vec::new()));
    provide_context(timings);
    let (whois, asn, mac) = (
        WhoisState::default(),
        AsnState::default(),
        MacState::default(),
    );
    // A search made while this tool is already open changes no route; watch the input too.
    let pending = use_context::<PendingInput>().map(|p| p.0);
    Effect::new(move |_| {
        if let Some(p) = pending {
            p.track();
        }
        let t = tool.get();
        match (pending_for(&t), t.as_str()) {
            (Some(i), WHOIS) => whois.apply(i),
            (Some(i), ASN) => asn.apply(i),
            (Some(i), MAC) => mac.apply(i),
            _ => {}
        }
    });
    visitor_asn(asn);
    let is = move |name: &'static str| Signal::derive(move || tool.get() == name);
    view! {
        <div class="rs" data-screen="research">
            {intro()}
            <div class="rs-top">
                <WhoisCard state=whois active=is(WHOIS) />
                <AsnCard state=asn active=is(ASN) />
            </div>
            <div class="rs-bottom">
                <MacCard state=mac active=is(MAC) />
                <LinksCard timings=timings />
            </div>
        </div>
    }
}
