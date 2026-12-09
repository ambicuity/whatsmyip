// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.4 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The globe's animation loop: sizes the canvas, turns the camera and draws each frame.

use super::paint::{self, Frame};
use crate::components::canvas_loop::Draw;
use leptos::prelude::*;
use shared::globe::{Atlas, Camera, Dot, Variant, arc, land_dots, seeded};
use shared::land::LandMask;
use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use web_sys::CanvasRenderingContext2d;

static LAND_MASK: &[u8] = include_bytes!("../../../assets/land-110m.mask");
/// Points per route arc.
const ARC_STEPS: usize = 60;
/// Seed of the decorative city glow, so every visit draws the same lights.
const GLOW_SEED: u64 = 11;
thread_local! {
    static MASK: OnceCell<Option<Rc<LandMask>>> = const { OnceCell::new() };
    static DOTS: OnceCell<Rc<Vec<Dot>>> = const { OnceCell::new() };
}

/// The shipped land mask, decoded once per page; `None` if it is unreadable.
pub fn land_mask() -> Option<Rc<LandMask>> {
    MASK.with(|cell| {
        cell.get_or_init(|| match LandMask::decode(LAND_MASK) {
            Ok(mask) => Some(Rc::new(mask)),
            Err(_) => {
                web_sys::console::warn_1(&"whatsmyip: land mask unreadable".into());
                None
            }
        })
        .clone()
    })
}

/// Land dots, built once per page from the shipped mask.
fn land() -> Rc<Vec<Dot>> {
    DOTS.with(|cell| {
        cell.get_or_init(|| match land_mask() {
            Some(mask) => Rc::new(land_dots(&mask, &mut seeded(GLOW_SEED))),
            None => Rc::new(Vec::new()),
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
    /// The design's light `glass` skin (Speed Test panel).
    pub glass: bool,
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

/// Degrees per second: stopped when motion is reduced (UI-UX), else Settings › Appearance.
fn speed_for(reduced: bool, setting: Option<&str>) -> f64 {
    if reduced {
        return 0.0;
    }
    match setting {
        Some("Slow") => 2.0,
        Some("Fast") => 10.0,
        _ => 5.0,
    }
}

/// The in-app setting or the system's `prefers-reduced-motion`.
fn motion_reduced() -> bool {
    let system = web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|m| m.matches());
    system || html_attr("data-reduce-motion").is_some()
}

fn spin_speed() -> f64 {
    speed_for(motion_reduced(), html_attr("data-globe-speed").as_deref())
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
    props: Props,
    motion: Arc<Mutex<Motion>>,
    dots: Rc<Vec<Dot>>,
    atlas: Option<Atlas>,
}

impl Scene {
    fn draw(&self, ctx: &CanvasRenderingContext2d, w: f64, h: f64, t: f64) {
        let p = self.props;
        let cam = turn(&self.motion, p.rotate.get_untracked(), t);
        let (cx, cy, r) = p.variant.layout(w, h);
        let dark = html_attr("data-theme").as_deref() != Some("light");
        let cyan = if dark { "0,210,255" } else { "0,180,216" };
        let f = Frame {
            ctx,
            cx,
            cy,
            r,
            dark,
            cyan,
            t,
            cam,
            glass: p.glass,
        };
        ctx.clear_rect(0.0, 0.0, w, h);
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

/// The per-frame draw function for one globe.
pub fn draw_fn(props: Props, motion: Arc<Mutex<Motion>>) -> Draw {
    let atlas = (props.variant == Variant::Atlas).then(Atlas::new);
    let scene = Scene {
        props,
        motion,
        dots: land(),
        atlas,
    };
    Box::new(move |ctx, w, h, t| scene.draw(ctx, w, h, t))
}

#[cfg(test)]
mod tests {
    use super::speed_for;

    #[test]
    fn reduced_motion_stops_rotation() {
        assert_eq!(speed_for(true, Some("Fast")), 0.0);
        assert_eq!(speed_for(true, None), 0.0);
    }

    #[test]
    fn speed_follows_setting() {
        assert_eq!(speed_for(false, Some("Slow")), 2.0);
        assert_eq!(speed_for(false, Some("Fast")), 10.0);
        assert_eq!(speed_for(false, None), 5.0);
    }
}
