// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Globe geometry ported from the design's `globe.js`: unit vectors, great-circle arcs,
//! the camera projection, land dots and the decorative ring tables. Drawing is in `web`.

use crate::land::LandMask;
use std::f64::consts::PI;

/// Degrees to radians.
pub const D: f64 = PI / 180.0;
/// Latitude band and spacing of the land dots, as in the design.
const DOT_LAT: (f64, f64) = (-58.0, 82.0);
const DOT_STEP: f64 = 1.15;

/// Unit vector for a latitude/longitude in degrees (y up, z towards lon 0).
pub fn vec3(lat: f64, lon: f64) -> [f64; 3] {
    let (la, lo) = (lat * D, lon * D);
    [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()]
}

/// Great-circle arc from `a` to `b` (lat, lon) lifted off the surface, `steps + 1` points.
pub fn arc(a: (f64, f64), b: (f64, f64), steps: usize) -> Vec<[f64; 3]> {
    let (va, vb) = (vec3(a.0, a.1), vec3(b.0, b.1));
    let dot = (va[0] * vb[0] + va[1] * vb[1] + va[2] * vb[2]).clamp(-1.0, 1.0);
    let w = dot.acos();
    let lift = 0.06 + 0.22 * (w / PI);
    let steps = steps.max(1);
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let (ka, kb) = if w.sin().abs() < 1e-9 {
                (1.0 - t, t)
            } else {
                (((1.0 - t) * w).sin() / w.sin(), (t * w).sin() / w.sin())
            };
            let r = 1.0 + lift * (PI * t).sin();
            [0, 1, 2].map(|k| (ka * va[k] + kb * vb[k]) * r)
        })
        .collect()
}

/// View direction: `lon0` turns the globe (degrees), `tilt` leans it (radians).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub lon0: f64,
    pub tilt: f64,
}

/// A projected point: screen `x`/`y`, depth `z` (> 0 faces the viewer), and the
/// unscaled `ox`/`oy` used to tell whether a point behind the globe is still visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub ox: f64,
    pub oy: f64,
}

impl Camera {
    pub fn project(&self, p: [f64; 3], cx: f64, cy: f64, r: f64) -> Projected {
        let (c0, s0) = ((self.lon0 * D).cos(), (self.lon0 * D).sin());
        let (ct, st) = (self.tilt.cos(), self.tilt.sin());
        let x = p[0] * c0 - p[2] * s0;
        let z = p[2] * c0 + p[0] * s0;
        let y = p[1];
        let oy = y * ct - z * st;
        Projected {
            x: cx + r * x,
            y: cy - r * oy,
            z: y * st + z * ct,
            ox: x,
            oy,
        }
    }
}

/// One land dot: sin/cos of latitude, longitude in radians, and whether it glows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    pub sl: f64,
    pub cl: f64,
    pub ln: f64,
    pub city: bool,
}

/// Share of dots that glow in the design's busier regions (decoration only).
fn glow_chance(la: f64, lo: f64) -> f64 {
    if la > 25.0 && la < 49.0 && lo > -124.0 && lo < -68.0 {
        0.2
    } else if la > 36.0 && la < 60.0 && lo > -10.0 && lo < 30.0 {
        0.14
    } else if (la > 20.0 && la < 40.0 && lo > 100.0 && lo < 142.0)
        || (la > -35.0 && la < -5.0 && lo > -60.0 && lo < -35.0)
    {
        0.1
    } else {
        0.03
    }
}

/// Dots on land every 1.15° between 58°S and 82°N, as the design draws them.
pub fn land_dots(mask: &LandMask, rnd: &mut impl FnMut() -> f64) -> Vec<Dot> {
    let mut dots = Vec::new();
    let mut la = DOT_LAT.0;
    while la <= DOT_LAT.1 {
        let n = (360.0 * (la * D).cos() / DOT_STEP).round().max(1.0) as usize;
        for i in 0..n {
            let lo = -180.0 + i as f64 * 360.0 / n as f64;
            if !mask.is_land(la, lo) {
                continue;
            }
            let city = rnd() < glow_chance(la, lo);
            dots.push(Dot {
                sl: (la * D).sin(),
                cl: (la * D).cos(),
                ln: lo * D,
                city,
            });
        }
        la += DOT_STEP;
    }
    dots
}

/// Park–Miller generator in (0, 1), the one `globe.js` seeds with 7.
pub fn seeded(seed: u64) -> impl FnMut() -> f64 {
    const M: u64 = 2_147_483_647;
    let mut state = seed % M;
    move || {
        state = state * 16_807 % M;
        state as f64 / M as f64
    }
}

/// A decorative orbit ring: radii and turn relative to R, colour, opacity, and the speed
/// of its satellite if it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub rx: f64,
    pub ry: f64,
    pub rot: f64,
    pub gray: bool,
    pub alpha: f64,
    pub sat: Option<f64>,
}

const fn ring(rx: f64, ry: f64, rot: f64, gray: bool, alpha: f64, sat: Option<f64>) -> Ring {
    Ring {
        rx,
        ry,
        rot,
        gray,
        alpha,
        sat,
    }
}

const HERO_RINGS: [Ring; 4] = [
    ring(1.52, 0.4, -0.02, true, 0.5, Some(0.12)),
    ring(1.17, 0.56, 0.06, false, 0.55, None),
    ring(1.24, 0.32, -0.95, false, 0.6, Some(-0.2)),
    ring(1.12, 0.27, 0.82, false, 0.45, Some(0.16)),
];
const PANEL_RINGS: [Ring; 3] = [
    ring(1.32, 0.4, 0.0, false, 0.45, None),
    ring(1.62, 0.5, 0.0, false, 0.32, Some(0.22)),
    ring(1.92, 0.6, 0.0, false, 0.22, None),
];
const ATLAS_RINGS: [Ring; 3] = [
    ring(1.38, 0.36, -0.22, false, 0.42, Some(0.2)),
    ring(1.6, 0.46, 0.14, false, 0.3, None),
    ring(1.22, 0.3, 0.95, false, 0.35, Some(-0.15)),
];

/// The design's globe placements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Hero,
    Panel,
    Atlas,
    Status,
    Stage,
}

impl Variant {
    /// Centre and radius for a `w`×`h` canvas.
    pub fn layout(self, w: f64, h: f64) -> (f64, f64, f64) {
        let (fy, rw, rh) = match self {
            Variant::Status => (0.5, 0.4, 0.42),
            Variant::Hero => (0.44, 0.21, 0.315),
            Variant::Stage => (0.5, 0.2, 0.37),
            Variant::Atlas => (0.5, 0.2, 0.38),
            Variant::Panel => (0.52, 0.17, 0.4),
        };
        (w / 2.0, h * fy, (w * rw).min(h * rh))
    }

    pub fn rings(self) -> &'static [Ring] {
        match self {
            Variant::Atlas => &ATLAS_RINGS,
            Variant::Panel => &PANEL_RINGS,
            Variant::Hero | Variant::Status | Variant::Stage => &HERO_RINGS,
        }
    }

    /// Hero and stage draw a dashed ring outside the globe.
    pub fn dashed_outer(self) -> bool {
        matches!(self, Variant::Hero | Variant::Stage)
    }
}

/// The atlas variant's decorative mesh and particles, generated as `globe.js` does.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    pub mesh: Vec<[f64; 3]>,
    pub edges: Vec<(usize, usize)>,
    pub parts: Vec<[f64; 3]>,
}

impl Atlas {
    pub fn new() -> Atlas {
        let mut rnd = seeded(7);
        let mesh: Vec<[f64; 3]> = (0..18)
            .map(|_| {
                let lat = -50.0 + rnd() * 120.0;
                vec3(lat, -180.0 + rnd() * 360.0)
            })
            .collect();
        let parts = (0..46)
            .map(|_| {
                let lat = -70.0 + rnd() * 140.0;
                let v = vec3(lat, -180.0 + rnd() * 360.0);
                let r = 1.2 + rnd() * 0.55;
                v.map(|c| c * r)
            })
            .collect();
        let edges = nearest_edges(&mesh);
        Atlas { mesh, edges, parts }
    }
}

impl Default for Atlas {
    fn default() -> Self {
        Atlas::new()
    }
}

/// Each mesh point joined to its two nearest neighbours.
fn nearest_edges(mesh: &[[f64; 3]]) -> Vec<(usize, usize)> {
    let dist = |a: &[f64; 3], b: &[f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>();
    let mut edges = Vec::new();
    for (i, a) in mesh.iter().enumerate() {
        let mut others: Vec<(usize, f64)> = mesh
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(j, b)| (j, dist(a, b)))
            .collect();
        others.sort_by(|p, q| p.1.total_cmp(&q.1));
        edges.extend(others.iter().take(2).map(|&(j, _)| (i, j)));
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn vec3_known_points() {
        let p = vec3(0.0, 0.0);
        assert!(close(p[0], 0.0) && close(p[1], 0.0) && close(p[2], 1.0));
        let n = vec3(90.0, 0.0);
        assert!(close(n[1], 1.0));
        let e = vec3(0.0, 90.0);
        assert!(close(e[0], 1.0));
    }

    #[test]
    fn arc_endpoints_and_lift() {
        let pts = arc((37.77, -122.42), (51.5, -0.12), 60);
        assert_eq!(pts.len(), 61);
        let (a, b) = (vec3(37.77, -122.42), vec3(51.5, -0.12));
        for i in 0..3 {
            assert!(close(pts[0][i], a[i]) && close(pts[60][i], b[i]));
        }
        let mid = pts[30];
        assert!((mid[0] * mid[0] + mid[1] * mid[1] + mid[2] * mid[2]).sqrt() > 1.05);
        // the same point twice is a flat, finite arc
        assert!(
            arc((10.0, 10.0), (10.0, 10.0), 4)
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
    }

    #[test]
    fn project_front_point_faces_viewer() {
        let cam = Camera {
            lon0: 0.0,
            tilt: 0.0,
        };
        let q = cam.project(vec3(0.0, 0.0), 100.0, 50.0, 40.0);
        assert!(close(q.x, 100.0) && close(q.y, 50.0) && close(q.z, 1.0));
        let back = cam.project(vec3(0.0, 180.0), 100.0, 50.0, 40.0);
        assert!(back.z < 0.0);
        // turning the camera by lon0 brings that longitude to the front
        let turned = Camera {
            lon0: 90.0,
            tilt: 0.0,
        }
        .project(vec3(0.0, 90.0), 0.0, 0.0, 1.0);
        assert!(close(turned.z, 1.0));
    }

    #[test]
    fn land_dots_only_on_land() {
        let mask = LandMask::from_cells(
            4,
            2,
            vec![false, true, true, false, false, false, false, false],
        );
        let dots = land_dots(&mask, &mut seeded(7));
        assert!(!dots.is_empty());
        for d in &dots {
            let lat = d.sl.asin() / D;
            let lon = d.ln / D;
            assert!(mask.is_land(lat, lon), "{lat},{lon}");
            assert!((-58.0..=82.0).contains(&lat));
        }
    }

    #[test]
    fn seeded_is_deterministic() {
        let (mut a, mut b) = (seeded(7), seeded(7));
        let xs: Vec<f64> = (0..5).map(|_| a()).collect();
        let ys: Vec<f64> = (0..5).map(|_| b()).collect();
        assert_eq!(xs, ys);
        assert!(xs.iter().all(|x| (0.0..1.0).contains(x)));
        // first value of Park–Miller with seed 7, as in globe.js
        assert!(close(xs[0], 117_649.0 / 2_147_483_647.0));
    }

    #[test]
    fn layout_and_rings_per_variant() {
        let (cx, cy, r) = Variant::Hero.layout(1000.0, 800.0);
        assert!(close(cx, 500.0) && close(cy, 352.0) && close(r, 210.0));
        assert_eq!(Variant::Hero.rings().len(), 4);
        assert_eq!(Variant::Panel.rings().len(), 3);
        assert!(Variant::Hero.dashed_outer() && !Variant::Panel.dashed_outer());
    }

    #[test]
    fn atlas_mesh_is_stable() {
        let a = Atlas::new();
        assert_eq!((a.mesh.len(), a.parts.len()), (18, 46));
        assert_eq!(a.edges.len(), 36);
        assert_eq!(Atlas::new().mesh, a.mesh);
    }
}
