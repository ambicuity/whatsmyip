// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Page Snapshot History": snapshots stored in this browser, compared field by field.
//! No sample snapshots: an empty history shows the empty text.

mod compare;
mod list;

use crate::components::fit;
use crate::components::icon::Icon;
use crate::download;
use crate::snapshots::{SnapshotCtx, use_snapshots};
use leptos::prelude::*;
use shared::snapshot::{self, Snapshot};
use std::time::Duration;

pub const SNAPSHOTS: &str = "Snapshot History";
const LEAD: &str = "Small changes in your network, like a new ISP route, a VPN reconnect or a different resolver, can shift every test result. Each visit to the dashboard is saved here as a snapshot. Pick any two to compare every field line by line, and pin or name the ones you want to keep. Snapshots live only in this browser.";
const FILE: &str = "snapshot-history.json";
/// How long "Saved" shows after saving.
const SAVED_FOR: Duration = Duration::from_millis(1500);

/// Which snapshot is open and what it is compared with.
#[derive(Clone, Copy)]
pub struct View {
    pub sel: RwSignal<Option<String>>,
    /// The base the visitor picked; otherwise the next older snapshot.
    pub base_pick: RwSignal<Option<String>>,
    pub only: RwSignal<bool>,
}

impl View {
    fn current(self, list: &[Snapshot]) -> Option<&Snapshot> {
        let sel = self.sel.get();
        list.iter()
            .find(|s| Some(&s.id) == sel.as_ref())
            .or(list.first())
    }

    fn base(self, list: &[Snapshot]) -> Option<&Snapshot> {
        let cur = self.current(list)?;
        let pick = self.base_pick.get();
        let picked = list
            .iter()
            .find(|s| s.id != cur.id && Some(&s.id) == pick.as_ref());
        let ci = list.iter().position(|s| s.id == cur.id)?;
        picked.or(list.get(ci + 1))
    }
}

fn locale(ts: f64, opts: &[(&str, &str)], h12: Option<bool>) -> String {
    let o = js_sys::Object::new();
    for (k, v) in opts {
        let _ = js_sys::Reflect::set(&o, &(*k).into(), &(*v).into());
    }
    if let Some(h) = h12 {
        let _ = js_sys::Reflect::set(&o, &"hour12".into(), &h.into());
    }
    js_sys::Date::new(&ts.into())
        .to_locale_string("en-US", &o)
        .as_string()
        .unwrap_or_default()
}

/// `Dec 8, 2026, 3:04 PM` (or 24-hour), as in the design.
pub fn fmt(ts: f64, h12: bool) -> String {
    let opts = [
        ("month", "short"),
        ("day", "numeric"),
        ("year", "numeric"),
        ("hour", "numeric"),
        ("minute", "2-digit"),
    ];
    locale(ts, &opts, Some(h12))
}

fn fmt_day(ts: f64) -> String {
    let d = js_sys::Date::new(&ts.into());
    let o = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&o, &"month".into(), &"short".into());
    let _ = js_sys::Reflect::set(&o, &"day".into(), &"numeric".into());
    d.to_locale_date_string("en-US", &o)
        .as_string()
        .unwrap_or_default()
}

fn fmt_range(s: &Snapshot, h12: bool) -> String {
    format!("{} – {}", fmt(s.ts, h12), fmt(s.ts2, h12))
}

fn top(ctx: SnapshotCtx, v: View) -> impl IntoView {
    let saved = RwSignal::new(false);
    let save_now = move |_| {
        if let Some(id) = ctx.save_now() {
            v.sel.set(Some(id));
            v.base_pick.set(None);
            saved.set(true);
            set_timeout(
                move || {
                    let _ = saved.try_set(false);
                },
                SAVED_FOR,
            );
        }
    };
    let export = move |_| download::json(FILE, &snapshot::to_json(&ctx.list.get_untracked()));
    view! {
        <div class="sn-crumbs"><span>"Dashboard"</span><span class="sep">"/"</span><span>"Advanced Tools"</span><span class="sep">"/"</span><span class="here">"Snapshot History"</span></div>
        <div class="sn-top">
            <div class="sn-intro">
                <h1 class="sn-h1"><span class="sn-h1-icon"><Icon id="i-camera" size=19 /></span>"Snapshot History"</h1>
                <p class="sn-lead">{LEAD}</p>
            </div>
            <div class="sn-actions">
                <button class="sn-btn" on:click=export><Icon id="i-file" size=15 />"Export JSON"</button>
                <button class="sn-btn primary" on:click=save_now><Icon id="i-camera" size=15 />{move || if saved.get() { "Saved" } else { "Save snapshot now" }}</button>
            </div>
        </div>
    }
}

#[component]
pub fn SnapshotsPage() -> impl IntoView {
    let Some(ctx) = use_snapshots() else {
        return view! { <div class="sn" data-screen="snapshots"></div> }.into_any();
    };
    let v = View {
        sel: RwSignal::new(None),
        base_pick: RwSignal::new(None),
        only: RwSignal::new(false),
    };
    fit::refit_on(move || ctx.list.track());
    view! {
        <div class="sn" data-screen="snapshots">
            {top(ctx, v)}
            <div class="sn-grid">
                {list::list_pane(ctx, v)}
                {compare::compare_pane(ctx, v)}
            </div>
        </div>
    }
    .into_any()
}
