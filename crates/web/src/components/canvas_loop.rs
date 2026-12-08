// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The animation loop shared by the canvas components ported from `globe.js` (`Base`):
//! the buffer follows the element's size (device-pixel ratio capped at 2) and drawing
//! stops when the component unmounts.

use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// Largest device-pixel ratio drawn, as in the design.
const MAX_DPR: f64 = 2.0;
/// Sizing `globe.js` applied to every canvas it created.
pub const CANVAS_STYLE: &str =
    "position:absolute;left:0;top:0;width:100%;height:100%;display:block";
/// Sizing `globe.js` applied to the host element.
pub const HOST_STYLE: &str = "display:block;position:relative;width:100%;height:100%";

/// Draws one frame: context, CSS width and height, seconds since page start.
pub type Draw = Box<dyn Fn(&CanvasRenderingContext2d, f64, f64, f64)>;

/// Matches the canvas buffer to its box; returns the CSS size, or `None` while 0×0.
fn fit(canvas: &HtmlCanvasElement, ctx: &CanvasRenderingContext2d) -> Option<(f64, f64)> {
    let (w, h) = (
        f64::from(canvas.client_width()),
        f64::from(canvas.client_height()),
    );
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let dpr = web_sys::window()
        .map_or(1.0, |win| win.device_pixel_ratio())
        .clamp(1.0, MAX_DPR);
    let (bw, bh) = ((w * dpr).round() as u32, (h * dpr).round() as u32);
    if canvas.width() != bw || canvas.height() != bh {
        canvas.set_width(bw.max(1));
        canvas.set_height(bh.max(1));
        let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    }
    Some((w, h))
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

fn request(cell: &FrameCallback) {
    if let (Some(win), Some(cb)) = (web_sys::window(), cell.borrow().as_ref()) {
        let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
    }
}

/// Calls `draw` every animation frame until `alive` turns false.
pub fn start(canvas: HtmlCanvasElement, alive: Arc<AtomicBool>, draw: Draw) {
    let Some(ctx) = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
    else {
        return;
    };
    let cell: FrameCallback = Rc::new(RefCell::new(None));
    let next = cell.clone();
    *cell.borrow_mut() = Some(Closure::new(move |ms: f64| {
        if !alive.load(Ordering::Relaxed) {
            // Dropping the callback ends the loop and frees what `draw` holds.
            let _ = next.borrow_mut().take();
            return;
        }
        if let Some((w, h)) = fit(&canvas, &ctx) {
            draw(&ctx, w, h, ms / 1000.0);
        }
        request(&next);
    }));
    request(&cell);
}

/// Starts the loop once `canvas` is mounted and stops it on unmount. `make` builds the
/// draw function inside the effect, so it may hold browser-only values.
pub fn run_on(
    canvas: NodeRef<leptos::html::Canvas>,
    make: impl Fn() -> Draw + Send + Sync + 'static,
) {
    let alive = Arc::new(AtomicBool::new(true));
    let started = Arc::new(AtomicBool::new(false));
    let stop = alive.clone();
    on_cleanup(move || stop.store(false, Ordering::Relaxed));
    Effect::new(move |_| {
        if let Some(el) = canvas.get()
            && !started.swap(true, Ordering::Relaxed)
        {
            start(el, alive.clone(), make());
        }
    });
}

/// A plain animated canvas (no pointer input) filling its box.
#[component]
pub fn AnimatedCanvas(
    label: &'static str,
    /// Builds the per-frame draw function.
    make: Box<dyn Fn() -> Draw + Send + Sync>,
) -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    run_on(canvas, make);
    view! {
        <div style=HOST_STYLE>
            <canvas node_ref=canvas role="img" aria-label=label style=CANVAS_STYLE></canvas>
        </div>
    }
}
