// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The snapshot list: number, editable name, pin, delete, country, range and tags.

use super::{View, fmt_range};
use crate::snapshots::SnapshotCtx;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use shared::snapshot::{self, Snapshot};

const EMPTY: &str = "No snapshots yet. Save one to start tracking changes.";
const PIN_PATH: &str = r#"<path d="M12 17v5"></path><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"></path>"#;

/// `(text, class)` tags for row `i`.
fn tags(
    list: &[Snapshot],
    i: usize,
    visit: Option<&str>,
    base: Option<&str>,
) -> Vec<(&'static str, &'static str)> {
    let s = &list[i];
    let mut out = Vec::new();
    if visit == Some(s.id.as_str()) {
        out.push(("This visit", "sn-tag g"));
    }
    if list
        .get(i + 1)
        .is_some_and(|p| snapshot::ip_of(p) != snapshot::ip_of(s))
    {
        out.push(("IP changed", "sn-tag a"));
    }
    if base == Some(s.id.as_str()) {
        out.push(("Comparing", "sn-tag"));
    }
    if s.pinned {
        out.push(("Pinned", "sn-tag"));
    }
    out
}

fn update(ctx: SnapshotCtx, id: &str, f: impl Fn(Snapshot) -> Snapshot) {
    let list = ctx.list.get_untracked();
    ctx.save(
        list.into_iter()
            .map(|s| if s.id == id { f(s) } else { s })
            .collect(),
    );
}

fn delete(ctx: SnapshotCtx, v: View, id: &str) {
    let rest: Vec<Snapshot> = ctx
        .list
        .get_untracked()
        .into_iter()
        .filter(|s| s.id != id)
        .collect();
    if v.sel.get_untracked().as_deref() == Some(id) {
        v.sel.set(rest.first().map(|s| s.id.clone()));
    }
    ctx.save(rest);
}

fn item(
    ctx: SnapshotCtx,
    v: View,
    list: &[Snapshot],
    i: usize,
    h12: bool,
) -> impl IntoView + use<> {
    let s = list[i].clone();
    let on = v.current(list).is_some_and(|c| c.id == s.id);
    let base = v.base(list).map(|b| b.id.clone());
    let tags = tags(list, i, ctx.visit.get().as_deref(), base.as_deref());
    let (id, id2, id3, id4) = (s.id.clone(), s.id.clone(), s.id.clone(), s.id.clone());
    let pinned = s.pinned;
    view! {
        <div class="sn-item" class:on=on on:click=move |_| { v.sel.set(Some(id.clone())); v.base_pick.set(None); }>
            <div class="sn-item-head">
                <span class="sn-num">{(list.len() - i).to_string()}</span>
                <input class="sn-name" prop:value=s.name.clone() placeholder=snapshot::ip_of(&s).unwrap_or_default().to_string()
                    on:click=|e| e.stop_propagation()
                    on:change=move |e| { let name = event_target_value(&e); update(ctx, &id2, |s| Snapshot { name: name.clone(), ..s }); } />
                <button class="sn-icon" class:pinned=pinned title=if pinned { "Unpin" } else { "Pin" }
                    on:click=move |e| { e.stop_propagation(); update(ctx, &id3, |s| Snapshot { pinned: !s.pinned, ..s }); }>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill=if pinned { "currentColor" } else { "none" } stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" inner_html=PIN_PATH></svg>
                </button>
                <button class="sn-icon del" title="Delete snapshot" on:click=move |e| { e.stop_propagation(); delete(ctx, v, &id4); }>"×"</button>
            </div>
            <span class="sn-country">{snapshot::country_of(&s).unwrap_or_default().to_string()}</span>
            <span class="sn-range">{fmt_range(&s, h12)}</span>
            <div class="sn-tags">{tags.into_iter().map(|(t, c)| view! { <span class=c>{t}</span> }).collect_view()}</div>
        </div>
    }
}

pub fn list_pane(ctx: SnapshotCtx, v: View) -> impl IntoView {
    let theme = use_context::<ThemeCtx>();
    let h12 = move || theme.is_some_and(|t| t.settings.with(|s| s.clock == "12h"));
    let auto = move || theme.is_none_or(|t| t.settings.with(|s| s.history));
    let toggle = move |_| {
        if let Some(t) = theme {
            t.settings.update(|s| s.history = !s.history);
        }
    };
    let items = move || {
        let list = ctx.list.get();
        (0..list.len())
            .map(|i| item(ctx, v, &list, i, h12()))
            .collect_view()
    };
    view! {
        <div class="sn-pane sn-list">
            <div class="sn-pane-head">
                <span class="sn-count">{move || format!("SNAPSHOTS · {}", ctx.list.with(Vec::len))}</span>
                <button class="sn-auto" class:on=auto on:click=toggle>{move || if auto() { "Auto-record on" } else { "Auto-record off" }}</button>
            </div>
            <div class="sn-scroll">
                {move || ctx.list.with(Vec::is_empty).then(|| view! { <div class="sn-empty">{EMPTY}</div> })}
                {items}
            </div>
        </div>
    }
}
