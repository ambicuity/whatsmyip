// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! About, Acknowledgements, Changelog, Privacy Policy and Keyboard Shortcuts.

use super::{CopyButton, DocHead};
use crate::components::icon::Icon;
use crate::content::api_ref::API_VERSION;
use crate::content::pages::{
    ABOUT_CLI, ACK_GROUPS, ACK_NOTE, ARCH_BACKEND, ARCH_CLIENT, ARCH_DATABASE, ARCH_EDGE,
    ARCH_FRONTEND, ArchBox, DBIP_CREDIT, IPINFO_CREDIT, KEY_GROUPS, PRIVACY_EFFECTIVE,
    PRIVACY_SECTIONS, PRIVACY_TLDR, RELEASES, SAMPLE_JSON, UNRELEASED, about_stats,
};
use leptos::prelude::*;

#[component]
fn ArchCard(b: ArchBox, #[prop(into)] style: String) -> impl IntoView {
    let (icon, title, lines) = b;
    view! {
        <div class="arch-box" style=style>
            <span class="arch-title"><Icon id=icon size=17 />{title}</span>
            {lines.iter().map(|l| view! { <span class="arch-line">{*l}</span> }).collect_view()}
        </div>
    }
}

#[component]
fn Architecture() -> impl IntoView {
    view! {
        <div class="dc-sec dc-sec-wide">
            <span class="dc-label">"PROJECT ARCHITECTURE"</span>
            <div class="arch">
                <div class="arch-grid">
                    <ArchCard b=ARCH_CLIENT style="grid-column:1;grid-row:1 / 4;align-self:center;gap:6px;" />
                    <div class="arch-fork" style="grid-column:2;grid-row:1 / 4;">
                        <span style="left:0;right:50%;top:50%;height:1.5px;"></span>
                        <span style="left:50%;top:22%;bottom:12%;width:1.5px;"></span>
                        <span style="left:50%;right:0;top:22%;height:1.5px;"></span>
                        <span style="left:50%;right:-330px;bottom:12%;height:1.5px;"></span>
                    </div>
                    <ArchCard b=ARCH_EDGE style="grid-column:3;grid-row:1;" />
                    <span class="arch-wire" style="grid-column:4;grid-row:1;"></span>
                    <ArchCard b=ARCH_BACKEND style="grid-column:5;grid-row:1;" />
                    <span class="arch-wire" style="grid-column:6;grid-row:1;"></span>
                    <ArchCard b=ARCH_FRONTEND style="grid-column:7;grid-row:1;" />
                    <span class="arch-wire" style="grid-column:5;grid-row:2;justify-self:center;width:1.5px;height:100%;"></span>
                    <ArchCard b=ARCH_DATABASE style="grid-column:5;grid-row:3;position:relative;z-index:1;" />
                </div>
            </div>
        </div>
    }
}

#[component]
fn Philosophy() -> impl IntoView {
    view! {
        <div class="dc-sec dc-sec-wide">
            <span class="dc-label">"DESIGN PHILOSOPHY: PRIVACY-FIRST"</span>
            <div class="dc-grid380">
                <div class="dc-card phil">
                    <Icon id="i-layers" size=28 style="flex-shrink:0;color:var(--text-2);" />
                    <div style="display:flex;flex-direction:column;gap:8px;min-width:0;">
                        <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;">
                            <span class="phil-title">"Local GeoIP Resolution"</span>
                            <span class="pill-blue">"100% Offline"</span>
                        </div>
                        <p class="phil-text">"Zero third-party API leakage. All geographic, ASN, and network metadata is computed in-memory locally using MaxMind GeoLite2 databases. We never forward, sell, or log visitor IPs."</p>
                    </div>
                </div>
                <div class="dc-card phil">
                    <span class="r-badge">"R"</span>
                    <div style="display:flex;flex-direction:column;gap:8px;min-width:0;">
                        <span class="phil-title">"Minimal, Auditable Footprint"</span>
                        <p class="phil-text">"Rust compiled to WebAssembly for the site and a small Rust server for the API. No runtime CDN, no Node, no analytics scripts: fonts, maps and code are served with the site, and every line is open source."</p>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn Integration() -> impl IntoView {
    let json = SAMPLE_JSON
        .iter()
        .map(|(pre, k, mid, v, post)| {
            let colour = if v.starts_with('"') {
                "var(--green-text)"
            } else {
                "#F59E0B"
            };
            view! {
                <div>
                    <span>{*pre}</span><span style="color:#0EA5E9;">{*k}</span><span>{*mid}</span>
                    <span style:color=colour>{*v}</span><span>{*post}</span>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="dc-sec dc-sec-wide">
            <span class="dc-label">"CLI & API INTEGRATION"</span>
            <div class="dc-grid380">
                <div class="dc-card int-card">
                    <span class="int-title"><Icon id="icon-terminal" size=17 />"CLI Quick Access"</span>
                    <div class="dc-code">{ABOUT_CLI}<CopyButton text=ABOUT_CLI.to_string() /></div>
                </div>
                <div class="dc-card int-card">
                    <span class="int-title"><Icon id="i-code" size=17 />{format!("API {API_VERSION} JSON Response")}</span>
                    <div class="dc-code">{json}</div>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn About() -> impl IntoView {
    view! {
        <DocHead
            title="About whatsmyip.riteshrana.engineer"
            lead="A privacy-first IP intelligence platform and network toolkit with a dot-matrix globe, built with Rust and WebAssembly."
        />
        <Architecture />
        <Philosophy />
        <Integration />
        <div class="stats">
            {about_stats()
                .into_iter()
                .map(|(v, k)| view! { <div class="stat"><span class="stat-v">{v}</span><span class="stat-k">{k}</span></div> })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn Acknowledgements() -> impl IntoView {
    view! {
        <DocHead
            title="Acknowledgements"
            lead="This project stands on open-source software and open data. Thank you to every maintainer listed below."
        />
        {ACK_GROUPS
            .iter()
            .map(|(title, items)| {
                view! {
                    <div class="dc-sec">
                        <span class="dc-label">{*title}</span>
                        <div class="ack-grid">
                            {items
                                .iter()
                                .map(|(name, lic, used)| {
                                    view! {
                                        <div class="dc-card ack">
                                            <div class="ack-top"><span class="ack-name">{*name}</span><span class="ack-lic">{*lic}</span></div>
                                            <span class="ack-use">{*used}</span>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>
                }
            })
            .collect_view()}
        <div class="note">
            {ACK_NOTE}" "
            <a href=DBIP_CREDIT.1 target="_blank" rel="noopener noreferrer">{DBIP_CREDIT.0}</a>". "
            <a href=IPINFO_CREDIT.1 target="_blank" rel="noopener noreferrer">{IPINFO_CREDIT.0}</a>"."
        </div>
    }
}

fn tag_colours(tag: &str) -> (&'static str, &'static str) {
    match tag {
        "IMPROVED" => ("var(--green-bg)", "var(--green-text)"),
        "FIXED" => ("var(--amber-bg)", "var(--amber)"),
        "BREAKING" => ("var(--red-bg)", "var(--red)"),
        _ => ("rgba(37,99,235,.1)", "var(--blue)"),
    }
}

#[component]
pub fn Changelog() -> impl IntoView {
    // "LATEST" marks the newest entry that is released, never one dated UNRELEASED.
    let latest = RELEASES.iter().position(|r| r.1 != UNRELEASED);
    let releases = RELEASES
        .iter()
        .enumerate()
        .map(|(i, (v, date, title, items))| {
            let dot = if Some(i) == latest { "var(--blue)" } else { "var(--text-2)" };
            view! {
                <div class="rel">
                    <div class="rel-meta"><span class="rel-v">{*v}</span><span class="rel-date">{*date}</span></div>
                    <div class="rel-rail">
                        <span class="rel-dot" style:background=dot style:box-shadow=format!("0 0 0 1px {dot}")></span>
                        <span class="rel-line"></span>
                    </div>
                    <div class="rel-body">
                        <div class="rel-title">{*title}{(Some(i) == latest).then(|| view! { <span class="rel-latest">"LATEST"</span> })}</div>
                        {items
                            .iter()
                            .map(|(tag, text)| {
                                let (bg, fg) = tag_colours(tag);
                                view! {
                                    <div class="rel-item">
                                        <span class="rel-tag" style:background=bg style:color=fg>{*tag}</span>
                                        <span>{*text}</span>
                                    </div>
                                }
                            })
                            .collect_view()}
                    </div>
                </div>
            }
        })
        .collect_view();
    view! {
        <DocHead plain=true title="Changelog" lead="Every release of the web app, API and CLI. Dates are UTC." />
        <div style="display:flex;flex-direction:column;">{releases}</div>
    }
}

#[component]
pub fn Privacy() -> impl IntoView {
    view! {
        <DocHead plain=true title="Privacy Policy" lead=PRIVACY_EFFECTIVE />
        <div class="tldr">
            {PRIVACY_TLDR
                .iter()
                .map(|(icon, t, d, colour)| {
                    view! {
                        <div class="dc-card tldr-card">
                            <span style:color=*colour style="display:flex;"><Icon id=*icon size=20 /></span>
                            <span class="ack-name">{*t}</span>
                            <span class="ack-use">{*d}</span>
                        </div>
                    }
                })
                .collect_view()}
        </div>
        <div class="dc-table" style="display:flex;flex-direction:column;">
            {PRIVACY_SECTIONS
                .iter()
                .map(|(h, b)| view! { <div class="pol"><span class="pol-h">{*h}</span><p class="pol-b">{*b}</p></div> })
                .collect_view()}
        </div>
    }
}

#[component]
pub fn Shortcuts() -> impl IntoView {
    view! {
        <DocHead plain=true title="Keyboard Shortcuts"
            lead="Work faster without the mouse. Shortcuts are ignored while you are typing in a field."
        />
        <div class="dc-grid2">
            {KEY_GROUPS
                .iter()
                .map(|(title, items)| {
                    view! {
                        <div class="dc-table">
                            <span class="kg-title">{*title}</span>
                            {items
                                .iter()
                                .map(|(keys, d)| {
                                    view! {
                                        <div class="kg-row">
                                            <span class="kg-desc">{*d}</span>
                                            <span class="kg-keys">
                                                {keys.iter().map(|k| view! { <kbd class="kbd">{*k}</kbd> }).collect_view()}
                                            </span>
                                        </div>
                                    }
                                })
                                .collect_view()}
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}
