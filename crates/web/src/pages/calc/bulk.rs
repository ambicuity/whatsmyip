// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bulk IP Lookup card: one POST to `/api/bulk`, rows from the API only.

use crate::components::fit;
use crate::components::icon::Icon;
use crate::net::post_json;
use crate::pages::values::{Latest, NA};
use leptos::prelude::*;
use leptos::task::spawn_local;
use shared::api::BulkItem;
use shared::batch::{self, BulkRow};
use shared::format::mark_location;
use wasm_bindgen::JsCast;

const EMPTY: &str = "No results yet. Paste IPs and analyze the batch.";
/// Country badge for a row without one (the design's own marker).
const NO_CC: &str = "N/A";

#[derive(Clone, Copy)]
pub struct BulkState {
    pub batch: RwSignal<String>,
    pub rows: RwSignal<Vec<BulkRow>>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    latest: Latest,
}

impl Default for BulkState {
    fn default() -> Self {
        Self {
            batch: RwSignal::new(String::new()),
            rows: RwSignal::new(Vec::new()),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            latest: Latest::new(),
        }
    }
}

impl BulkState {
    /// Search input: fills the batch and runs it.
    pub fn apply(&self, input: String) {
        self.batch.set(input);
        self.run();
    }

    /// Drops any answer still on its way (Clear).
    pub fn cancel(&self) {
        self.latest.next();
        self.busy.set(false);
    }

    pub fn run(&self) {
        let ips = batch::parse(&self.batch.get_untracked());
        let id = self.latest.next();
        self.error.set(None);
        if ips.is_empty() {
            self.rows.set(Vec::new());
            return;
        }
        let s = *self;
        s.busy.set(true);
        spawn_local(async move {
            let got = post_json::<Vec<BulkItem>>("/api/bulk", &ips.join("\n")).await;
            if !s.latest.is(id) {
                return;
            }
            s.busy.set(false);
            match got {
                Ok(items) => s.rows.set(rows(items)),
                Err(e) => {
                    s.rows.set(Vec::new());
                    s.error.set(Some(e.user_text()));
                }
            }
        });
    }
}

fn row(i: BulkItem) -> BulkRow {
    let na = || NA.to_string();
    let ok = i.error.is_none();
    BulkRow {
        cc: i.country.unwrap_or_else(|| NO_CC.to_string()),
        loc: i
            .error
            .or_else(|| {
                let source = i.city_source.as_deref();
                i.location.as_deref().map(|l| mark_location(l, source))
            })
            .unwrap_or_else(na),
        asn: i
            .asn
            .as_deref()
            .and_then(|a| a.split_whitespace().next())
            .map_or_else(na, str::to_string),
        isp: if ok {
            i.org.unwrap_or_else(na)
        } else {
            String::new()
        },
        subnet: i.network.unwrap_or_else(na),
        // A browser cannot time a round trip to an arbitrary address.
        lat: na(),
        ip: i.ip,
        ok,
    }
}

/// Display rows for the API's answer; an error row carries the API's message as location.
pub fn rows(items: Vec<BulkItem>) -> Vec<BulkRow> {
    items.into_iter().map(row).collect()
}

fn download(name: &str, text: &str, mime: &str) -> Option<()> {
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let parts = js_sys::Array::of1(&text.into());
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let a: web_sys::HtmlAnchorElement = web_sys::window()?
        .document()?
        .create_element("a")
        .ok()?
        .dyn_into()
        .ok()?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    set_timeout(
        move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        },
        std::time::Duration::from_secs(10),
    );
    Some(())
}

fn row_view(r: BulkRow) -> impl IntoView {
    let ok = r.ok;
    view! {
        <div class="cb-tr">
            <span class="cb-wrap">{r.ip}</span>
            <span class="cb-loc"><span class="cb-cc">{r.cc}</span>{r.loc}</span>
            <span class="cb-asn">{r.asn}<span class="cb-isp">{r.isp}</span></span>
            <span class="cb-wrap">{r.subnet}</span>
            <span>{r.lat}</span>
            <span class="cb-st" class:bad=!ok aria-label=if ok { "OK" } else { "Error" }>{if ok { "✓" } else { "!" }}</span>
        </div>
    }
}

fn empty_row(state: BulkState) -> impl IntoView {
    move || {
        match state.error.get() {
        Some(msg) => view! {
            <div class="cb-empty" role="alert">{msg}
                <button class="cb-retry" data-action="retry" on:click=move |_| state.run()>"Retry"</button>
            </div>
        }
        .into_any(),
        None => view! { <div class="cb-empty">{EMPTY}</div> }.into_any(),
    }
    }
}

fn table(state: BulkState) -> impl IntoView {
    let rows = state.rows;
    view! {
        <span class="cb-section">"BATCH RESULTS"</span>
        <div class="cb-table">
            <div class="cb-table-inner">
                <div class="cb-th"><span>"IP Address"</span><span>"Location"</span><span>"ASN & ISP"</span><span>"Subnet (CIDR)"</span><span>"Latency"</span><span>"Status"</span></div>
                {move || rows.with(Vec::is_empty).then(|| empty_row(state))}
                {move || rows.get().into_iter().map(row_view).collect_view()}
            </div>
        </div>
    }
}

fn actions(state: BulkState) -> impl IntoView {
    let rows = state.rows;
    let csv = move |_| {
        download(
            "bulk-ip-lookup.csv",
            &rows.with(|r| batch::csv(r)),
            "text/csv",
        );
    };
    let json = move |_| {
        download(
            "bulk-ip-lookup.json",
            &rows.with(|r| batch::json(r)),
            "application/json",
        );
    };
    let clear = move |_| {
        state.batch.set(String::new());
        state.cancel();
        state.error.set(None);
        rows.set(Vec::new());
    };
    view! {
        <div class="cb-actions">
            <button class="cb-btn" on:click=csv><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V3"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path><path d="m7 10 5 5 5-5"></path></svg>"CSV Export"</button>
            <button class="cb-btn" on:click=json><Icon id="i-file" size=15 />"JSON Export"</button>
            <button class="cb-btn" on:click=clear><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"></path><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"></path><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path></svg>"Clear Batch"</button>
        </div>
    }
}

#[component]
pub fn BulkCard(state: BulkState, #[prop(into)] active: Signal<bool>) -> impl IntoView {
    let (text, busy) = (state.batch, state.busy);
    fit::refit_on(move || {
        state.rows.track();
        state.error.track();
    });
    let label = move || {
        if busy.get() {
            "Analyzing…".to_string()
        } else {
            format!(
                "Analyze Batch ({} IPs detected)",
                text.with(|t| batch::parse(t).len())
            )
        }
    };
    view! {
        <div class="cb-card" class:active=active data-part="bulk">
            <span class="cb-head">"BULK IP LOOKUP (BATCH ANALYZER)"</span>
            <div class="cb-body bulk">
                <span class="cb-prompt">"Enter up to 50 IP addresses (one per line or comma-separated):"</span>
                <textarea class="cb-batch" rows="7" aria-label="IP addresses" prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e))></textarea>
                <button class="cb-analyze" style:opacity=move || if busy.get() { "0.7" } else { "1" } disabled=move || busy.get() on:click=move |_| state.run()>{label}</button>
                <div class="cb-rule"></div>
                {table(state)}
                {actions(state)}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_map_api_items() {
        let ok = BulkItem {
            ip: "1.128.0.1".into(),
            country: None,
            asn: Some("AS1221 (Telstra Pty Ltd)".into()),
            location: None,
            error: None,
            org: Some("Telstra Pty Ltd".into()),
            network: None,
            city_source: None,
        };
        let bad = BulkItem::failed("10.0.0.1".into(), "Private address".into());
        let r = rows(vec![ok, bad]);
        assert_eq!(
            (r[0].asn.as_str(), r[0].isp.as_str()),
            ("AS1221", "Telstra Pty Ltd")
        );
        assert_eq!(
            (r[0].cc.as_str(), r[0].loc.as_str(), r[0].subnet.as_str()),
            ("N/A", NA, NA)
        );
        assert_eq!(r[0].lat, NA);
        assert!(r[0].ok && !r[1].ok);
        assert_eq!(
            (r[1].loc.as_str(), r[1].isp.as_str()),
            ("Private address", "")
        );
    }
}
