// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Sponsored by" strip: a slow marquee of partner cards. Inline under tool and docs
//! pages; as its own full-width section above the footer on Home. The second copy of the
//! cards only makes the loop seamless, so readers and the Tab key skip it.

use crate::components::icon::Icon;
use crate::content::footer::{CONTACT_MAIL, PARTNER_REL, PARTNERS, Partner};
use leptos::prelude::*;

/// The partner's own logo when it ships with the site, else the design's letter tile.
fn mark(p: Partner) -> AnyView {
    match p.logo {
        Some(src) => view! {
            <img class="spons-logo" src=src alt="" width="32" height="32" decoding="async" />
        }
        .into_any(),
        None => view! {
            <span class="spons-tile" style=format!("background:{}", p.tile)>{p.letter}</span>
        }
        .into_any(),
    }
}

fn card(p: Partner, copy: bool) -> impl IntoView {
    view! {
        <a
            class="spons-card"
            href=p.url
            target="_blank"
            rel=PARTNER_REL
            tabindex=copy.then_some("-1")
        >
            {mark(p)}
            <span class="spons-text">
                <span class="spons-name">{p.name}</span>
                <span class="spons-tag">{p.tagline}</span>
            </span>
        </a>
    }
}

fn cards(copy: bool) -> impl IntoView {
    view! {
        <div class="spons-copy" aria-hidden=copy.then_some("true")>
            {PARTNERS.iter().map(|p| card(*p, copy)).collect_view()}
        </div>
    }
}

fn inner() -> impl IntoView {
    view! {
        <div class="spons-head">
            <span class="spons-label">"SPONSORED BY"</span>
            <a class="spons-cta" href=CONTACT_MAIL>
                "Become a sponsor"
                <Icon id="i-arrow" size=13 />
            </a>
        </div>
        <div class="spons-window">
            <div class="spons-track" data-marquee="true">
                {cards(false)}
                {cards(true)}
            </div>
        </div>
    }
}

#[component]
pub fn SponsorStrip(
    /// Home's full-width section instead of the strip under a page.
    #[prop(optional)]
    full: bool,
) -> impl IntoView {
    if full {
        view! {
            <section class="spons-full" data-sponsors="full">
                <div class="spons-full-inner">{inner()}</div>
            </section>
        }
        .into_any()
    } else {
        view! { <div class="spons-inline" data-sponsors="inline">{inner()}</div> }.into_any()
    }
}
