// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Site footer, as in the design: brand and links, PROJECT, DOCS & SUPPORT, and the
//! partners (in place of the design's CLIENTS column, whose clients do not exist).

use crate::components::icon::Icon;
use crate::content::footer::{
    CONTACT_MAIL, Column, EXTERNAL_REL, PARTNER_REL, PARTNERS, PARTNERS_HEADING, PROJECT, REPO_URL,
    SUPPORT, TAGLINE, Target,
};
use crate::router::navigate;
use leptos::prelude::*;
use shared::route::{Route, to_hash};

/// The maker's site, linked from "Created by".
const MAKER_URL: &str = "https://riteshrana.engineer/";

fn link(label: &'static str, target: Target) -> AnyView {
    match target {
        Target::Doc(page) => {
            let route = Route::Docs(page.into());
            view! {
                <a
                    class="ftr-link"
                    href=to_hash(&route)
                    on:click=move |e| {
                        e.prevent_default();
                        navigate(&route);
                    }
                >
                    {label}
                </a>
            }
            .into_any()
        }
        Target::Out(url) => view! {
            <a class="ftr-link" href=url target="_blank" rel=EXTERNAL_REL>{label}</a>
        }
        .into_any(),
    }
}

fn column((heading, links): Column) -> impl IntoView {
    view! {
        <div class="ftr-col">
            <span class="ftr-head">{heading}</span>
            {links.iter().map(|(label, target)| link(label, *target)).collect_view()}
        </div>
    }
}

fn partners() -> impl IntoView {
    view! {
        <div class="ftr-col">
            <span class="ftr-head">{PARTNERS_HEADING}</span>
            {PARTNERS
                .iter()
                .map(|p| view! {
                    <a class="ftr-link" href=p.url target="_blank" rel=PARTNER_REL>{p.name}</a>
                })
                .collect_view()}
        </div>
    }
}

fn brand() -> impl IntoView {
    view! {
        <div class="ftr-brand">
            <div class="ftr-logo-row">
                <img src="logo.png" alt="whatsmyip logo" width="32" height="32" class="ftr-logo" />
                <span class="ftr-word">"whatsmyip.riteshrana.engineer"</span>
            </div>
            <p class="ftr-tagline">{TAGLINE}</p>
            <div class="ftr-social">
                <a class="ftr-link ftr-icon-link" href=REPO_URL target="_blank" rel=EXTERNAL_REL>
                    <Icon id="i-github" size=16 />
                    "GitHub"
                </a>
                <a class="ftr-icon-link ftr-sponsor" href=CONTACT_MAIL>
                    <Icon id="i-heart" size=16 />
                    "Sponsor Us"
                </a>
            </div>
        </div>
    }
}

#[component]
pub fn SiteFooter() -> impl IntoView {
    view! {
        <footer class="ftr">
            <div class="ftr-grid">
                {brand()}
                {column(PROJECT)}
                {column(SUPPORT)}
                {partners()}
            </div>
            <div class="ftr-bottom">
                <div class="ftr-credit">
                    "Created by "
                    <a href=MAKER_URL target="_blank" rel=EXTERNAL_REL>"Ritesh Rana"</a>
                    <span class="ftr-dot">"·"</span>
                    <a href=CONTACT_MAIL>"contact@riteshrana.engineer"</a>
                </div>
            </div>
        </footer>
    }
}
