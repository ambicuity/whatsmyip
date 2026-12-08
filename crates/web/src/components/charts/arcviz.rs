// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.1 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Route arcs from the visitor to measured edges (`ip-arcviz`).

use super::is_dark;
use crate::components::canvas_loop::{AnimatedCanvas, Draw};
use leptos::prelude::*;
use std::f64::consts::TAU;
use web_sys::CanvasRenderingContext2d;

/// Edge colours in the design's order.
const COLOURS: [&str; 4] = ["20,184,166", "56,189,248", "59,130,246", "245,158,11"];

fn dot(ctx: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, style: &str) {
    ctx.set_fill_style_str(style);
    ctx.begin_path();
    let _ = ctx.arc(x, y, r.max(0.0), 0.0, TAU);
    ctx.fill();
}

struct Layout {
    top: f64,
    bottom: f64,
    ox: f64,
    oy: f64,
    dx: f64,
}

fn edge(
    ctx: &CanvasRenderingContext2d,
    l: &Layout,
    i: usize,
    n: usize,
    e: &(String, f64),
    t: f64,
    dark: bool,
) {
    let col = COLOURS[i % COLOURS.len()];
    let ty = if n > 1 {
        l.top + (l.bottom - l.top) * i as f64 / (n - 1) as f64
    } else {
        l.oy
    };
    let cx = (l.ox + l.dx) / 2.0;
    let cy = (l.top - 6.0).max(l.oy.min(ty) - 18.0 - (ty - l.oy).abs() * 0.15);
    let at = |u: f64| {
        let k = 1.0 - u;
        (
            k * k * l.ox + 2.0 * k * u * cx + u * u * l.dx,
            k * k * l.oy + 2.0 * k * u * cy + u * u * ty,
        )
    };
    let g = ctx.create_linear_gradient(l.ox, 0.0, l.dx, 0.0);
    let _ = g.add_color_stop(0.0, &format!("rgba({col},.15)"));
    let _ = g.add_color_stop(1.0, &format!("rgba({col},.85)"));
    ctx.set_stroke_style_canvas_gradient(&g);
    ctx.set_line_width(1.4);
    ctx.begin_path();
    ctx.move_to(l.ox, l.oy);
    ctx.quadratic_curve_to(cx, cy, l.dx, ty);
    ctx.stroke();
    let speed = 0.55 * 38.0 / e.1.max(1.0);
    for k in 0..2 {
        let u = (t * speed + f64::from(k) * 0.5 + i as f64 * 0.17).rem_euclid(1.0);
        for j in 0..6 {
            let (px, py) = at((u - f64::from(j) * 0.018).max(0.0));
            dot(
                ctx,
                px,
                py,
                2.2 - f64::from(j) * 0.25,
                &format!("rgba({col},{})", 0.9 - f64::from(j) * 0.15),
            );
        }
    }
    dot(ctx, l.dx, ty, 6.5, &format!("rgba({col},.18)"));
    dot(ctx, l.dx, ty, 3.0, &format!("rgba({col},1)"));
    ctx.set_text_baseline("middle");
    ctx.set_font("600 10.5px Inter, system-ui, sans-serif");
    ctx.set_fill_style_str(if dark {
        "rgba(226,232,240,.95)"
    } else {
        "rgba(15,23,42,.95)"
    });
    let _ = ctx.fill_text(&e.0, l.dx + 11.0, ty);
    let width = ctx.measure_text(&e.0).map_or(0.0, |m| m.width());
    ctx.set_font("500 10px \"JetBrains Mono\", monospace");
    ctx.set_fill_style_str(&format!("rgba({col},1)"));
    let _ = ctx.fill_text(&format!("{}ms", e.1.round()), l.dx + 15.0 + width, ty);
}

fn origin(ctx: &CanvasRenderingContext2d, l: &Layout, label: &str, t: f64, dark: bool) {
    let pulse = 9.0 + 3.0 * (t * 3.0).sin();
    ctx.set_stroke_style_str(&format!("rgba(0,210,255,{})", 0.5 - 0.15 * (t * 3.0).sin()));
    ctx.set_line_width(1.0);
    ctx.begin_path();
    let _ = ctx.arc(l.ox, l.oy, pulse, 0.0, TAU);
    ctx.stroke();
    ctx.set_fill_style_str(if dark { "#0A0A0A" } else { "#fff" });
    ctx.set_stroke_style_str("rgba(0,210,255,1)");
    ctx.set_line_width(2.0);
    ctx.begin_path();
    let _ = ctx.arc(l.ox, l.oy, 5.0, 0.0, TAU);
    ctx.fill();
    ctx.stroke();
    ctx.set_font("600 10px Inter, system-ui, sans-serif");
    ctx.set_fill_style_str(if dark {
        "rgba(148,163,184,1)"
    } else {
        "rgba(100,116,139,1)"
    });
    ctx.set_text_align("center");
    let _ = ctx.fill_text(&you_label(label), l.ox + 2.0, l.oy + 17.0);
    ctx.set_text_align("left");
}

/// `YOU · US`, or just `YOU` when the place is unknown.
pub(crate) fn you_label(place: &str) -> String {
    if place.is_empty() {
        "YOU".to_string()
    } else {
        format!("YOU · {place}")
    }
}

#[component]
pub fn ArcViz(
    /// Measured edges: code and round-trip milliseconds.
    #[prop(into)]
    edges: Signal<Vec<(String, f64)>>,
    /// Short name of the visitor's place.
    #[prop(into)]
    origin_label: Signal<String>,
) -> impl IntoView {
    let make = move || -> Draw {
        Box::new(move |ctx, w, h, t| {
            let dark = is_dark();
            ctx.clear_rect(0.0, 0.0, w, h);
            ctx.set_fill_style_str(if dark {
                "rgba(148,163,184,.16)"
            } else {
                "rgba(100,116,139,.18)"
            });
            let mut x = 8.0;
            while x < w {
                let mut y = 26.0;
                while y < h {
                    ctx.fill_rect(x, y, 1.0, 1.0);
                    y += 12.0;
                }
                x += 12.0;
            }
            let (top, bottom) = (34.0, h - 12.0);
            let l = Layout {
                top,
                bottom,
                ox: 40.0,
                oy: (top + bottom) / 2.0 + 4.0,
                dx: w - 70.0,
            };
            edges.with_untracked(|es| {
                for (i, e) in es.iter().enumerate() {
                    edge(ctx, &l, i, es.len(), e, t, dark);
                }
            });
            origin(ctx, &l, &origin_label.get_untracked(), t, dark);
        })
    };
    view! { <AnimatedCanvas label="Route arcs" make=Box::new(make) /> }
}

#[cfg(test)]
mod tests {
    use super::you_label;

    #[test]
    fn you_label_drops_separator_without_a_place() {
        assert_eq!(you_label("US"), "YOU · US");
        assert_eq!(you_label(""), "YOU");
    }
}
