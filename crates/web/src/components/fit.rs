// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-10
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The design's fit-to-screen (`fit` and `fitHome` in `WhatsMyIP.dc.html`): on wide
//! screens a dashboard tool, and Home's card grid, shrink with CSS zoom to fit the window.
//! Below 900 px nothing is scaled; the page scrolls instead.

use leptos::prelude::*;
use std::time::Duration;
use web_sys::HtmlElement;

/// Below this width the design stacks content and scrolls instead of scaling.
const NARROW_PX: f64 = 900.0;
/// Height of the sticky header.
const HEADER_PX: f64 = 64.0;
/// Space kept under a dashboard tool.
const BOTTOM_GAP: f64 = 20.0;
/// Smallest zoom for a dashboard tool and for Home.
const MIN_TOOL_ZOOM: f64 = 0.55;
const MIN_HOME_ZOOM: f64 = 0.45;
/// Later re-fits, for fonts and data that arrive after the first frame.
const LATER_MS: [u64; 2] = [600, 1500];
/// The inline sponsor strip's top margin (`.sp-inline`).
const STRIP_GAP: f64 = 20.0;

/// Asks the open page to fit again when a tool's own content changes size (results,
/// answers, toggles), as the design re-fits after every render.
#[derive(Clone, Copy)]
pub struct Refit(Trigger);

impl Refit {
    pub fn new() -> Self {
        Self(Trigger::new())
    }

    pub fn track(&self) {
        self.0.track();
    }
}

impl Default for Refit {
    fn default() -> Self {
        Self::new()
    }
}

/// Re-fits the page whenever what `watch` reads changes; nothing outside a dashboard.
pub fn refit_on(watch: impl Fn() + 'static) {
    let Some(Refit(trigger)) = use_context::<Refit>() else {
        return;
    };
    Effect::new(move |_| {
        watch();
        trigger.notify();
    });
}

fn window_size() -> Option<(f64, f64)> {
    let win = web_sys::window()?;
    let read =
        |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| v.ok().and_then(|v| v.as_f64());
    Some((read(win.inner_width())?, read(win.inner_height())?))
}

fn set(el: &HtmlElement, prop: &str, value: Option<String>) {
    let style = el.style();
    let _ = match value {
        Some(v) => style.set_property(prop, &v),
        None => style.remove_property(prop).map(|_| ()),
    };
}

/// Scales a dashboard tool so its height fits between its top and the window bottom.
/// Height of the sponsor strip inside `scope` (`None`: the whole document), so the page
/// leaves room for it on screen as the design does.
fn strip_height(scope: Option<&web_sys::Element>, kind: &str) -> f64 {
    let sel = format!("[data-sponsors=\"{kind}\"]");
    let found = match scope {
        Some(s) => s.query_selector(&sel).ok().flatten(),
        None => web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector(&sel).ok().flatten()),
    };
    found.map_or(0.0, |e| e.get_bounding_client_rect().height())
}

pub fn fit_tool(el: &HtmlElement) {
    let Some((w, h)) = window_size() else { return };
    if w < NARROW_PX {
        set(el, "zoom", None);
        return;
    }
    let scroll_y = web_sys::window()
        .and_then(|win| win.scroll_y().ok())
        .unwrap_or(0.0);
    let strip = el
        .parent_element()
        .map_or(0.0, |p| strip_height(Some(&p), "inline"));
    let strip = if strip > 0.0 { strip + STRIP_GAP } else { 0.0 };
    let avail = h - (el.get_bounding_client_rect().top() + scroll_y) - BOTTOM_GAP - strip;
    let mut zoom = 1.0;
    set(el, "zoom", Some("1".into()));
    for _ in 0..4 {
        let height = el.get_bounding_client_rect().height();
        if height <= avail + 1.0 {
            break;
        }
        zoom = (zoom * avail / height).clamp(MIN_TOOL_ZOOM, 1.0);
        set(el, "zoom", Some(zoom.to_string()));
    }
}

/// Height Home's grid needs, measured exactly as the design's `fitHome` does: the span of
/// the grid and its cards plus the space under the lowest card. Because that space is
/// counted on top of the full grid, the design settles near zoom 0.8 even when the cards
/// would fit; porting it as-is keeps the layout 1:1.
fn home_need(grid: &HtmlElement, zoom: f64) -> f64 {
    let g = grid.get_bounding_client_rect();
    let kids = grid.children();
    let rects: Vec<web_sys::DomRect> = (0..kids.length())
        .filter_map(|i| kids.item(i))
        .map(|c| c.get_bounding_client_rect())
        .collect();
    let shown = rects.iter().filter(|r| r.height() > 0.0);
    let lo = shown.clone().map(|r| r.top()).fold(g.top(), f64::min);
    let hi = shown.map(|r| r.bottom()).fold(g.bottom(), f64::max);
    let lowest = rects
        .iter()
        .map(|r| r.bottom())
        .fold(f64::NEG_INFINITY, f64::max);
    let gap = if lowest.is_finite() {
        g.bottom() - lowest
    } else {
        0.0
    };
    (f64::from(grid.scroll_height()) * zoom).max(hi - lo + gap)
}

/// Scales Home's card grid so it fits under the header.
pub fn fit_home(grid: &HtmlElement) {
    let Some((w, h)) = window_size() else { return };
    let main = grid
        .parent_element()
        .and_then(|p| wasm_bindgen::JsCast::dyn_into::<HtmlElement>(p).ok());
    if w < NARROW_PX {
        set(grid, "zoom", None);
        set(grid, "height", None);
        if let Some(m) = &main {
            set(m, "height", None);
        }
        return;
    }
    let avail = h - HEADER_PX - strip_height(None, "full");
    if let Some(m) = &main {
        set(m, "height", Some(format!("{avail}px")));
    }
    let mut zoom = 1.0;
    set(grid, "zoom", Some("1".into()));
    set(grid, "height", Some(format!("{avail}px")));
    for _ in 0..6 {
        let need = home_need(grid, zoom);
        if need <= avail + 1.0 {
            break;
        }
        zoom = (zoom * avail / need * 0.99).max(MIN_HOME_ZOOM);
        set(grid, "zoom", Some(zoom.to_string()));
        set(grid, "height", Some(format!("{}px", avail / zoom)));
    }
}

/// Runs `fit` on `node` after mount, whenever `watch` (which reads the signals the
/// content depends on) changes, and on every window resize.
pub fn install(
    node: NodeRef<leptos::html::Div>,
    fit: fn(&HtmlElement),
    watch: impl Fn() + 'static,
) {
    // Timers may fire after the page is gone; `try_` reads skip a disposed node.
    let run = move || {
        if let Some(el) = node.try_get_untracked().flatten() {
            fit(&el);
        }
    };
    Effect::new(move |_| {
        watch();
        if node.get().is_some() {
            set_timeout(run, Duration::ZERO);
            for ms in LATER_MS {
                set_timeout(run, Duration::from_millis(ms));
            }
        }
    });
    let handle = window_event_listener(leptos::ev::resize, move |_| run());
    on_cleanup(move || handle.remove());
}
