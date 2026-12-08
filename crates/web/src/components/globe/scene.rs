// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The globe's animation loop: sizes the canvas, turns the camera and draws each frame.

use super::paint::{self, Frame};
use leptos::prelude::*;
use shared::globe::{Atlas, Camera, Dot, Variant, arc, land_dots, seeded};
use shared::land::LandMask;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

static LAND_MASK: &[u8] = include_bytes!("../../../assets/land-110m.mask");
/// Points per route arc.
const ARC_STEPS: usize = 60;
/// Seed of the decorative city glow (globe.js used `Math.random`).
const GLOW_SEED: u64 = 11;
/// Largest device-pixel ratio drawn, as in the design.
const MAX_DPR: f64 = 2.0;

thread_local! {
    static DOTS: OnceCell<Rc<Vec<Dot>>> = const { OnceCell::new() };
}

/// Land dots, built once per page from the shipped mask.
fn land() -> Rc<Vec<Dot>> {
    DOTS.with(|cell| {
        cell.get_or_init(|| match LandMask::decode(LAND_MASK) {
            Ok(mask) => Rc::new(land_dots(&mask, &mut seeded(GLOW_SEED))),
            Err(_) => {
                web_sys::console::warn_1(&"whatsmyip: land mask unreadable".into());
                Rc::new(Vec::new())
            }
        })
        .clone()
    })
}

/// What the page controls.
#[derive(Clone, Copy)]
pub struct Props {
    pub variant: Variant,
    pub rotate: Signal<bool>,
    pub satellite: Signal<bool>,
    pub ping: Signal<bool>,
    pub arcs: Signal<bool>,
    pub origin: Signal<Option<(f64, f64)>>,
    pub targets: Signal<Vec<(f64, f64)>>,
}

/// Where a drag started.
#[derive(Clone, Copy)]
pub struct Drag {
    pub x: f64,
    pub y: f64,
    pub from: Camera,
}

/// Camera and drag, shared by the pointer handlers and the loop.
pub struct Motion {
    pub cam: Camera,
    pub drag: Option<Drag>,
    last: f64,
}

impl Default for Motion {
    fn default() -> Self {
        Motion {
            cam: Camera {
                lon0: -96.0,
                tilt: 0.4,
            },
            drag: None,
            last: 0.0,
        }
    }
}

pub fn lock(motion: &Mutex<Motion>) -> std::sync::MutexGuard<'_, Motion> {
    motion
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn html_attr(name: &str) -> Option<String> {
    web_sys::window()?
        .document()?
        .document_element()?
        .get_attribute(name)
}

/// Degrees per second, from Settings › Appearance (reduce motion wins).
fn spin_speed() -> f64 {
    if html_attr("data-reduce-motion").is_some() {
        return 1.5;
    }
    match html_attr("data-globe-speed").as_deref() {
        Some("Slow") => 2.0,
        Some("Fast") => 10.0,
        _ => 5.0,
    }
}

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

/// Advances the camera by the time since the last frame; returns it.
fn turn(motion: &Mutex<Motion>, rotate: bool, t: f64) -> Camera {
    let mut m = lock(motion);
    let dt = if m.last > 0.0 {
        (t - m.last).min(0.05)
    } else {
        0.0
    };
    m.last = t;
    if rotate && m.drag.is_none() {
        m.cam.lon0 -= dt * spin_speed();
    }
    m.cam
}

struct Scene {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    props: Props,
    motion: Arc<Mutex<Motion>>,
    dots: Rc<Vec<Dot>>,
    atlas: Option<Atlas>,
}

impl Scene {
    fn draw(&self, t: f64) {
        let Some((w, h)) = fit(&self.canvas, &self.ctx) else {
            return;
        };
        let p = self.props;
        let cam = turn(&self.motion, p.rotate.get_untracked(), t);
        let (cx, cy, r) = p.variant.layout(w, h);
        let dark = html_attr("data-theme").as_deref() != Some("light");
        let cyan = if dark { "0,210,255" } else { "0,180,216" };
        let f = Frame {
            ctx: &self.ctx,
            cx,
            cy,
            r,
            dark,
            cyan,
            t,
            cam,
        };
        self.ctx.clear_rect(0.0, 0.0, w, h);
        let rings = p.variant.rings();
        paint::glow(&f);
        paint::rings(&f, rings, true);
        paint::sphere(&f);
        paint::graticule(&f);
        paint::dots(&f, &self.dots, p.satellite.get_untracked());
        if let Some(atlas) = &self.atlas {
            paint::atlas(&f, atlas);
        }
        let origin = p.origin.get_untracked();
        if let (Some(o), true) = (origin, p.arcs.get_untracked()) {
            let routes: Vec<_> = p
                .targets
                .with_untracked(|ts| ts.iter().map(|b| arc(o, *b, ARC_STEPS)).collect());
            paint::arcs(&f, &routes, p.ping.get_untracked());
        }
        if let Some(o) = origin {
            paint::beacon(&f, o, p.ping.get_untracked());
        }
        paint::rings(&f, rings, false);
        if p.variant.dashed_outer() {
            paint::dashed_outer(&f);
        }
    }
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

fn request(cell: &FrameCallback) {
    if let (Some(win), Some(cb)) = (web_sys::window(), cell.borrow().as_ref()) {
        let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
    }
}

/// Starts drawing on `canvas` until `alive` turns false.
pub fn start(
    canvas: HtmlCanvasElement,
    props: Props,
    motion: Arc<Mutex<Motion>>,
    alive: Arc<AtomicBool>,
) {
    let Some(ctx) = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
    else {
        return;
    };
    let atlas = (props.variant == Variant::Atlas).then(Atlas::new);
    let scene = Scene {
        canvas,
        ctx,
        props,
        motion,
        dots: land(),
        atlas,
    };
    let cell: FrameCallback = Rc::new(RefCell::new(None));
    let next = cell.clone();
    *cell.borrow_mut() = Some(Closure::new(move |ms: f64| {
        if !alive.load(Ordering::Relaxed) {
            // Dropping the callback ends the loop and frees the scene.
            let _ = next.borrow_mut().take();
            return;
        }
        scene.draw(ms / 1000.0);
        request(&next);
    }));
    request(&cell);
}
