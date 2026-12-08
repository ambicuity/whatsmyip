// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The design's globe (`ip-globe` in `globe.js`), drawn in Rust on a canvas. The beacon
//! is the visitor's location; arcs go only to places a tool actually measured.

mod paint;
mod scene;

use leptos::prelude::*;
use scene::{Drag, Motion, Props, lock};
pub use shared::globe::Variant as GlobeVariant;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Degrees of turn per pixel dragged, and tilt per pixel, as in the design.
const DRAG_TURN: f64 = 0.35;
const DRAG_TILT: f64 = 0.004;
const TILT_RANGE: (f64, f64) = (-0.3, 1.0);

#[component]
pub fn Globe(
    variant: GlobeVariant,
    #[prop(into)] rotate: Signal<bool>,
    #[prop(into)] satellite: Signal<bool>,
    #[prop(into)] ping: Signal<bool>,
    #[prop(into)] arcs: Signal<bool>,
    /// The visitor's latitude and longitude; no beacon when unknown.
    #[prop(into)]
    origin: Signal<Option<(f64, f64)>>,
    /// Measured places to draw arcs to.
    #[prop(into)]
    targets: Signal<Vec<(f64, f64)>>,
) -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let motion = Arc::new(Mutex::new(Motion::default()));
    let alive = Arc::new(AtomicBool::new(true));
    let started = Arc::new(AtomicBool::new(false));
    let props = Props {
        variant,
        rotate,
        satellite,
        ping,
        arcs,
        origin,
        targets,
    };
    let stop = alive.clone();
    on_cleanup(move || stop.store(false, Ordering::Relaxed));
    let loop_motion = motion.clone();
    Effect::new(move |_| {
        if let Some(el) = canvas.get()
            && !started.swap(true, Ordering::Relaxed)
        {
            scene::start(el, props, loop_motion.clone(), alive.clone());
        }
    });
    let (down, moved, up) = (motion.clone(), motion.clone(), motion);
    view! {
        <div class="globe" style="display:block;position:relative;width:100%;height:100%">
            <canvas
                node_ref=canvas
                class="globe-canvas"
                style="position:absolute;left:0;top:0;width:100%;height:100%;display:block;touch-action:none"
                role="img"
                aria-label="Globe"
                on:pointerdown=move |e: web_sys::PointerEvent| {
                    let mut m = lock(&down);
                    let from = m.cam;
                    m.drag = Some(Drag { x: f64::from(e.client_x()), y: f64::from(e.client_y()), from });
                    if let Some(el) = canvas.get_untracked() {
                        let _ = el.set_pointer_capture(e.pointer_id());
                    }
                }
                on:pointermove=move |e: web_sys::PointerEvent| {
                    let mut m = lock(&moved);
                    if let Some(d) = m.drag {
                        m.cam.lon0 = d.from.lon0 - (f64::from(e.client_x()) - d.x) * DRAG_TURN;
                        let tilt = d.from.tilt + (f64::from(e.client_y()) - d.y) * DRAG_TILT;
                        m.cam.tilt = tilt.clamp(TILT_RANGE.0, TILT_RANGE.1);
                    }
                }
                on:pointerup={
                    let up = up.clone();
                    move |_| lock(&up).drag = None
                }
                on:pointercancel=move |_| lock(&up).drag = None
            ></canvas>
        </div>
    }
}
