// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Flat dotted world map with an optional measured route (`ip-flatmap`).

use super::{cyan, is_dark};
use crate::components::canvas_loop::{AnimatedCanvas, Draw};
use crate::components::globe::land_mask;
use leptos::prelude::*;
use std::cell::RefCell;
use std::f64::consts::TAU;
use web_sys::{CanvasRenderingContext2d, Path2d};

/// Latitudes shown, top and bottom, and the dot pitch in pixels.
const LAT_TOP: f64 = 78.0;
const LAT_BOTTOM: f64 = -56.0;
const PITCH: f64 = 2.6;

/// Map box inside the canvas: origin and size.
#[derive(Clone, Copy, PartialEq)]
struct MapBox {
    ox: f64,
    oy: f64,
    mw: f64,
    mh: f64,
}

impl MapBox {
    fn fit(w: f64, h: f64) -> MapBox {
        let ratio = 360.0 / (LAT_TOP - LAT_BOTTOM);
        let mw = w.min(h * ratio);
        let mh = mw / ratio;
        MapBox {
            ox: (w - mw) / 2.0,
            oy: (h - mh) / 2.0,
            mw,
            mh,
        }
    }

    fn point(&self, lat: f64, lon: f64) -> (f64, f64) {
        let x = self.ox + (lon + 180.0) / 360.0 * self.mw;
        (
            x,
            self.oy + (LAT_TOP - lat) / (LAT_TOP - LAT_BOTTOM) * self.mh,
        )
    }
}

fn land_path(b: MapBox) -> Option<Path2d> {
    let mask = land_mask()?;
    let path = Path2d::new().ok()?;
    let mut y = 0.0;
    while y < b.mh {
        let mut x = 0.0;
        while x < b.mw {
            let lon = x / b.mw * 360.0 - 180.0;
            let lat = LAT_TOP - y / b.mh * (LAT_TOP - LAT_BOTTOM);
            if mask.is_land(lat, lon) {
                path.rect(b.ox + x, b.oy + y, 1.6, 1.6);
            }
            x += PITCH;
        }
        y += PITCH;
    }
    Some(path)
}

type Curve = [(f64, f64); 3];

fn draw_route(
    ctx: &CanvasRenderingContext2d,
    points: &[(f64, f64)],
    cyan: &str,
    dark: bool,
    t: f64,
) {
    let curves: Vec<Curve> = points
        .windows(2)
        .map(|p| {
            let (a, b) = (p[0], p[1]);
            let lift = ((b.0 - a.0).abs() * 0.22).max(6.0);
            [a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 - lift), b]
        })
        .collect();
    for [a, c, b] in &curves {
        let g = ctx.create_linear_gradient(a.0, 0.0, b.0, 0.0);
        let _ = g.add_color_stop(0.0, &format!("rgba({cyan},.95)"));
        let _ = g.add_color_stop(1.0, "rgba(59,130,246,.95)");
        ctx.set_stroke_style_canvas_gradient(&g);
        ctx.set_line_width(1.5);
        ctx.begin_path();
        ctx.move_to(a.0, a.1);
        ctx.quadratic_curve_to(c.0, c.1, b.0, b.1);
        ctx.stroke();
    }
    if let Some(n) = std::num::NonZeroUsize::new(curves.len()) {
        let u = (t * 0.25).rem_euclid(1.0) * n.get() as f64;
        let i = (u.floor() as usize).min(n.get() - 1);
        let (lt, [a, c, b]) = (u - i as f64, curves[i]);
        let q = |p0: f64, p1: f64, p2: f64| {
            (1.0 - lt).powi(2) * p0 + 2.0 * (1.0 - lt) * lt * p1 + lt * lt * p2
        };
        let (qx, qy) = (q(a.0, c.0, b.0), q(a.1, c.1, b.1));
        let g = ctx.create_radial_gradient(qx, qy, 0.0, qx, qy, 6.0);
        if let Ok(g) = g {
            let _ = g.add_color_stop(0.0, "rgba(255,255,255,.95)");
            let _ = g.add_color_stop(1.0, &format!("rgba({cyan},0)"));
            ctx.set_fill_style_canvas_gradient(&g);
            ctx.begin_path();
            let _ = ctx.arc(qx, qy, 6.0, 0.0, TAU);
            ctx.fill();
        }
    }
    let last = points.len().saturating_sub(1);
    for (i, p) in points.iter().enumerate() {
        let fill = if i == 0 {
            "#14C8B8"
        } else if i == last {
            "#2563EB"
        } else {
            "#3B82F6"
        };
        ctx.set_fill_style_str(fill);
        ctx.set_stroke_style_str(if dark { "#0A0A0A" } else { "#fff" });
        ctx.set_line_width(1.5);
        ctx.begin_path();
        let _ = ctx.arc(p.0, p.1, if i == 0 { 4.0 } else { 3.2 }, 0.0, TAU);
        ctx.fill();
        ctx.stroke();
    }
}

#[component]
pub fn FlatMap(
    /// Measured hops as (lat, lon), first to last; empty draws only the map.
    #[prop(into)]
    route: Signal<Vec<(f64, f64)>>,
) -> impl IntoView {
    let make = move || -> Draw {
        let cache: RefCell<Option<(MapBox, Path2d)>> = RefCell::new(None);
        Box::new(move |ctx, w, h, t| {
            let (b, dark) = (MapBox::fit(w, h), is_dark());
            ctx.clear_rect(0.0, 0.0, w, h);
            if cache.borrow().as_ref().is_none_or(|(old, _)| *old != b) {
                *cache.borrow_mut() = land_path(b).map(|p| (b, p));
            }
            if let Some((_, land)) = cache.borrow().as_ref() {
                ctx.set_fill_style_str(if dark {
                    "rgba(148,163,184,.32)"
                } else {
                    "rgba(100,116,139,.36)"
                });
                ctx.fill_with_path_2d(land);
            }
            let points: Vec<(f64, f64)> =
                route.with_untracked(|r| r.iter().map(|&(la, lo)| b.point(la, lo)).collect());
            if !points.is_empty() {
                draw_route(ctx, &points, cyan(dark), dark, t);
            }
        })
    };
    view! { <AnimatedCanvas label="World map" make=Box::new(make) /> }
}
