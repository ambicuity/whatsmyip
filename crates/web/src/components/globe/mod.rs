// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The design's globe (`ip-globe` in `globe.js`), drawn in Rust on a canvas. The beacon
//! is the visitor's location; arcs go only to places a tool actually measured.

mod paint;
mod scene;

use crate::components::canvas_loop::{CANVAS_STYLE, HOST_STYLE, run_on};
use leptos::prelude::*;
pub(crate) use scene::land_mask;
use scene::{Drag, Motion, Props, lock};
pub use shared::globe::Variant as GlobeVariant;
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
    /// The light `glass` skin of the design's Speed Test globe.
    #[prop(optional)]
    glass: bool,
) -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let motion = Arc::new(Mutex::new(Motion::default()));
    let props = Props {
        variant,
        rotate,
        satellite,
        ping,
        arcs,
        origin,
        targets,
        glass,
    };
    let loop_motion = motion.clone();
    run_on(canvas, move || scene::draw_fn(props, loop_motion.clone()));
    let (down, moved, up) = (motion.clone(), motion.clone(), motion);
    view! {
        <div class="globe" style=HOST_STYLE>
            <canvas
                node_ref=canvas
                class="globe-canvas"
                style=format!("{CANVAS_STYLE};touch-action:none")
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
