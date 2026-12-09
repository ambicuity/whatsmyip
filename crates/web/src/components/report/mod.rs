// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Diagnostic Report panel. It bundles results this browser already has into JSON that
//! the visitor can preview or download. Share links need the server-side tools, so that
//! button is shown disabled and never creates a URL.

mod sections;

pub use sections::available;

use crate::components::icon::Icon;
use crate::download;
use crate::probe::navigator;
use crate::theme::ThemeCtx;
use crate::visitor::{ResultsCtx, VisitorCtx};
use leptos::prelude::*;
use shared::report::{self, SECTIONS};
use std::cell::RefCell;
use std::collections::BTreeSet;
use wasm_bindgen::JsCast;

const LEAD: &str = "Bundle your completed test results into one report and share it with a friend or support team for network diagnosis. Nothing leaves this device until you copy, download or create a link.";
const FILE: &str = "diagnostic-report.json";
const LINK_LATER: &str = "Share links arrive with the server-side tools";
const EXPIRES: [&str; 5] = ["15 mins", "1 hour", "1 day", "7 days", "30 days"];

#[derive(Debug, Clone, PartialEq)]
pub struct ReportState {
    pub sel: BTreeSet<&'static str>,
    pub mask: bool,
    pub expire: String,
    pub preview: bool,
}

#[derive(Clone, Copy)]
struct Sources {
    visitor: Option<VisitorCtx>,
    results: Option<ResultsCtx>,
    theme: Option<ThemeCtx>,
}

/// `None` while the panel is closed.
#[derive(Clone, Copy)]
pub struct ReportCtx(pub RwSignal<Option<ReportState>>, Sources);

thread_local! {
    /// The element focused before the panel opened; focus returns there on close.
    static OPENER: RefCell<Option<web_sys::HtmlElement>> = const { RefCell::new(None) };
}

/// The settings' expiry in the panel's own options ("24 hours" is "1 day").
fn panel_expire(setting: &str) -> String {
    match setting {
        "24 hours" => "1 day".to_string(),
        s if EXPIRES.contains(&s) => s.to_string(),
        _ => EXPIRES[0].to_string(),
    }
}

impl ReportCtx {
    fn sections(self) -> Vec<(&'static str, serde_json::Value)> {
        available(self.1.visitor, self.1.results, &navigator::read())
    }

    /// Opens with every available section selected.
    pub fn open(self) {
        let active = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
        OPENER.with(|o| *o.borrow_mut() = active);
        let sel = untrack(|| self.sections())
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        let expire = self.1.theme.map_or_else(
            || EXPIRES[0].to_string(),
            |t| panel_expire(&t.settings.with_untracked(|s| s.expire.clone())),
        );
        self.0.set(Some(ReportState {
            sel,
            mask: false,
            expire,
            preview: false,
        }));
    }

    pub fn close(self) {
        self.0.set(None);
        if let Some(el) = OPENER.with(|o| o.borrow_mut().take()) {
            let _ = el.focus();
        }
    }

    fn update(self, f: impl FnOnce(&mut ReportState)) {
        self.0.update(|s| {
            if let Some(s) = s {
                f(s);
            }
        });
    }

    /// The report text for the current selection.
    fn json(self) -> Option<String> {
        let st = self.0.get()?;
        let chosen: Vec<(String, serde_json::Value)> = self
            .sections()
            .into_iter()
            .filter(|(n, _)| st.sel.contains(n))
            .map(|(n, v)| (n.to_string(), v))
            .collect();
        let iso = js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .unwrap_or_default();
        let generated = format!("{}Z", iso.get(..16).unwrap_or(&iso));
        Some(report::build(chosen, st.mask, &st.expire, &generated))
    }
}

pub fn provide_report() -> ReportCtx {
    let ctx = ReportCtx(
        RwSignal::new(None),
        Sources {
            visitor: use_context(),
            results: use_context(),
            theme: use_context(),
        },
    );
    provide_context(ctx);
    ctx
}

pub fn use_report() -> Option<ReportCtx> {
    use_context::<ReportCtx>()
}

fn chips(ctx: ReportCtx) -> impl IntoView {
    let names = Memo::new(move |_| {
        ctx.sections()
            .into_iter()
            .map(|(n, _)| n)
            .collect::<Vec<_>>()
    });
    let sel = move |n: &str| {
        ctx.0
            .with(|s| s.as_ref().is_some_and(|s| s.sel.contains(n)))
    };
    let count = move || {
        let have = names.get();
        let n = have.iter().filter(|n| sel(n)).count();
        format!("{n} of {} completed tests selected", have.len())
    };
    let chip = move |name: &'static str| {
        let tested = move || names.with(|h| h.contains(&name));
        let toggle = move |_| {
            ctx.update(|s| {
                if !s.sel.remove(name) {
                    s.sel.insert(name);
                }
            })
        };
        view! {
            <button class="rp-chip" class:on=move || sel(name) class:untested=move || !tested() disabled=move || !tested() on:click=toggle>
                {name}{move || (!tested()).then(|| view! { <span class="rp-nt">"(not tested)"</span> })}
            </button>
        }
    };
    view! {
        <div class="rp-tests">
            <div class="rp-tests-head"><span class="rp-h">"Tests to include"</span><span class="rp-count">{count}</span></div>
            <div class="rp-chips">{SECTIONS.map(chip)}</div>
        </div>
    }
}

fn options(ctx: ReportCtx) -> impl IntoView {
    let mask = move || ctx.0.with(|s| s.as_ref().is_some_and(|s| s.mask));
    let expire = move || {
        ctx.0
            .with(|s| s.as_ref().map(|s| s.expire.clone()).unwrap_or_default())
    };
    view! {
        <div class="rp-opts">
            <button class="rp-mask" class:on=mask aria-pressed=move || mask().to_string() on:click=move |_| ctx.update(|s| s.mask = !s.mask)>
                <span class="rp-switch"><span class="rp-knob"></span></span>"Mask IP tails"
            </button>
            <label class="rp-expire">"Auto-delete after"
                <span class="rp-select">
                    <select prop:value=expire on:change=move |e| { let v = event_target_value(&e); ctx.update(|s| s.expire = v); }>
                        {EXPIRES.map(|o| view! { <option value=o>{o}</option> })}
                    </select>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"></path></svg>
                </span>
            </label>
        </div>
    }
}

fn preview(ctx: ReportCtx) -> impl IntoView {
    let open = move || ctx.0.with(|s| s.as_ref().is_some_and(|s| s.preview));
    view! {
        <div class="rp-prev">
            <button class="rp-prev-tog" class:open=open on:click=move |_| ctx.update(|s| s.preview = !s.preview)>
                "Preview shared content"<Icon id="i-chev" size=14 />
            </button>
            {move || open().then(|| view! { <div class="rp-json">{move || ctx.json().unwrap_or_default()}</div> })}
        </div>
    }
}

fn actions(ctx: ReportCtx) -> impl IntoView {
    let none = move || ctx.0.with(|s| s.as_ref().is_none_or(|s| s.sel.is_empty()));
    let save = move |_| {
        if none() {
            return;
        }
        if let Some(text) = ctx.json() {
            download::json(FILE, &text);
        }
    };
    view! {
        <div class="rp-actions">
            <button class="rp-link" aria-disabled="true" title=LINK_LATER><Icon id="i-link" size=16 />"Create Share Link"</button>
            <button class="rp-dl" class:dim=none on:click=save><Icon id="i-file" size=16 />"Download JSON"</button>
        </div>
    }
}

fn panel(ctx: ReportCtx) -> impl IntoView {
    let close_ref = NodeRef::<leptos::html::Button>::new();
    close_ref.on_load(|b| {
        let _ = b.focus();
    });
    let esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            ctx.close();
        }
    });
    on_cleanup(move || esc.remove());
    view! {
        <div class="rp-scrim" data-screen="report" on:click=move |_| ctx.close()>
            <div class="rp" role="dialog" aria-modal="true" aria-label="Diagnostic Report" on:click=|e| e.stop_propagation()>
                <div class="rp-head">
                    <span class="rp-title"><Icon id="i-share" size=18 />"Diagnostic Report"</span>
                    <button class="rp-x" title="Close" node_ref=close_ref on:click=move |_| ctx.close()>"×"</button>
                </div>
                <p class="rp-lead">{LEAD}</p>
                {chips(ctx)}
                {options(ctx)}
                {preview(ctx)}
                {actions(ctx)}
            </div>
        </div>
    }
}

#[component]
pub fn ReportPanel() -> impl IntoView {
    let Some(ctx) = use_report() else {
        return ().into_any();
    };
    let open = Memo::new(move |_| ctx.0.with(Option::is_some));
    (move || open.get().then(|| panel(ctx))).into_any()
}

#[cfg(test)]
mod tests {
    use super::panel_expire;

    #[test]
    fn settings_expiry_maps_to_panel_options() {
        assert_eq!(panel_expire("24 hours"), "1 day");
        assert_eq!(panel_expire("7 days"), "7 days");
        assert_eq!(panel_expire("Never"), "15 mins");
    }
}
