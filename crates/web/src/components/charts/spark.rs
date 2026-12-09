// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.2 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Throughput sparkline (`ip-spark` line and area variants) over real samples in 0..1.

use super::{cyan, is_dark};
use crate::components::canvas_loop::{AnimatedCanvas, Draw};
use leptos::prelude::*;
use std::f64::consts::PI;
use web_sys::{CanvasRenderingContext2d, Path2d};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SparkVariant {
    /// Home: thin line over a vertical grid.
    Line,
    /// Your IP Info: filled area with an end marker.
    Area,
    /// Small blue line without a grid (Whois / ASN / MAC query latency).
    Mini,
    /// The same line in teal, the design's default `mini` colour (Connectivity).
    MiniTeal,
}

/// The sample curve at `x` in 0..1, eased between neighbours as globe.js does.
fn value_at(samples: &[f64], x: f64) -> f64 {
    let n = samples.len();
    if n == 1 {
        return samples[0];
    }
    let f = x.clamp(0.0, 1.0) * (n - 1) as f64;
    let i = (f.floor() as usize).min(n - 2);
    let (a, b, fr) = (samples[i], samples[i + 1], f - i as f64);
    a + (b - a) * (0.5 - (fr * PI).cos() / 2.0)
}

fn trace(ctx: &CanvasRenderingContext2d, samples: &[f64], w: f64, y: &impl Fn(f64) -> f64) {
    ctx.begin_path();
    let mut x = 0.0;
    while x <= w {
        let py = y(value_at(samples, x / w));
        if x == 0.0 {
            ctx.move_to(x, py)
        } else {
            ctx.line_to(x, py)
        }
        x += 2.0;
    }
}

fn draw_line(ctx: &CanvasRenderingContext2d, samples: &[f64], w: f64, h: f64, dark: bool) {
    ctx.set_stroke_style_str(if dark {
        "rgba(148,163,184,.12)"
    } else {
        "rgba(100,116,139,.14)"
    });
    ctx.set_line_width(1.0);
    ctx.begin_path();
    let mut x = 0.5;
    while x < w {
        ctx.move_to(x, 0.0);
        ctx.line_to(x, h);
        x += 9.0;
    }
    ctx.stroke();
    if samples.is_empty() {
        return;
    }
    trace(ctx, samples, w, &|v| h - 3.0 - v * (h - 8.0));
    ctx.set_stroke_style_str(&format!("rgba({},1)", cyan(dark)));
    ctx.set_line_width(1.5);
    ctx.stroke();
}

fn draw_area(ctx: &CanvasRenderingContext2d, samples: &[f64], w: f64, h: f64, dark: bool) {
    if samples.is_empty() {
        return;
    }
    let col = if dark { "20,200,210" } else { "20,184,196" };
    let y = |v: f64| h - 3.0 - v * (h - 8.0);
    trace(ctx, samples, w, &y);
    ctx.set_stroke_style_str(&format!("rgba({col},1)"));
    ctx.set_line_width(1.8);
    ctx.stroke();
    if let Ok(area) = Path2d::new() {
        area.move_to(0.0, h);
        let mut x = 0.0;
        while x <= w {
            area.line_to(x, y(value_at(samples, x / w)));
            x += 2.0;
        }
        area.line_to(w, h);
        area.close_path();
        let g = ctx.create_linear_gradient(0.0, 0.0, 0.0, h);
        let _ = g.add_color_stop(0.0, &format!("rgba({col},0.28)"));
        let _ = g.add_color_stop(1.0, &format!("rgba({col},0)"));
        ctx.set_fill_style_canvas_gradient(&g);
        ctx.fill_with_path_2d(&area);
    }
    let (ex, ey) = (w - 4.0, y(value_at(samples, (w - 4.0) / w)));
    ctx.set_fill_style_str(&format!("rgba({col},1)"));
    ctx.set_stroke_style_str(if dark { "#0A0A0A" } else { "#fff" });
    ctx.set_line_width(1.5);
    ctx.begin_path();
    let _ = ctx.arc(ex, ey, 3.6, 0.0, 2.0 * PI);
    ctx.fill();
    ctx.stroke();
}

fn draw_mini(ctx: &CanvasRenderingContext2d, samples: &[f64], w: f64, h: f64, rgb: &str) {
    if samples.is_empty() {
        return;
    }
    trace(ctx, samples, w, &|v| h - 3.0 - v * (h - 8.0));
    ctx.set_stroke_style_str(&format!("rgba({rgb},.95)"));
    ctx.set_line_width(1.6);
    ctx.stroke();
}

#[component]
pub fn Spark(variant: SparkVariant, #[prop(into)] samples: Signal<Vec<f64>>) -> impl IntoView {
    let make = move || -> Draw {
        Box::new(move |ctx, w, h, _t| {
            ctx.clear_rect(0.0, 0.0, w, h);
            let dark = is_dark();
            samples.with_untracked(|s| match variant {
                SparkVariant::Line => draw_line(ctx, s, w, h, dark),
                SparkVariant::Area => draw_area(ctx, s, w, h, dark),
                SparkVariant::Mini => draw_mini(ctx, s, w, h, "37,99,235"),
                SparkVariant::MiniTeal => draw_mini(ctx, s, w, h, "20,184,166"),
            });
        })
    };
    let label = match variant {
        SparkVariant::Mini => "Query latency chart",
        SparkVariant::MiniTeal => "Latency chart",
        _ => "Throughput chart",
    };
    view! { <AnimatedCanvas label=label make=Box::new(make) /> }
}

#[cfg(test)]
mod tests {
    use super::value_at;

    #[test]
    fn value_at_hits_samples_and_eases_between() {
        let s = [0.0, 1.0, 0.5];
        assert_eq!(value_at(&s, 0.0), 0.0);
        assert_eq!(value_at(&s, 0.5), 1.0);
        assert_eq!(value_at(&s, 1.0), 0.5);
        assert!((value_at(&s, 0.25) - 0.5).abs() < 1e-9);
        assert_eq!(value_at(&[0.3], 0.7), 0.3);
    }
}
