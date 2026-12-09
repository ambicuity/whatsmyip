// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Drawing passes of the globe, in the order and with the colours of `globe.js`.

use shared::globe::{Atlas, Camera, D, Dot, Projected, Ring, vec3};
use std::f64::consts::{PI, TAU};
use web_sys::{CanvasRenderingContext2d, Path2d};

/// Everything one frame needs.
pub struct Frame<'a> {
    pub ctx: &'a CanvasRenderingContext2d,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub dark: bool,
    /// `r,g,b` of the accent cyan for the current theme.
    pub cyan: &'static str,
    /// Seconds since the page started.
    pub t: f64,
    pub cam: Camera,
    /// Light glass skin: pale sphere, slate graticule and dots, no city glints.
    pub glass: bool,
}

impl Frame<'_> {
    fn at(&self, p: [f64; 3]) -> Projected {
        self.cam.project(p, self.cx, self.cy, self.r)
    }

    fn rgba(&self, a: f64) -> String {
        format!("rgba({},{a})", self.cyan)
    }
}

fn circle(ctx: &CanvasRenderingContext2d, x: f64, y: f64, r: f64) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, r.max(0.0), 0.0, TAU);
}

fn fill_circle(ctx: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, style: &str) {
    ctx.set_fill_style_str(style);
    circle(ctx, x, y, r);
    ctx.fill();
}

/// Fills a circle with a radial gradient from (x0,y0,r0) to (x1,y1,r1).
fn radial_circle(
    ctx: &CanvasRenderingContext2d,
    from: (f64, f64, f64),
    to: (f64, f64, f64),
    stops: &[(f32, String)],
    shape: (f64, f64, f64),
) {
    let Ok(g) =
        ctx.create_radial_gradient(from.0, from.1, from.2.max(0.0), to.0, to.1, to.2.max(0.0))
    else {
        return;
    };
    for (at, colour) in stops {
        let _ = g.add_color_stop(*at, colour);
    }
    ctx.set_fill_style_canvas_gradient(&g);
    circle(ctx, shape.0, shape.1, shape.2);
    ctx.fill();
}

/// A glowing point: cyan halo of radius `halo` and a solid core.
fn spark(f: &Frame, x: f64, y: f64, halo: f64, halo_a: f64, core: f64, core_style: &str) {
    let stops = [(0.0, f.rgba(halo_a)), (1.0, f.rgba(0.0))];
    radial_circle(f.ctx, (x, y, 0.0), (x, y, halo), &stops, (x, y, halo));
    fill_circle(f.ctx, x, y, core, core_style);
}

/// Outer glow behind the globe.
pub fn glow(f: &Frame) {
    let (inner, mid) = if f.dark { (0.42, 0.12) } else { (0.5, 0.16) };
    let stops = [(0.0, f.rgba(inner)), (0.3, f.rgba(mid)), (1.0, f.rgba(0.0))];
    radial_circle(
        f.ctx,
        (f.cx, f.cy, f.r * 0.8),
        (f.cx, f.cy, f.r * 1.5),
        &stops,
        (f.cx, f.cy, f.r * 1.5),
    );
}

/// The sphere, its inner rim light and its outline.
pub fn sphere(f: &Frame) {
    let body: [(f32, &str); 3] = if f.glass {
        [
            (0.0, "rgba(255,255,255,.97)"),
            (0.6, "rgba(236,246,250,.93)"),
            (1.0, "rgba(200,228,238,.9)"),
        ]
    } else if f.dark {
        [(0.0, "#1d5068"), (0.5, "#0d2b3d"), (1.0, "#05131d")]
    } else {
        [(0.0, "#2f6a82"), (0.55, "#173f53"), (1.0, "#0b2232")]
    };
    let body: Vec<(f32, String)> = body.iter().map(|(a, c)| (*a, (*c).to_string())).collect();
    let light = (f.cx - f.r * 0.3, f.cy - f.r * 0.38, f.r * 0.05);
    radial_circle(
        f.ctx,
        light,
        (f.cx, f.cy, f.r * 1.02),
        &body,
        (f.cx, f.cy, f.r),
    );
    let rim = [
        (0.0, f.rgba(0.0)),
        (1.0, f.rgba(if f.dark { 0.38 } else { 0.45 })),
    ];
    radial_circle(
        f.ctx,
        (f.cx, f.cy, f.r * 0.72),
        (f.cx, f.cy, f.r),
        &rim,
        (f.cx, f.cy, f.r),
    );
    f.ctx.set_stroke_style_str(&f.rgba(0.7));
    f.ctx.set_line_width(1.2);
    circle(f.ctx, f.cx, f.cy, f.r);
    f.ctx.stroke();
}

/// Back or front half of each orbit ring, with its satellite on the matching side.
pub fn rings(f: &Frame, rings: &[Ring], back: bool) {
    let ctx = f.ctx;
    for ring in rings {
        ctx.save();
        let _ = ctx.translate(f.cx, f.cy);
        let _ = ctx.rotate(ring.rot);
        ctx.begin_path();
        let (start, end) = if back { (PI, TAU) } else { (0.0, PI) };
        let _ = ctx.ellipse(0.0, 0.0, ring.rx * f.r, ring.ry * f.r, 0.0, start, end);
        let style = match (ring.gray, f.dark) {
            (true, true) => format!("rgba(150,180,200,{})", ring.alpha * 0.8),
            (true, false) => format!("rgba(80,110,135,{})", ring.alpha),
            (false, _) => f.rgba(ring.alpha),
        };
        ctx.set_stroke_style_str(&style);
        ctx.set_line_width(1.2);
        ctx.stroke();
        if let Some(speed) = ring.sat {
            let th = f.t * speed * 2.0;
            if (!back) == (th.sin() > 0.0) {
                let (x, y) = (th.cos() * ring.rx * f.r, th.sin() * ring.ry * f.r);
                spark(
                    f,
                    x,
                    y,
                    9.0,
                    0.6,
                    2.6,
                    if f.dark { "#E0FAFF" } else { "#4F8FB8" },
                );
            }
        }
        ctx.restore();
    }
}

/// Strokes `points` as connected runs of the visible ones.
fn polyline(
    f: &Frame,
    points: impl Iterator<Item = [f64; 3]>,
    visible: impl Fn(&Projected) -> bool,
) {
    let mut on = false;
    for p in points {
        let q = f.at(p);
        if visible(&q) {
            if on {
                f.ctx.line_to(q.x, q.y)
            } else {
                f.ctx.move_to(q.x, q.y)
            }
            on = true;
        } else {
            on = false;
        }
    }
}

/// Meridians every 20° and parallels every 20° from 60°S to 60°N.
pub fn graticule(f: &Frame) {
    if f.glass {
        f.ctx.set_stroke_style_str("rgba(90,140,165,.13)");
    } else {
        f.ctx.set_stroke_style_str(&f.rgba(0.14));
    }
    f.ctx.set_line_width(0.8);
    f.ctx.begin_path();
    for lo in (-180..180).step_by(20) {
        let pts = (-80..=80)
            .step_by(4)
            .map(|la| vec3(f64::from(la), f64::from(lo)));
        polyline(f, pts, |q| q.z > 0.0);
    }
    for la in (-60..=60).step_by(20) {
        let pts = (-180..=180)
            .step_by(4)
            .map(|lo| vec3(f64::from(la), f64::from(lo)));
        polyline(f, pts, |q| q.z > 0.0);
    }
    f.ctx.stroke();
}

/// Land dots in five depth bands, plus the city glow in the dot-matrix layer.
pub fn dots(f: &Frame, dots: &[Dot], satellite: bool) {
    let (ct, st, l0) = (f.cam.tilt.cos(), f.cam.tilt.sin(), f.cam.lon0 * D);
    let (Ok(halo), Ok(core)) = (Path2d::new(), Path2d::new()) else {
        return;
    };
    let bands: Vec<Path2d> = (0..5).filter_map(|_| Path2d::new().ok()).collect();
    let size = f.r / if satellite { 120.0 } else { 200.0 };
    for d in dots {
        let l = d.ln - l0;
        let (x, y, z) = (d.cl * l.sin(), d.sl, d.cl * l.cos());
        let depth = y * st + z * ct;
        if depth < 0.04 {
            continue;
        }
        let (px, py) = (f.cx + f.r * x, f.cy - f.r * (y * ct - z * st));
        let s = size * (0.5 + 0.5 * depth);
        if let Some(band) = bands.get(((depth * 5.0) as usize).min(4)) {
            band.rect(px - s / 2.0, py - s / 2.0, s, s);
        }
        if d.city && !satellite && !f.glass {
            halo.move_to(px + 2.4, py);
            let _ = halo.arc(px, py, 2.4, 0.0, TAU);
            core.move_to(px + 0.9, py);
            let _ = core.arc(px, py, 0.9, 0.0, TAU);
        }
    }
    let col = if f.glass {
        "100,116,139"
    } else if satellite {
        "80,190,215"
    } else if f.dark {
        "110,222,248"
    } else {
        "160,230,245"
    };
    for (b, band) in bands.iter().enumerate() {
        let a = if f.glass {
            0.14 + b as f64 * 0.11
        } else if satellite {
            0.25 + b as f64 * 0.12
        } else {
            0.2 + b as f64 * 0.17
        };
        f.ctx.set_fill_style_str(&format!("rgba({col},{a})"));
        f.ctx.fill_with_path_2d(band);
    }
    f.ctx.set_fill_style_str("rgba(200,245,255,.16)");
    f.ctx.fill_with_path_2d(&halo);
    f.ctx.set_fill_style_str("rgba(240,253,255,.85)");
    f.ctx.fill_with_path_2d(&core);
}

/// The atlas variant's mesh, nodes and particles.
pub fn atlas(f: &Frame, atlas: &Atlas) {
    let m: Vec<Projected> = atlas.mesh.iter().map(|p| f.at(*p)).collect();
    f.ctx.set_stroke_style_str(&f.rgba(0.55));
    f.ctx.set_line_width(1.0);
    f.ctx.begin_path();
    for &(i, j) in &atlas.edges {
        if let (Some(a), Some(b)) = (m.get(i), m.get(j))
            && a.z > -0.1
            && b.z > -0.1
        {
            f.ctx.move_to(a.x, a.y);
            f.ctx.line_to(b.x, b.y);
        }
    }
    f.ctx.stroke();
    for q in m.iter().filter(|q| q.z > 0.0) {
        spark(f, q.x, q.y, 9.0, 0.7, 2.6, "#E6FBFF");
    }
    for p in &atlas.parts {
        let q = f.at(*p);
        if q.z < 0.0 && q.ox * q.ox + q.oy * q.oy < 1.0 {
            continue;
        }
        fill_circle(f.ctx, q.x, q.y, 1.6, &f.rgba(0.35 + 0.4 * q.z.max(0.0)));
    }
}

/// Route arcs with their end markers and, with ping on, a travelling pulse.
pub fn arcs(f: &Frame, arcs: &[Vec<[f64; 3]>], ping: bool) {
    let visible = |q: &Projected| q.z > 0.0 || q.ox * q.ox + q.oy * q.oy > 1.0;
    for (k, pts) in arcs.iter().enumerate() {
        for (width, a) in [(4.0, 0.12), (1.3, 0.85)] {
            f.ctx.set_stroke_style_str(&f.rgba(a));
            f.ctx.set_line_width(width);
            f.ctx.begin_path();
            polyline(f, pts.iter().copied(), visible);
            f.ctx.stroke();
        }
        let Some(end) = pts.last().map(|p| f.at(*p)) else {
            continue;
        };
        if end.z > 0.0 {
            fill_circle(f.ctx, end.x, end.y, 5.0, &f.rgba(0.3));
            fill_circle(
                f.ctx,
                end.x,
                end.y,
                2.2,
                if f.dark { "#C9F6FF" } else { "#E6FBFF" },
            );
        }
        if ping && pts.len() > 1 {
            let u = (f.t * 0.35 + k as f64 * 0.23).rem_euclid(1.0);
            let q = f.at(pts[((u * (pts.len() - 1) as f64) as usize).min(pts.len() - 1)]);
            if visible(&q) {
                let stops = [
                    (0.0, "rgba(255,255,255,.95)".to_string()),
                    (0.3, f.rgba(0.6)),
                    (1.0, f.rgba(0.0)),
                ];
                radial_circle(
                    f.ctx,
                    (q.x, q.y, 0.0),
                    (q.x, q.y, 8.0),
                    &stops,
                    (q.x, q.y, 8.0),
                );
            }
        }
    }
}

/// The visitor's location: glow, rings (pulsing with ping on) and a white centre.
pub fn beacon(f: &Frame, origin: (f64, f64), ping: bool) {
    let b = f.at(vec3(origin.0, origin.1));
    if b.z <= 0.0 {
        return;
    }
    let stops = [(0.0, f.rgba(0.55)), (1.0, f.rgba(0.0))];
    radial_circle(
        f.ctx,
        (b.x, b.y, 0.0),
        (b.x, b.y, f.r * 0.14),
        &stops,
        (b.x, b.y, f.r * 0.14),
    );
    f.ctx.set_line_width(1.2);
    if ping {
        for k in 0..3 {
            let phase = (f.t / 1.8 + f64::from(k) / 3.0).rem_euclid(1.0);
            f.ctx.set_stroke_style_str(&f.rgba((1.0 - phase) * 0.9));
            circle(f.ctx, b.x, b.y, 5.0 + phase * f.r * 0.13);
            f.ctx.stroke();
        }
    } else {
        for (radius, a) in [(9.0, 0.7), (15.0, 0.4), (22.0, 0.2)] {
            f.ctx.set_stroke_style_str(&f.rgba(a));
            circle(f.ctx, b.x, b.y, radius);
            f.ctx.stroke();
        }
    }
    fill_circle(f.ctx, b.x, b.y, 3.8, "#fff");
}

/// Dashed ring outside the hero and stage globes.
pub fn dashed_outer(f: &Frame) {
    let dash = js_sys::Array::of2(&5.0.into(), &6.0.into());
    let _ = f.ctx.set_line_dash(&dash);
    f.ctx.set_stroke_style_str(if f.dark {
        "rgba(148,180,200,.4)"
    } else {
        "rgba(100,130,155,.45)"
    });
    f.ctx.set_line_width(1.1);
    circle(f.ctx, f.cx, f.cy, f.r * 1.15);
    f.ctx.stroke();
    let _ = f.ctx.set_line_dash(&js_sys::Array::new());
}
