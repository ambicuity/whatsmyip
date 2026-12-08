// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Home (`WhatsMyIP.dc.html` lines 83–174): the hero globe with the visitor's own
//! address, network and place, the globe controls and the last results of this visit.

mod bottom;
mod controls;
mod identity;

use crate::components::globe::{Globe, GlobeVariant};
use crate::components::search::PendingInput;
use crate::router::navigate;
use crate::storage;
use crate::theme::use_theme;
use crate::visitor::{Load, use_results, use_visitor};
use leptos::prelude::*;
use shared::api::IpInfo;
use shared::route::Route;
use std::time::Duration;

/// Shown for anything this visit could not measure or look up.
pub(crate) const NA: &str = "not available";
/// Shown while `/api/ip` is loading.
pub(crate) const LOOKING: &str = "Looking up…";
/// How long a copy button reads COPIED, as in the design.
const COPIED_MS: u64 = 1500;
/// Below this width the design stacks the cards under a shorter globe.
const NARROW_PX: f64 = 900.0;
/// Height of the sticky header.
const HEADER_PX: f64 = 64.0;
/// Smallest zoom the design's fit allows.
const MIN_ZOOM: f64 = 0.45;

/// The text for one field of the visitor's data.
pub(crate) fn field(info: &Load<IpInfo>, pick: impl Fn(&IpInfo) -> Option<String>) -> String {
    match info {
        Load::Loading => LOOKING.to_string(),
        Load::Ready(i) => pick(i).unwrap_or_else(|| NA.to_string()),
        Load::Failed(_) => NA.to_string(),
    }
}

/// Copies `text` and marks `key` as copied for a moment.
pub(crate) fn copy_flash(text: &str, key: &'static str, copied: RwSignal<Option<&'static str>>) {
    if let Some(w) = web_sys::window() {
        // Not awaited: the label changes at once and resets itself.
        let _pending = w.navigator().clipboard().write_text(text);
    }
    copied.set(Some(key));
    set_timeout(
        move || {
            if copied.get_untracked() == Some(key) {
                copied.set(None);
            }
        },
        Duration::from_millis(COPIED_MS),
    );
}

/// Opens a tool, handing it `input` when given.
pub(crate) fn open_tool(name: &str, input: Option<String>) {
    if let Some(pending) = use_context::<PendingInput>() {
        pending.0.set(input.map(|i| (name.to_string(), i)));
    }
    storage::set_last_tool(name);
    navigate(&Route::Tool(name.to_string()));
}

fn css_px(v: f64) -> String {
    format!("{v}px")
}

/// Scales the card grid down so it fits the window, as the design's `fitHome` does.
fn fit(grid: &web_sys::HtmlElement) {
    let Some(win) = web_sys::window() else { return };
    let style = grid.style();
    let size = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64());
    let (Some(w), Some(h)) = (size(win.inner_width()), size(win.inner_height())) else {
        return;
    };
    if w < NARROW_PX {
        let _ = style.remove_property("zoom");
        let _ = style.remove_property("height");
        return;
    }
    let avail = h - HEADER_PX;
    let mut zoom = 1.0;
    let _ = style.set_property("zoom", "1");
    let _ = style.set_property("height", &css_px(avail));
    for _ in 0..6 {
        let need = f64::from(grid.scroll_height()) * zoom;
        if need <= avail + 1.0 {
            break;
        }
        zoom = (zoom * avail / need * 0.99).max(MIN_ZOOM);
        let _ = style.set_property("zoom", &zoom.to_string());
        let _ = style.set_property("height", &css_px(avail / zoom));
    }
}

/// Fits the grid after mount, after fonts settle, and on every resize.
fn install_fit(grid: NodeRef<leptos::html::Div>) {
    let run = move || {
        if let Some(el) = grid.get_untracked() {
            fit(&el);
        }
    };
    Effect::new(move |_| {
        if grid.get().is_some() {
            run();
            for ms in [600, 1500] {
                set_timeout(run, Duration::from_millis(ms));
            }
        }
    });
    let handle = window_event_listener(leptos::ev::resize, move |_| run());
    on_cleanup(move || handle.remove());
}

#[component]
pub fn Home() -> impl IntoView {
    let settings = use_theme().settings;
    let info = use_visitor().info;
    let latency = use_results().latency;
    let origin = Signal::derive(move || {
        info.with(|l| match l {
            Load::Ready(i) => i.lat.zip(i.lng),
            _ => None,
        })
    });
    let targets = Signal::derive(move || {
        latency.with(|l| {
            l.iter()
                .flatten()
                .map(|e| (e.lat, e.lng))
                .collect::<Vec<_>>()
        })
    });
    let grid = NodeRef::<leptos::html::Div>::new();
    install_fit(grid);
    view! {
        <main class="home-main">
            <div class="home-globe">
                <Globe
                    variant=GlobeVariant::Hero
                    rotate=Signal::derive(move || settings.with(|s| s.rotate))
                    satellite=Signal::derive(move || settings.with(|s| s.layer == "Satellite"))
                    ping=Signal::derive(move || settings.with(|s| s.ping))
                    arcs=Signal::derive(move || settings.with(|s| s.arcs))
                    origin=origin
                    targets=targets
                />
            </div>
            <div class="home-grid" node_ref=grid>
                <identity::IdentityCard />
                <controls::ControlsCard />
                <bottom::BottomRow />
            </div>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_reads_loading_ready_and_failed() {
        let ip = |i: &IpInfo| Some(i.ip.clone());
        assert_eq!(field(&Load::Loading, ip), LOOKING);
        assert_eq!(field(&Load::Failed("x".into()), ip), NA);
        let ready = Load::Ready(IpInfo::new("198.51.100.7".into()));
        assert_eq!(field(&ready, ip), "198.51.100.7");
        assert_eq!(field(&ready, |i| i.city.clone()), NA);
    }
}
