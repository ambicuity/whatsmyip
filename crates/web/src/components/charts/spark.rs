// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.3 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Throughput sparkline (`ip-spark` line, area, mini, dl and ul variants) over real samples
//! in 0..1. The dl/ul meters stretch the samples over the part of the width the test has
//! reached (`progress`).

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
    /// Speed Test download meter: blue area on a grid, up to `progress`.
    Download,
    /// Speed Test upload meter: teal area on a grid, up to `progress`.
    Upload,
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

/// The dl/ul grid: 14 columns and 4 rows.
fn meter_grid(ctx: &CanvasRenderingContext2d, w: f64, h: f64, dark: bool) {
    ctx.set_stroke_style_str(if dark {
        "rgba(148,163,184,.12)"
    } else {
        "rgba(100,116,139,.13)"
    });
    ctx.set_line_width(1.0);
    ctx.begin_path();
    for i in 0..=14 {
        let x = (f64::from(i) * w / 14.0).round() + 0.5;
        ctx.move_to(x, 0.0);
        ctx.line_to(x, h);
    }
    for j in 0..=4 {
        let y = (f64::from(j) * h / 4.0).round() + 0.5;
        ctx.move_to(0.0, y);
        ctx.line_to(w, y);
    }
    ctx.stroke();
}

/// One meter series in `rgb`, filled down to the base with `fill` opacity.
fn draw_meter(
    ctx: &CanvasRenderingContext2d,
    s: &[f64],
    (w, h): (f64, f64),
    progress: f64,
    (rgb, fill): (&str, f64),
    dark: bool,
) {
    meter_grid(ctx, w, h, dark);
    if s.is_empty() {
        return;
    }
    let end = progress.clamp(0.02, 1.0) * w;
    let y = |v: f64| h - 3.0 - v * (h - 8.0);
    trace(ctx, s, end, &y);
    ctx.set_stroke_style_str(&format!("rgba({rgb},1)"));
    ctx.set_line_width(2.0);
    ctx.stroke();
    if let Ok(area) = Path2d::new() {
        area.move_to(0.0, h);
        let mut x = 0.0;
        while x <= end {
            area.line_to(x, y(value_at(s, x / end)));
            x += 2.0;
        }
        area.line_to(end, h);
        area.close_path();
        let g = ctx.create_linear_gradient(0.0, 0.0, 0.0, h);
        let _ = g.add_color_stop(0.0, &format!("rgba({rgb},{fill})"));
        let _ = g.add_color_stop(1.0, &format!("rgba({rgb},0)"));
        ctx.set_fill_style_canvas_gradient(&g);
        ctx.fill_with_path_2d(&area);
    }
    ctx.set_fill_style_str(&format!("rgba({rgb},1)"));
    ctx.begin_path();
    let _ = ctx.arc(end - 3.0, y(value_at(s, 1.0)), 4.0, 0.0, 2.0 * PI);
    ctx.fill();
}

#[component]
pub fn Spark(
    variant: SparkVariant,
    #[prop(into)] samples: Signal<Vec<f64>>,
    /// How far the dl/ul meters have got, 0..1 (default: all the way).
    #[prop(optional, into)]
    progress: Option<Signal<f64>>,
) -> impl IntoView {
    let make = move || -> Draw {
        Box::new(move |ctx, w, h, _t| {
            ctx.clear_rect(0.0, 0.0, w, h);
            let dark = is_dark();
            let p = progress.map_or(1.0, |p| p.get_untracked());
            samples.with_untracked(|s| match variant {
                SparkVariant::Line => draw_line(ctx, s, w, h, dark),
                SparkVariant::Area => draw_area(ctx, s, w, h, dark),
                SparkVariant::Mini => draw_mini(ctx, s, w, h, "37,99,235"),
                SparkVariant::MiniTeal => draw_mini(ctx, s, w, h, "20,184,166"),
                SparkVariant::Download => draw_meter(ctx, s, (w, h), p, ("37,99,235", 0.22), dark),
                SparkVariant::Upload => draw_meter(ctx, s, (w, h), p, ("20,184,166", 0.2), dark),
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
