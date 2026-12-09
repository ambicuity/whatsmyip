// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The compare pane: the selected snapshot against another, section by section.

use super::{View, fmt, fmt_day, fmt_range};
use crate::components::icon::Icon;
use crate::pages::values::NA;
use crate::snapshots::SnapshotCtx;
use crate::theme::ThemeCtx;
use leptos::prelude::*;
use shared::snapshot::{self, GroupDiff, SectionDiff, Snapshot};

fn title(s: &Snapshot) -> String {
    if !s.name.is_empty() {
        return s.name.clone();
    }
    let ip = snapshot::ip_of(s).unwrap_or(NA);
    format!("{} · {ip}", snapshot::country_of(s).unwrap_or(NA))
}

fn rows(g: GroupDiff) -> impl IntoView {
    let rows = g.rows.into_iter().map(|r| match r.old {
        None => view! { <div class="sn-row same"><span class="sn-k">{r.k}":"</span><span class="sn-v">{r.v}</span></div> }.into_any(),
        Some(old) => view! {
            <div class="sn-row del"><span>"-"</span><span class="sn-k">{r.k.clone()}":"</span><span class="sn-v">{old}</span></div>
            <div class="sn-row add"><span>"+"</span><span class="sn-k">{r.k}":"</span><span class="sn-v">{r.v}</span></div>
        }
        .into_any(),
    });
    view! { <div class="sn-src">"@@ "{g.src}" @@"</div>{rows.collect_view()} }
}

fn section(d: SectionDiff, closed: RwSignal<Vec<&'static str>>) -> impl IntoView {
    let key = d.key;
    let open = move || !closed.with(|c| c.contains(&key));
    let toggle = move |_| {
        closed.update(|c| {
            if c.contains(&key) {
                c.retain(|k| *k != key)
            } else {
                c.push(key)
            }
        })
    };
    let chg = (d.changes > 0).then(|| {
        format!(
            "{} {}",
            d.changes,
            if d.changes == 1 { "change" } else { "changes" }
        )
    });
    let groups = d.groups;
    let has_groups = !groups.is_empty();
    let not_run = d.not_run.then(|| {
        format!(
            "The {} only runs when you start it from the dashboard.",
            d.title
        )
    });
    view! {
        <div class="sn-sec">
            <div class="sn-sec-head">
                <span class="sn-sec-title"><Icon id=d.icon size=16 />{d.title}{chg.map(|c| view! { <span class="sn-chg">{c}</span> })}</span>
                <button class="sn-sec-tog" on:click=toggle>{move || if open() { "Collapse all" } else { "Expand all" }}</button>
            </div>
            {not_run.map(|t| view! { <div class="sn-notrun"><span class="sn-notrun-h">"Not run in this snapshot"</span><span>{t}</span></div> })}
            <Show when=move || open() && has_groups>
                <div class="sn-diff">{groups.clone().into_iter().map(rows).collect_view()}</div>
            </Show>
        </div>
    }
}

fn base_select(v: View, list: &[Snapshot]) -> impl IntoView + use<> {
    let cur = v.current(list).map(|c| c.id.clone());
    let base = v.base(list).map(|b| b.id.clone()).unwrap_or_default();
    let n = list.len();
    let opts: Vec<(String, String)> = list
        .iter()
        .enumerate()
        .filter(|(_, s)| Some(&s.id) != cur.as_ref())
        .map(|(i, s)| {
            let label = if s.name.is_empty() {
                snapshot::ip_of(s).unwrap_or(NA).to_string()
            } else {
                s.name.clone()
            };
            (
                s.id.clone(),
                format!("#{} · {label} · {}", n - i, fmt_day(s.ts)),
            )
        })
        .collect();
    let empty = opts.is_empty();
    view! {
        <span class="sn-select">
            <select prop:value=base on:change=move |e| v.base_pick.set(Some(event_target_value(&e)))>
                {empty.then(|| view! { <option value="">"No other snapshots"</option> })}
                {opts.into_iter().map(|(id, t)| view! { <option value=id>{t}</option> }).collect_view()}
            </select>
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"></path></svg>
        </span>
    }
}

fn summary_bar(text: String, changed: bool) -> impl IntoView {
    view! {
        <div class="sn-sum" class:chg=changed>
            <Icon id=if changed { "i-activity" } else { "i-check" } size=15 /><span>{text}</span>
        </div>
    }
}

fn body(ctx: SnapshotCtx, v: View, h12: bool, closed: RwSignal<Vec<&'static str>>) -> AnyView {
    let list = ctx.list.get();
    let Some(cur) = v.current(&list).cloned() else {
        return summary_bar("No snapshot selected.".into(), false).into_any();
    };
    let base = v.base(&list).cloned();
    let diffs = snapshot::diff(&cur.data, base.as_ref().map(|b| &b.data), v.only.get());
    let total: usize = diffs.iter().map(|d| d.changes).sum();
    let when = base.as_ref().map(|b| fmt(b.ts, h12));
    let text = snapshot::summary(when.as_deref(), total);
    view! {
        {summary_bar(text, base.is_some() && total > 0)}
        {diffs.into_iter().map(|d| section(d, closed)).collect_view()}
    }
    .into_any()
}

fn head(
    ctx: SnapshotCtx,
    v: View,
    h12: impl Fn() -> bool + Send + Sync + Copy + 'static,
) -> impl IntoView {
    let cur = move || ctx.list.with(|l| v.current(l).cloned());
    let range = move || {
        cur().map(|c| {
            let this = ctx.visit.get().as_deref() == Some(c.id.as_str());
            format!(
                "{}{}",
                fmt_range(&c, h12()),
                if this { " · This visit" } else { "" }
            )
        })
    };
    view! {
        <div class="sn-pane-head wrap">
            <div class="sn-cur">
                <span class="sn-cur-title">{move || cur().map_or_else(|| NA.to_string(), |c| title(&c))}</span>
                <span class="sn-range">{range}</span>
            </div>
            <div class="sn-controls">
                <span class="sn-with">"Compare with"</span>
                {move || ctx.list.with(|l| base_select(v, l))}
                <button class="sn-only" class:on=move || v.only.get() on:click=move |_| v.only.update(|o| *o = !*o)>"Changes only"</button>
            </div>
        </div>
    }
}

pub fn compare_pane(ctx: SnapshotCtx, v: View) -> impl IntoView {
    let theme = use_context::<ThemeCtx>();
    let h12 = move || theme.is_some_and(|t| t.settings.with(|s| s.clock == "12h"));
    let closed = RwSignal::new(Vec::new());
    view! {
        <div class="sn-pane">
            {head(ctx, v, h12)}
            <div class="sn-scroll sn-cmp">{move || body(ctx, v, h12(), closed)}</div>
        </div>
    }
}
