// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The floating buttons, bottom right on Home and the dashboard: hide IPs, open the
//! Diagnostic Report, open Snapshot History, search tools.

use crate::components::icon::Icon;
use crate::components::report::use_report;
use crate::router::{navigate, use_route_opt};
use crate::shortcuts::focus_search;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use shared::route::Route;
use std::time::Duration;

/// Wait for the dashboard header before focusing its search (design: 60 ms).
const SEARCH_DELAY: Duration = Duration::from_millis(60);

fn to_top() {
    if let Some(w) = web_sys::window() {
        w.scroll_to_with_x_and_y(0.0, 0.0);
    }
}

fn privacy_button() -> impl IntoView {
    let theme = use_context::<ThemeCtx>();
    let hidden = move || theme.is_some_and(|t| t.settings.with(|s| s.blur_ip));
    let toggle = move |_| {
        if let Some(t) = theme {
            t.settings.update(|s| s.blur_ip = !s.blur_ip);
        }
    };
    view! {
        <button class="fab privacy" class:hidden=hidden
            title=move || if hidden() { "Show IP addresses" } else { "Hide IP addresses" }
            on:click=toggle>
            {move || view! { <Icon id=if hidden() { "i-eye" } else { "i-eyeoff" } size=18 /> }}
        </button>
    }
}

fn search() {
    let on_dashboard = use_route_opt()
        .is_some_and(|r| matches!(r.get_untracked(), Route::Dashboard | Route::Tool(_)));
    if !on_dashboard {
        navigate(&Route::Dashboard);
    }
    to_top();
    set_timeout(focus_search, SEARCH_DELAY);
}

#[component]
pub fn Fabs() -> impl IntoView {
    let report = use_report();
    view! {
        <div class="fabs">
            {privacy_button()}
            <button class="fab plain" title="Share diagnostic report" on:click=move |_| {
                if let Some(r) = report {
                    r.open();
                }
            }>
                <Icon id="i-share" size=17 />
            </button>
            <button class="fab plain" title="Snapshot history" on:click=|_| {
                navigate(&Route::Tool("Snapshot History".into()));
                to_top();
            }>
                <Icon id="i-camera" size=17 />
            </button>
            <button class="fab blue" title="Search tools" on:click=|_| search()>
                <Icon id="i-search" size=18 />
            </button>
        </div>
    }
}
